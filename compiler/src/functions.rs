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
            "fn" if identifier(next)
                && matches!(word(i + 2), "(" | "<")
                && !matches!(prev, "." | ":") =>
            {
                let open = crate::constructs::after_generics(&ts, i + 2)?;
                if word(open) != "(" {
                    return Err(format!("expected parameter list for fn {next}"));
                }
                let async_fn = prev == "async";
                let first = i - usize::from(async_fn);
                let modifier = word(first.wrapping_sub(1));
                let method = method_depth == 1;
                if modifier == "pub" {
                    let p = ts[first - 1].0;
                    replace(p, p + 3, if method { "" } else { "export" });
                } else if !method && !matches!(modifier, "local" | "export") {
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
