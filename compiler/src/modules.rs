use super::constructs::tokens;
use std::collections::HashMap;

fn name(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
pub fn lower(source: &str) -> Result<String, String> {
    with_packages(source, &crate::packages::Roots::new())
}

pub fn with_packages(source: &str, roots: &crate::packages::Roots) -> Result<String, String> {
    if !["const", "export", "import"]
        .iter()
        .any(|s| source.contains(s))
    {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let t = |i: usize| ts.get(i).map_or("", |p| p.1);
    let pos = |i: usize| ts.get(i).map_or(source.len(), |p| p.0);
    let end = |i| pos(i) + t(i).len();
    let mut exports = Vec::new();
    let mut scopes = vec![HashMap::new()];
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    let mut module = false;
    let mut table_depth = 0usize;
    let mut i = 0;
    while i < ts.len() {
        let prev = t(i.wrapping_sub(1));
        let word = t(i);
        let next = t(i + 1);
        let fail =
            |msg: &str| format!("line {}: {msg}", source[..pos(i)].matches('\n').count() + 1);
        let whole = name(next) && t(i + 2) == "from" && t(i + 3) == "<string>";
        if word == "import" && (whole || matches!(next, "{" | "*")) && !matches!(prev, "." | ":") {
            let mut j = i + 2;
            let mut members = vec![];
            let mut binding = format!("__lithium_module{i}");
            while source.contains(&binding) {
                binding.push('_')
            }
            if whole {
                binding = next.into();
                scopes.last_mut().unwrap().insert(next, true);
            } else if next == "*" {
                if t(j) != "as" || !name(t(j + 1)) {
                    return Err(fail("expected import * as Name"));
                }
                binding = t(j + 1).into();
                scopes.last_mut().unwrap().insert(t(j + 1), true);
                j += 2;
            } else {
                while t(j) != "}" {
                    let ty = t(j) == "type" && name(t(j + 1)) && t(j + 1) != "as";
                    j += usize::from(ty);
                    let member = t(j);
                    if !name(member) {
                        return Err(fail("expected import name"));
                    }
                    j += 1;
                    let alias = if t(j) == "as" {
                        j += 2;
                        t(j - 1)
                    } else {
                        member
                    };
                    if !name(alias) {
                        return Err(fail("expected alias"));
                    }
                    if !ty {
                        scopes.last_mut().unwrap().insert(alias, true);
                    }
                    let kind = if ty { "type" } else { "local" };
                    members.push(format!("\n{kind} {alias} = {binding}.{member}"));
                    match t(j) {
                        "," => j += 1,
                        "}" => (),
                        _ => return Err(fail("expected comma or }")),
                    }
                }
                j += 1;
            }
            if t(j) != "from" || t(j + 1) != "<string>" {
                return Err(fail("expected from and a quoted module path"));
            }
            let path = &source[pos(j + 1)..pos(j + 2)];
            let quote = path.as_bytes()[0];
            if !matches!(quote, b'"' | b'\'') {
                return Err(fail("expected a quoted module path"));
            }
            let mut escaped = false;
            let last = path
                .bytes()
                .enumerate()
                .skip(1)
                .find(|&(_, b)| {
                    if escaped {
                        escaped = false;
                        return false;
                    }
                    escaped = b == b'\\';
                    b == quote
                })
                .ok_or_else(|| fail("unterminated path"))?
                .0
                + 1;
            let target = crate::packages::resolve(&path[..last], roots).map_err(|e| fail(&e))?;
            output.push_str(&source[cursor..pos(i)]);
            output.push_str(&format!(
                "local {binding} = require({}){}",
                target,
                members.concat()
            ));
            cursor = pos(j + 1) + last;
            i = j + 2;
            continue;
        }
        let exported = word == "export" && matches!(next, "type" | "const" | "function" | "async");
        let k = i + usize::from(exported);
        if exported {
            module = true;
            if next == "type" {
                i += 1;
                continue;
            }
            let id = t(k + 1 + usize::from(next == "async"));
            if !name(id) || (next == "async" && t(k + 1) != "function") {
                return Err(fail("expected an export name"));
            }
            if exports.contains(&id) {
                return Err(fail("duplicate export"));
            }
            exports.push(id);
        }
        if t(k) == "const" && name(t(k + 1)) && matches!(t(k + 2), "=" | ":") {
            scopes.last_mut().unwrap().insert(t(k + 1), true);
            output.push_str(&source[cursor..pos(i)]);
            output.push_str("local");
            cursor = end(k);
            i = k + 2;
            continue;
        } else if exported {
            output.push_str(&source[cursor..pos(i)]);
            output.push_str("local");
            cursor = end(i);
        }
        match word {
            "{" => table_depth += 1,
            "}" => table_depth = table_depth.saturating_sub(1),
            "local" if name(next) => {
                scopes.last_mut().unwrap().insert(next, false);
            }
            "function" => {
                let mut params = HashMap::new();
                let mut j = i + 1;
                while !matches!(t(j), "(" | "") {
                    j += 1
                }
                while !matches!(t(j), ")" | "") {
                    if matches!(t(j), "(" | ",") && name(t(j + 1)) {
                        params.insert(t(j + 1), false);
                    }
                    j += 1;
                }
                scopes.push(params);
            }
            "then" | "do" | "repeat" => scopes.push(HashMap::new()),
            "else" | "elseif" | "end" | "until" => {
                if scopes.len() > 1 {
                    scopes.pop();
                }
                if word == "else" {
                    scopes.push(HashMap::new())
                }
            }
            _ if name(word)
                && !matches!(prev, "." | ":")
                && !(table_depth > 0 && matches!(prev, "{" | "," | ";"))
                && scopes.iter().rev().find_map(|s| s.get(word)) == Some(&true) =>
            {
                let mut j = i + 1;
                // A comma between table fields does not extend an assignment.
                while table_depth == 0 && t(j) == "," && name(t(j + 1)) {
                    j += 2
                }
                let op = match (t(j), t(j + 1)) {
                    ("?", "?") | (".", ".") | ("/", "/") => j + 2,
                    ("+" | "-" | "*" | "/" | "%" | "^", _) => j + 1,
                    _ => j,
                };
                if t(op) == "=" && t(op + 1) != "=" {
                    return Err(fail(&format!("cannot reassign constant {word}")));
                }
            }
            _ => (),
        }
        i += 1;
    }
    output.push_str(&source[cursor..]);
    if module {
        output.push_str("\nreturn {");
        for id in exports {
            output.push_str(&format!("\n    {id} = {id},"))
        }
        output.push_str("\n}\n");
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn module() {
        let out=lower("import { add, type Item } from \"./inventory\"\nimport * as React from '@packages/react'\nexport const MAX = 64\nexport async function load() end").unwrap();
        assert_eq!(out.matches("require(").count(), 2);
        assert!(out.contains("type Item = "));
        assert!(out.contains("local React = require('@packages/react')"));
        assert!(out.contains("MAX = MAX,"));
        assert!(out.contains("local async function load"));
    }
    #[test]
    fn writes() {
        for op in ["=", "+=", "??=", "..="] {
            assert!(lower(&format!("const x = 1\nx {op} 2")).is_err());
        }
        assert!(
            lower("const x = {}\nx.x = {x = 2}\ndo local x = 1 x += 1 end\nprint(x == nil)")
                .is_ok()
        );
    }
}
