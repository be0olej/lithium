use regex::Regex;
use std::sync::LazyLock;

// Keep source offsets so that comments, indentation and type annotations survive.
pub(crate) fn tokens(source: &str) -> Vec<(usize, &str)> {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[A-Za-z_][A-Za-z_0-9]*|\S").unwrap());
    let mut result = Vec::new();
    let mut index = 0;
    while let Some(m) = WORD.find_at(source, index) {
        let rest = &source[m.start()..];
        index = m.end();
        let comment = rest.starts_with("--");
        let literal = rest.strip_prefix("--").unwrap_or(rest);
        if let Some(after) = literal.strip_prefix('[') {
            let eq = after.len() - after.trim_start_matches('=').len();
            if after[eq..].starts_with('[') {
                let close = format!("]{}]", "=".repeat(eq));
                let tail = &after[eq + 1..];
                index = tail.find(&close).map_or(source.len(), |pos| {
                    source.len() - tail.len() + pos + close.len()
                });
                if !comment {
                    result.push((m.start(), "<string>"));
                }
                continue;
            }
        }
        if comment {
            index = rest.find('\n').map_or(source.len(), |pos| m.start() + pos);
        } else if matches!(m.as_str(), "'" | "\"" | "`") {
            let mut chars = source[index..].char_indices();
            index = source.len();
            while let Some((pos, c)) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == rest.as_bytes()[0] as char {
                    index = m.end() + pos + 1;
                    break;
                }
            }
            result.push((m.start(), "<string>"));
        } else {
            result.push((m.start(), m.as_str()));
        }
    }
    result
}

// Luau can parse "local v = new Vector3()" as two statements. Recognize
// constructor calls before the plain-Luau fast path, on a single logical line.
pub(crate) fn constructors(source: &str) -> std::borrow::Cow<'_, str> {
    if !source.contains("new") {
        return source.into();
    }
    let words = tokens(source);
    let mut result = String::new();
    let mut cursor = 0;
    for (i, &(start, word)) in words.iter().enumerate() {
        if word != "new"
            || (i > 0 && matches!(words[i - 1].1, "." | ":" | "local" | "function" | "const"))
        {
            continue;
        }
        let Some(&(target, first)) = words.get(i + 1) else {
            continue;
        };
        if !identifier(first)
            || !source[start + 3..target]
                .chars()
                .all(|c| matches!(c, ' ' | '\t'))
        {
            continue;
        }
        let mut last = i + 1;
        while words.get(last + 1).is_some_and(|t| t.1 == ".")
            && words.get(last + 2).is_some_and(|t| identifier(t.1))
        {
            last += 2;
        }
        if !words.get(last + 1).is_some_and(|t| t.1 == "(") {
            continue;
        }
        let end = words[last].0 + words[last].1.len();
        result.push_str(&source[cursor..start]);
        result.push_str(&source[target..end]);
        result.push_str(".new");
        cursor = end;
    }
    if cursor == 0 {
        return source.into();
    }
    result.push_str(&source[cursor..]);
    result.into()
}

/// Skip an optional type parameter list. A callback's arrow does not close it.
pub fn after_generics(ts: &[(usize, &str)], i: usize) -> Result<usize, String> {
    if !matches!(ts.get(i), Some((_, "<"))) {
        return Ok(i);
    }
    let mut depth = 1;
    for j in i + 1..ts.len() {
        match ts[j].1 {
            "<" => depth += 1,
            ">" if ts[j - 1].1 != "-" => {
                depth -= 1;
                if depth == 0 {
                    return Ok(j + 1);
                }
            }
            _ => (),
        }
    }
    Err("unclosed generic parameter list".into())
}

enum Block<'a> {
    Methods {
        target: &'a str,
        contract: Option<&'a str>,
    },
    Binding,
    Ordinary,
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && s.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
}

pub fn lower(source: &str) -> Result<String, String> {
    if !["struct", "interface", "trait", "impl", "extension", "let"]
        .iter()
        .any(|s| source.contains(s))
    {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let token = |i: usize| ts.get(i).map_or("", |t| t.1);
    let start = |i: usize| ts.get(i).map_or(source.len(), |t| t.0);
    let end = |i: usize| start(i) + token(i).len();
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    let mut replace = |a: usize, b: usize, text: String| {
        output.push_str(&source[cursor..a]);
        output.push_str(&text);
        cursor = b;
    };
    let mut blocks = Vec::new();
    let mut i = 0;
    let mut serial = 0;
    while i < ts.len() {
        let word = token(i);
        let next = token(i + 1);
        let prev = token(i.wrapping_sub(1));
        let error = |s: &str| format!("line {}: {s}", source[..start(i)].matches('\n').count() + 1);
        match word {
            "struct" | "interface" | "trait"
                if identifier(next) && matches!(token(i + 2), "{" | "<") =>
            {
                let open = after_generics(&ts, i + 2)?;
                if token(open) != "{" {
                    return Err(error("expected { after type name"));
                }
                let params = &source[start(i + 2)..end(open - 1).max(start(i + 2))];
                let mut j = open + 1;
                let mut depth = 1;
                while depth > 0 {
                    match token(j) {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        "" => return Err(error("missing closing } for declaration")),
                        _ => (),
                    }
                    j += 1;
                }
                let fields = &source[start(open)..end(j - 1)];
                let exported = prev == "export";
                let export = if exported { "export " } else { "" };
                let decl = if word == "struct" {
                    let binding = if exported { "export const" } else { "local" };
                    format!(
                        "{binding} {next} = {{}}\n{next}.__index = {next}\n{export}type {next}{params} = typeof(setmetatable({{}} :: {fields}, {next}))\nfunction {next}.new{params}(fields: {fields}): {next}{params}\n    return setmetatable(fields, {next})\nend"
                    )
                } else {
                    format!("{export}type {next}{params} = {fields}")
                };
                replace(start(if exported { i - 1 } else { i }), end(j - 1), decl);
                i = j;
                continue;
            }
            "extension" | "impl"
                if identifier(next)
                    && !matches!(
                        next,
                        "then" | "do" | "end" | "and" | "or" | "else" | "in" | "until" | "elseif"
                    )
                    && source[..start(i)]
                        .rsplit('\n')
                        .next()
                        .unwrap()
                        .trim()
                        .is_empty()
                    && !source[end(i)..start(i + 1)].contains('\n') =>
            {
                let contract = word == "impl" && token(i + 2) == "for";
                let j = i + if contract { 3 } else { 1 };
                if !identifier(token(j)) {
                    return Err(error("expected implementation target"));
                }
                blocks.push(Block::Methods {
                    target: token(j),
                    contract: contract.then_some(next),
                });
                replace(start(i), end(j), String::new());
                i = j + 1;
                continue;
            }
            "function"
                if matches!(blocks.last(), Some(Block::Methods { .. })) && prev != "local" =>
            {
                let Some(Block::Methods { target, .. }) = blocks.last() else {
                    unreachable!()
                };
                let open = after_generics(&ts, i + 2)?;
                if !identifier(next) || token(open) != "(" {
                    return Err(error("expected function method(...) in implementation"));
                }
                let comma = if token(open + 1) == ")" { "" } else { ", " };
                let params = &source[start(i + 2)..start(open)];
                replace(
                    start(i),
                    end(open),
                    format!("function {target}.{next}{params}(self: {target}{comma}"),
                );
                blocks.push(Block::Ordinary);
                i = open + 1;
                continue;
            }
            "if" if next == "let"
                && identifier(token(i + 2))
                && token(i + 3) == "="
                && token(i + 4) != "=" =>
            {
                let name = token(i + 2);
                let mut j = i + 4;
                while token(j) != "then" {
                    if matches!(token(j), "" | "end" | "if" | "function") {
                        return Err(error("expected a simple expression and then in if let"));
                    }
                    j += 1;
                }
                serial += 1;
                let mut temp = format!("__lithium_binding{serial}");
                while source.contains(&temp) {
                    temp.push('_');
                }
                let expr = &source[end(i + 3)..start(j)];
                replace(
                    start(i),
                    end(j),
                    format!("do local {temp} ={expr}\nif {temp} ~= nil then local {name} = {temp}"),
                );
                blocks.push(Block::Binding);
                i = j + 1;
                continue;
            }
            "end" => {
                match blocks.pop() {
                    Some(Block::Binding) => replace(start(i), end(i), "end end".into()),
                    Some(Block::Methods { target, contract }) => {
                        // A typed identity function asks Luau to check structural conformance.
                        let check=contract.map_or_else(String::new,|tr| format!("do local function _check(value: {target}): {tr} return value end end"));
                        replace(start(i), end(i), check);
                    }
                    _ => (),
                }
            }
            "function" | "do" if !blocks.is_empty() => blocks.push(Block::Ordinary),
            "if" if !blocks.is_empty()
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
                blocks.push(Block::Ordinary)
            }
            _ => (),
        }
        i += 1;
    }
    if !blocks.is_empty() {
        return Err("missing end in implementation or conditional binding".into());
    }
    output.push_str(&source[cursor..]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn objects() {
        let s=lower("export struct P { pos: {number} }\ntrait A { get: (P) -> number }\nimpl A for P\nfunction get(): number\nreturn self.pos[1]\nend\nend\nextension P\nfunction set(x: number) self.pos[1]=x end\nend").unwrap();
        assert!(s.contains("export const P = {}"));
        assert!(s.contains("function P.new(fields: { pos: {number} })"));
        assert!(s.contains("function P.get(self: P)"));
        assert!(s.contains("value: P): A"));
        assert!(s.contains("function P.set(self: P, x: number)"));
    }
    #[test]
    fn nested_binding() {
        let s = lower("if let flag = read() then if flag then pass() end else fail() end").unwrap();
        assert_eq!(s.matches("read()").count(), 1);
        assert!(s.contains("~= nil then local flag"));
        assert!(s.ends_with("else fail() end end"));
        assert!(lower("impl P\nfunction foo() end").is_err());
    }
    #[test]
    fn untouched() {
        let s = "--[=[ struct P {} ]=]\nlocal a='impl Foo'\nlocal impl = [=[if let a = b then]=]\nif let == true then print(impl) end";
        assert_eq!(lower(s).unwrap(), s);
    }
}
