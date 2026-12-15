use crate::constructs::tokens;

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
}

/// Normalize declaration headers before the object and module passes. Only the
/// arrow immediately following the parameter list denotes a return annotation.
pub fn lower(source: &str) -> Result<String, String> {
    if !source.contains("fn") && !source.contains("pub") {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let word = |i: usize| ts.get(i).map_or("", |t| t.1);
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    let mut replace = |start: usize, end: usize, text: &str| {
        output.push_str(&source[cursor..start]);
        output.push_str(text);
        cursor = end;
    };
    let mut method_depth = 0usize;
    let mut fn_binding = false;
    let mut i = 0;
    while i < ts.len() {
        let (start, token) = ts[i];
        let prev = word(i.wrapping_sub(1));
        let next = word(i + 1);
        match token {
            "impl" | "extension"
                if identifier(next)
                    && source[..start]
                        .rsplit('\n')
                        .next()
                        .unwrap()
                        .trim()
                        .is_empty()
                    && !source[start..ts[i + 1].0].contains('\n') =>
            {
                method_depth = 1
            }
            "end" => method_depth = method_depth.saturating_sub(1),
            "do" | "function" if method_depth > 0 => method_depth += 1,
            "if" if method_depth > 0
                && !matches!(
                    prev,
                    "=" | "return"
                        | "("
                        | "["
                        | "{"
                        | ","
                        | "and"
                        | "or"
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "not"
                ) =>
            {
                method_depth += 1
            }
            "pub"
                if matches!(
                    next,
                    "struct" | "trait" | "interface" | "type" | "const" | "function"
                ) && identifier(word(i + 2)) =>
            {
                replace(start, start + 3, "export");
            }
            "fn" if matches!(prev, "local" | "const" | "function")
                && matches!(next, "=" | ":" | "," | "(") =>
            {
                fn_binding = true;
            }
            "fn" if !matches!(prev, "." | ":" | "function") => {
                let anonymous = matches!(next, "(" | "<");
                let mut header = i + 1;
                if anonymous {
                    // In statement position fn(...) can be an ordinary Luau call.
                    // A callback must occur where a value can start.
                    if fn_binding
                        || !matches!(
                            prev,
                            "=" | "("
                                | ","
                                | "{"
                                | "["
                                | "return"
                                | "then"
                                | "else"
                                | "and"
                                | "or"
                                | "async"
                                | ";"
                        )
                    {
                        i += 1;
                        continue;
                    }
                } else if identifier(next) {
                    header += 1;
                    while word(header) == "." && identifier(word(header + 1)) {
                        header += 2;
                    }
                    if word(header) == ":" && identifier(word(header + 1)) {
                        header += 2;
                    }
                    if !matches!(word(header), "(" | "<") {
                        i += 1;
                        continue;
                    }
                } else {
                    i += 1;
                    continue;
                }
                let qualified = !anonymous && header > i + 2;
                let open = crate::constructs::after_generics(&ts, header)?;
                if word(open) != "(" {
                    return Err(format!("expected parameter list for fn {next}"));
                }
                let async_fn = prev == "async";
                let first = i - usize::from(async_fn);
                let modifier = word(first.wrapping_sub(1));
                let method = method_depth == 1;
                if qualified && matches!(modifier, "local" | "pub" | "export") {
                    return Err(
                        "declare the table itself local or public, then define its method with fn"
                            .into(),
                    );
                }
                if !anonymous && modifier == "pub" {
                    let p = ts[first - 1].0;
                    replace(p, p + 3, if method { "" } else { "export" });
                } else if !anonymous
                    && !qualified
                    && !method
                    && !matches!(modifier, "local" | "export")
                {
                    let p = ts[first].0;
                    replace(p, p, "local ");
                }
                replace(start, start + 2, "function");
                if method_depth > 0 {
                    method_depth += 1
                }
                let mut j = open + 1;
                let mut depth = 1;
                while depth > 0 {
                    match word(j) {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        "" => return Err(format!("unclosed parameter list for fn {next}")),
                        _ => (),
                    }
                    j += 1;
                }
                if word(j) == "-" && word(j + 1) == ">" && ts[j].0 + 1 == ts[j + 1].0 {
                    replace(ts[j].0, ts[j + 1].0 + 1, ":");
                    j += 2;
                }
                i = j;
                continue;
            }
            _ => (),
        }
        i += 1;
    }
    output.push_str(&source[cursor..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callbacks_and_qualified_methods() {
        let source = r#"
local api = { math = { base = 2 } }
fn api.math.apply<T>(value: T, callback: (T) -> T) -> T
    return callback(value)
end
fn api.math:add(value: number) -> number
    return self.base + value
end
local identity = fn<T>(x: T) -> T return x end
local operations = { double = fn(x) return 2 * x end }
local result = api.math.apply(identity(20), fn(n: number) -> number
    return operations.double(n)
end)
return api.math:add(result)
"#;
        let code = crate::compile(source).unwrap();
        assert_eq!(mlua::Lua::new().load(code).eval::<i32>().unwrap(), 42);
    }

    #[test]
    fn nested_callbacks() {
        let source = r#"
struct Factory {}
impl Factory
    fn build(value: number) -> () -> number
        return fn() -> number return value end
    end
    fn answer() -> number
        return self:build(42)()
    end
end
return Factory.new({}):answer()
"#;
        let code = crate::compile(source).unwrap();
        assert_eq!(mlua::Lua::new().load(code).eval::<i32>().unwrap(), 42);
    }

    #[test]
    fn async_methods_and_exports() {
        let code = crate::compile("local api = {}\nasync fn api:read() -> number return 1 end\npub async fn read() -> number return await api:read() end").unwrap();
        assert!(code.contains("function api:read()"));
        assert!(code.contains("local function read()"));
        assert!(code.contains("read = read"));
    }

    #[test]
    fn generic_headers() {
        let source = r#"pub interface Container<T, F = (T) -> Box<Box<T>>> {
    item: T, map: F
}
struct Box<T> { value: T }
struct Mapper {}
impl Mapper
    fn apply<T, U>(
        value: Box<Box<T>>,
        callback: (Box<T>) -> U
    ) -> U
        return callback(value.value)
    end
end
pub fn identity<T>(x: T) -> T return x end"#;
        let result = crate::constructs::lower(&lower(source).unwrap()).unwrap();
        assert!(result.contains("export type Container<T, F = (T) -> Box<Box<T>>>"));
        assert!(result.contains("function Box.new<T>(fields: { value: T }): Box<T>"));
        assert!(result.contains("function Mapper.apply<T, U>(self: Mapper, "));
        assert!(result.contains("export function identity<T>(x: T) : T"));
        crate::compile(source).unwrap();
        assert!(lower("fn broken<T(x: T) end").is_err());
    }

    #[test]
    fn annotations() {
        let source = "fn wrap(f: (number) -> number) -> (number) -> number return f end";
        assert_eq!(
            lower(source).unwrap(),
            "local function wrap(f: (number) -> number) : (number) -> number return f end"
        );
        assert!(lower("fn fail(").is_err());
        let ordinary = "-- pub fn test()\nlocal fn = print\nfn('pub const')\nlocal pub = 1";
        assert_eq!(lower(ordinary).unwrap(), ordinary);
        let mixed = "const x = 42\nlocal fn = function(n) return n end\nreturn fn(x)";
        let code = crate::compile(mixed).unwrap();
        assert_eq!(mlua::Lua::new().load(code).eval::<i32>().unwrap(), 42);
    }

    #[test]
    fn visibility() {
        for kind in ["struct", "trait", "interface", "type", "const"] {
            assert_eq!(
                lower(&format!("pub {kind} Sample")).unwrap(),
                format!("export {kind} Sample")
            );
        }
        for (prefix, expected) in [
            ("pub ", "export "),
            ("async ", "local async "),
            ("pub async ", "export async "),
            ("local ", "local "),
            ("export ", "export "),
        ] {
            assert_eq!(
                lower(&format!("{prefix}fn test() end")).unwrap(),
                format!("{expected}function test() end")
            );
        }
    }

    #[test]
    fn methods_and_locals() {
        let source = "impl Point\nfn x() -> number if self.a then return 1 end return 2 end\npub fn y() end\nend\nfn after() end";
        let code = crate::constructs::lower(&lower(source).unwrap()).unwrap();
        assert!(code.contains("function Point.x(self: Point)"));
        assert!(code.contains("function Point.y(self: Point)"));
        assert!(code.contains("local function after()"));
    }
}
