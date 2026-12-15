use crate::constructs::tokens;
use std::collections::HashMap;

type Token<'a> = (usize, &'a str);
fn word<'a>(ts: &[Token<'a>], i: usize) -> &'a str {
    ts.get(i).map_or("", |t| t.1)
}
fn name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

// Split only complete named fields. Computed keys and table spreads are
// left to the Luau analyzer, since the set of keys may be dynamic.
fn fields<'a>(ts: &[Token<'a>], sep: &str) -> Option<HashMap<&'a str, (usize, usize)>> {
    if word(ts, 0) != "{" || ts.last()?.1 != "}" {
        return None;
    }
    let mut result = HashMap::new();
    let mut depth = 0usize;
    let mut start = 1;
    for i in 1..ts.len() {
        let w = word(ts, i);
        if depth == 0 && matches!(w, "," | ";" | "}") {
            if start < i {
                let key = word(ts, start);
                if !name(key) || word(ts, start + 1) != sep || start + 2 >= i {
                    return None;
                }
                result.insert(key, (start + 2, i));
            }
            start = i + 1;
        } else if matches!(w, "{" | "(" | "[") {
            depth += 1
        } else if matches!(w, "}" | ")" | "]") {
            depth = depth.checked_sub(1)?
        }
    }
    (start == ts.len()).then_some(result)
}

fn primitive(ts: &[Token], ty: &str, value: &[Token]) -> Result<(), String> {
    if !matches!(ty, "string" | "number" | "boolean" | "nil") {
        return Ok(());
    }
    let actual = match value {
        [(_, "true" | "false")] => "boolean",
        [(_, "<string>")] => "string",
        [(_, "nil")] if word(ts, 1) == "?" => return Ok(()),
        [(_, "nil")] => "nil",
        _ if !value.is_empty()
            && value
                .iter()
                .all(|t| t.1 == "." || t.1 == "-" || t.1.as_bytes()[0].is_ascii_digit()) =>
        {
            "number"
        }
        _ => return Ok(()),
    };
    if actual == ty {
        Ok(())
    } else {
        Err(format!("expected {ty}, got {actual}"))
    }
}
fn check(ty: &[Token], value: &[Token], shapes: &HashMap<&str, &[Token]>) -> Result<(), String> {
    if ty.len() != 1 && !(ty.len() == 2 && word(ty, 1) == "?") {
        return Ok(());
    }
    let target = word(ty, 0);
    primitive(ty, target, value)?;
    if let Some(shape) = shapes.get(target)
        && let Some(expected) = fields(shape, ":")
        && let Some(given) = fields(value, "=")
    {
        let mut keys: Vec<_> = expected.keys().copied().collect();
        keys.sort_unstable();
        for key in keys {
            let (a, b) = expected[key];
            let field = &shape[a..b];
            if let Some(&(x, y)) = given.get(key) {
                if field.len() == 1 || (field.len() == 2 && word(field, 1) == "?") {
                    primitive(field, word(field, 0), &value[x..y])
                        .map_err(|e| format!("{target}.{key}: {e}"))?;
                }
            } else if !field
                .iter()
                .any(|t| matches!(t.1, "?" | "nil" | "any" | "unknown" | "|"))
            {
                return Err(format!("missing field {target}.{key}"));
            }
        }
    }
    Ok(())
}

pub fn lower(source: &str) -> Result<String, String> {
    if !["const", "local", "satisfies"]
        .iter()
        .any(|s| source.contains(s))
    {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let mut shapes = HashMap::new();
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for (i, &(offset, w)) in ts.iter().enumerate() {
        if matches!(w, "type" | "interface" | "trait" | "struct") && name(word(&ts, i + 1)) {
            let a = i + 2 + usize::from(w == "type");
            if word(&ts, a) == "{" {
                let mut depth = 0;
                for j in a..ts.len() {
                    match ts[j].1 {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        shapes.insert(word(&ts, i + 1), &ts[a..=j]);
                        break;
                    }
                }
            }
        }
        if !matches!(w, "local" | "const") || offset < cursor {
            continue;
        }
        let id = word(&ts, i + 1);
        if !name(id) || id == "function" {
            continue;
        }
        let annotated = word(&ts, i + 2) == ":";
        let mut eq = i + 2;
        if annotated {
            eq += 2;
            if word(&ts, eq) == "?" {
                eq += 1
            }
        }
        if word(&ts, eq) != "=" {
            continue;
        }
        let mut end = eq + 1;
        let mut depth = 0usize;
        let mut satisfies = None;
        while end < ts.len() {
            let (p, s) = ts[end];
            if depth == 0 && (s == ";" || source[ts[end - 1].0..p].contains('\n')) {
                break;
            }
            match s {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" => depth = depth.saturating_sub(1),
                "satisfies"
                    if depth == 0
                        && end > eq + 1
                        && name(word(&ts, end + 1))
                        && !matches!(ts[end - 1].1, "." | ":") =>
                {
                    satisfies = Some(end)
                }
                _ => {}
            }
            end += 1;
        }
        let error =
            |msg: String| format!("line {}: {msg}", source[..offset].matches('\n').count() + 1);
        let value = &ts[eq + 1..satisfies.unwrap_or(end)];
        if annotated {
            check(&ts[i + 3..eq], value, &shapes).map_err(error)?
        }
        if let Some(k) = satisfies {
            let ty = &ts[k + 1..end];
            let mut tail = 1;
            while word(ty, tail) == "." && name(word(ty, tail + 1)) {
                tail += 2
            }
            tail = crate::after_generics(ty, tail).map_err(error)?;
            if word(ty, tail) == "?" {
                tail += 1
            }
            if !name(word(ty, 0)) || tail != ty.len() {
                return Err(error("expected a type name after satisfies".into()));
            }
            check(ty, value, &shapes).map_err(error)?;
            let last = ty.last().unwrap();
            let previous = cursor;
            cursor = last.0 + last.1.len();
            let target = &source[ty[0].0..cursor];
            out.push_str(&source[previous..ts[k].0]);
            out.push_str(&format!("; do local _check: {target} = {id} end"));
        }
    }
    out.push_str(&source[cursor..]);
    Ok(out)
}
