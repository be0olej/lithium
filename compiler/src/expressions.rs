//! Token-preserving lowering of Lithium postfix and nil-coalescing expressions.
struct Token<'a> {
    before: &'a str,
    text: &'a str,
    replacement: Option<String>,
}
impl<'a> Token<'a> {
    fn value(&self) -> &str {
        self.replacement.as_deref().unwrap_or(self.text)
    }
    fn name(&self) -> bool {
        self.text
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    }
    fn atom(&self) -> bool {
        self.replacement.is_some()
            || (self.name()
                && !matches!(
                    self.text,
                    "local"
                        | "return"
                        | "if"
                        | "then"
                        | "elseif"
                        | "else"
                        | "do"
                        | "in"
                        | "while"
                        | "until"
                        | "and"
                        | "or"
                        | "not"
                        | "end"
                        | "function"
                        | "repeat"
                ))
    }
}

fn long_string(s: &str) -> Option<usize> {
    let rest = s.strip_prefix('[')?;
    let equals = rest.len() - rest.trim_start_matches('=').len();
    let body = rest[equals..].strip_prefix('[')?;
    let close = format!("]{}]", &rest[..equals]);
    Some(
        body.find(&close)
            .map_or(s.len(), |n| equals + 2 + n + close.len()),
    )
}

fn lex(mut s: &str) -> (Vec<Token<'_>>, &str) {
    let mut tokens = Vec::new();
    loop {
        let original = s;
        loop {
            s = s.trim_start();
            if let Some(comment) = s.strip_prefix("--") {
                s = &comment[long_string(comment)
                    .or_else(|| comment.find('\n'))
                    .unwrap_or(comment.len())..];
            } else {
                break;
            }
        }
        let Some(c) = s.chars().next() else {
            return (tokens, original);
        };
        let len = if matches!(c, '"' | '\'' | '`') {
            let mut escape = false;
            s.char_indices()
                .skip(1)
                .find_map(|(i, v)| {
                    if escape {
                        escape = false;
                    } else if v == '\\' {
                        escape = true;
                    } else if v == c {
                        return Some(i + 1);
                    }
                    None
                })
                .unwrap_or(s.len())
        } else if let Some(n) = long_string(s) {
            n
        } else if c.is_ascii_alphanumeric() || c == '_' {
            s.bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count()
        } else {
            [
                "??=", "??", "?.", "->", "=>", "::", "==", "~=", "<=", ">=", "...", "..", "//",
            ]
            .iter()
            .find(|op| s.starts_with(**op))
            .map_or(c.len_utf8(), |op| op.len())
        };
        tokens.push(Token {
            before: &original[..original.len() - s.len()],
            text: &s[..len],
            replacement: None,
        });
        s = &s[len..];
    }
}

fn render(tokens: &[Token]) -> String {
    let mut out = String::new();
    for (i, t) in tokens.iter().enumerate() {
        if i > 0 {
            out.push_str(t.before);
        }
        out.push_str(t.value());
    }
    out
}
fn opening(tokens: &[Token]) -> Result<usize, String> {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().rev() {
        match t.text {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" => {
                depth = depth.checked_sub(1).ok_or("unbalanced expression")?;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => {}
        }
    }
    Err("unbalanced delimiters before Lithium operator".into())
}

// Walk a Luau prefix expression backwards across calls, indexes and fields.
fn receiver(tokens: &[Token]) -> Result<usize, String> {
    let mut i = tokens.len();
    while i > 0 {
        let t = &tokens[i - 1];
        if matches!(t.text, ")" | "]" | "}") {
            i = opening(&tokens[..i])?;
            if i > 0
                && (tokens[i - 1].atom() || matches!(tokens[i - 1].text, ")" | "]"))
                && !tokens[i].before.contains('\n')
            {
                continue;
            }
            return Ok(i);
        }
        if t.atom() || t.text.starts_with(['"', '\'', '`']) || t.text.as_bytes()[0].is_ascii_digit()
        {
            i -= 1;
            if i >= 2 && matches!(tokens[i - 1].text, "." | ":") {
                i -= 1;
                continue;
            }
            return Ok(i);
        }
        break;
    }
    Err("expected a receiver before Lithium operator".into())
}

fn binary(s: &str) -> bool {
    matches!(
        s,
        "+" | "-"
            | "*"
            | "/"
            | "//"
            | "%"
            | "^"
            | ".."
            | "=="
            | "~="
            | "<"
            | ">"
            | "<="
            | ">="
            | "and"
            | "or"
    )
}

// Include prefix operators in each operand, not only the first one.
// A minus following another operand is binary and is consumed on the next step.
fn operand(tokens: &[Token]) -> Result<usize, String> {
    let mut start = receiver(tokens)?;
    while start > 0 {
        let op = tokens[start - 1].text;
        match op {
            "-" if start >= 2 && receiver(&tokens[..start - 1]).is_ok() => break,
            "-" | "#" | "not" => start -= 1,
            "await" if !tokens[start].before.contains('\n') => {
                start -= 1;
                if start > 0 && tokens[start - 1].text == "try" {
                    start -= 1;
                }
            }
            _ => break,
        }
    }
    Ok(start)
}

fn coalescing_left(tokens: &[Token]) -> Result<usize, String> {
    let mut start = operand(tokens)?;
    while start > 0 {
        let op = tokens[start - 1].text;
        if !binary(op) || matches!(op, "and" | "or") {
            break;
        }
        start = operand(&tokens[..start - 1])?;
    }
    Ok(start)
}

// Coalescing binds below arithmetic and comparison, above and/or.
fn rhs(tokens: &[Token], assignment: bool) -> usize {
    let mut depth = 0;
    let mut conditional = 0;
    let mut blocks = 0;
    for (i, t) in tokens.iter().enumerate() {
        if depth == 0 {
            let prev = i.checked_sub(1).map_or("", |j| tokens[j].text);
            if blocks > 0 {
                match t.text {
                    "function" | "do" => blocks += 1,
                    "if" if !matches!(prev, "=" | "return" | "and" | "or" | "??" | "," | "not")
                        && !binary(prev) =>
                    {
                        blocks += 1
                    }
                    "end" => blocks -= 1,
                    _ => {}
                }
                if !matches!(t.text, "(" | "[" | "{") {
                    continue;
                }
            }
            if i > 0
                && t.before.contains('\n')
                && !binary(t.text)
                && !binary(tokens[i - 1].text)
                && !matches!(
                    prev,
                    "??" | "." | ":" | "?." | "->" | "=>" | "then" | "else" | "not"
                )
                && !matches!(t.text, "." | ":" | "?." | "??" | "->" | "=>")
                && conditional == 0
                && blocks == 0
            {
                return i;
            }
            match t.text {
                "function" => blocks += 1,
                "if" => conditional += 1,
                "then" | "elseif" if conditional > 0 => {}
                "else" if conditional > 0 => conditional -= 1,
                "and" | "or" if !assignment && conditional == 0 => return i,
                "," | ";" | ")" | "]" | "}" | "end" | "else" | "elseif" | "then" | "until"
                | "do" | "local" | "return" => return i,
                _ => {}
            }
        }
        match t.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
    }
    tokens.len()
}

fn assign(tokens: &[Token], right: &str, prefix: &str) -> Result<String, String> {
    let last = tokens.last().ok_or("expected an assignment target")?;
    let (setup, target) = if last.text == "]" {
        let index = opening(tokens)?;
        if index == 0 || index + 2 == tokens.len() {
            return Err("invalid indexed assignment".into());
        }
        let table = render(&tokens[..index]);
        let key = render(&tokens[index + 1..tokens.len() - 1]);
        (
            format!("local {prefix}t = {table}; local {prefix}k = {key}; "),
            format!("{prefix}t[{prefix}k]"),
        )
    } else if tokens.len() >= 3 && tokens[tokens.len() - 2].text == "." && last.name() {
        (
            format!(
                "local {prefix}t = {}; ",
                render(&tokens[..tokens.len() - 2])
            ),
            format!("{prefix}t.{}", last.text),
        )
    } else if tokens.len() == 1 && last.name() {
        (String::new(), last.text.into())
    } else {
        return Err("invalid ??= assignment target".into());
    };
    Ok(format!(
        "do {setup}if {target} == nil then {target} = {right} end end"
    ))
}

fn rewrite<'a>(tokens: &mut [Token<'a>], prefix: &str, depth: usize) -> Result<String, String> {
    if depth > 128 {
        return Err("coalescing expression nested too deeply".into());
    }
    let mut out = Vec::<Token>::new();
    let mut i = 0;
    while i < tokens.len() {
        let op = tokens[i].text;
        let coalesce = matches!(op, "??" | "??=");
        if !coalesce && !matches!(op, "?." | "->" | "=>" | "!") {
            out.push(Token {
                before: tokens[i].before,
                text: op,
                replacement: None,
            });
            i += 1;
            continue;
        }
        // A function type's parameter tuple has no callable receiver.
        if op == "->" && out.last().is_some_and(|t| t.text == ")") {
            let j = opening(&out)?;
            if j == 0 || !(out[j - 1].atom() || matches!(out[j - 1].text, ")" | "]")) {
                out.push(Token {
                    before: tokens[i].before,
                    text: op,
                    replacement: None,
                });
                i += 1;
                continue;
            }
        }
        let start = if op == "??" {
            coalescing_left(&out)?
        } else {
            receiver(&out)?
        };
        let mut left = render(&out[start..]);
        let before = out[start].before;
        let simple = start + 1 == out.len() && out[start].name();
        // Hoist only when the receiver is unconditionally evaluated first.
        let hoist = !simple
            && matches!(op, "?." | "->" | "??" | "!")
            && start >= 3
            && out[start - 3].text == "local"
            && out[start - 2].name()
            && out[start - 1].text == "=";
        let label = if op == "!" && left.len() < 256 && !left.contains(prefix) {
            left.as_str()
        } else {
            "value"
        }
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
        if hoist {
            let temp = format!("{prefix}{i}");
            let declaration = &mut out[start - 3];
            let earlier = declaration.value().strip_suffix("local").unwrap_or("");
            declaration.replacement = Some(format!("{earlier}local {temp} = {left}; local"));
            left = temp;
        }
        i += 1;
        let v = format!("{prefix}v");
        let value = if coalesce {
            let count = rhs(&tokens[i..], op == "??=");
            if count == 0 {
                return Err(format!("missing value after {op}"));
            }
            let right = rewrite(&mut tokens[i..i + count], prefix, depth + 1)?;
            i += count;
            if op == "??=" {
                assign(&out[start..], &right, prefix)?
            } else if simple || hoist {
                format!("(if {left} == nil then {right} else {left})")
            } else {
                format!(
                    "(function() local {v} = {left}; return if {v} == nil then {right} else {v} end)()"
                )
            }
        } else if op == "!" {
            if simple || hoist {
                format!("(if {left} == nil then error(\"{label} is nil\") else {left})")
            } else {
                format!(
                    "(function() local {v} = {left}; return if {v} == nil then error(\"{label} is nil\") else {v} end)()"
                )
            }
        } else {
            let name = tokens
                .get(i)
                .filter(|t| t.name())
                .ok_or_else(|| format!("expected a name after {op}"))?
                .text;
            i += 1;
            if op == "=>" {
                format!("{left}:WaitForChild(\"{name}\")")
            } else {
                let suffix = if op == "?." {
                    format!(".{name}")
                } else {
                    format!(":FindFirstChild(\"{name}\")")
                };
                if simple || hoist {
                    format!("(if {left} == nil then nil else {left}{suffix})")
                } else {
                    format!(
                        "(function() local {v} = {left}; return if {v} == nil then nil else {v}{suffix} end)()"
                    )
                }
            }
        };
        out.truncate(start);
        out.push(Token {
            before,
            text: "@",
            replacement: Some(value),
        });
    }
    Ok(render(&out))
}

pub fn lower(source: &str) -> Result<String, String> {
    if !["?.", "->", "=>", "??", "!"]
        .iter()
        .any(|op| source.contains(op))
    {
        return Ok(source.into());
    }
    let mut prefix = "__li".to_owned();
    while source.contains(&prefix) {
        prefix.push('_');
    }
    let (mut tokens, trailing) = lex(source);
    let mut result = String::from(tokens.first().map_or("", |t| t.before));
    result.push_str(&rewrite(&mut tokens, &prefix, 0)?);
    result.push_str(trailing);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::lower;

    #[test]
    fn operators() {
        let result=lower("local hp = player?.Character?.Humanoid?.Health ?? 100\nlocal spawn = workspace->Map->Spawns->Spawn1\nlocal gui = player.PlayerGui=>Hud=>Health\ncache[key] ??= compute(key)\nlocal root = model.PrimaryPart!").unwrap();
        assert_eq!(result.matches(":FindFirstChild").count(), 3);
        assert_eq!(result.matches(":WaitForChild").count(), 2);
        assert!(result.contains("then 100 else"));
        assert!(result.contains("error(\"model.PrimaryPart is nil\")"));
        assert!(!result.contains("function()"));
        assert!(!result.contains('?'));
    }
    #[test]
    fn preserves_luau() {
        let source = "--!strict\ntype Callback = (number) -> string\n--[=[ hi ?? ]=]\nprint('??=', [=[a?.b]=], `hi!`) -- hi!\n";
        assert_eq!(lower(source).unwrap(), source);
    }
    #[test]
    fn effects_once() {
        let result =
            lower("getTable()[getKey()] ??= fallback()\nreturn read()?.x ?? false").unwrap();
        for call in ["getTable()", "getKey()", "fallback()", "read()"] {
            assert_eq!(result.matches(call).count(), 1);
        }
        assert!(result.contains("then false else"));
    }
    #[test]
    fn invalid() {
        for source in ["a?.", "a ??", "??=", "foo() ??= x"] {
            assert!(lower(source).is_err());
        }
    }
}

#[cfg(test)]
mod mixed_tests {
    use super::lower;

    #[test]
    fn mixed_precedence() {
        let source = r#"
local n = 3
local values = {1, 2}
local absent = nil
local fallback = 0
local function check(v) fallback += 1 return v end
assert((4 + -n ?? check(9)) == 1)
assert((n * #values ?? check(9)) == 6)
assert((not absent == true ?? check(9)) == true)
assert(fallback == 0)
assert((false and absent ?? check(1) or 7) == 7)
assert(fallback == 0)
assert((absent ??
    absent ??
    check(8) + 2) == 10)
assert(fallback == 1)
"#;
        let code = lower(source).unwrap();
        mlua::Lua::new().load(code).exec().unwrap();
    }

    #[test]
    fn nested_calls_and_typed_callbacks() {
        let source = r#"
type Callback<T> = (T, (T) -> T) -> T
type Generic = <T>(T) -> T
local function apply<T>(value: T, f: (T) -> T): T
    return f(value)
end
local fn = nil ?? function(x: number): number
    if x == 0 then return -1 end
    return x + 2
end
local a = nil
local b = { inner = { value = 4 } }
local n = apply(a?.x ?? apply(b?.inner?.value ?? 0, fn), fn)
assert(n == 8)
"#;
        let code = lower(source).unwrap();
        assert!(code.contains("type Callback<T> = (T, (T) -> T) -> T"));
        assert!(code.contains("type Generic = <T>(T) -> T"));
        mlua::Lua::new().load(code).exec().unwrap();
    }
}
