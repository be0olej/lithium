use super::*;

// Count only commas at the current call depth. A nested call or table
// literal has its own argument list.
pub fn query(
    root: &Path,
    roots: &lithium::packages::Roots,
    docs: &HashMap<String, String>,
    uri: &str,
    pos: &V,
) -> Option<V> {
    let text = docs.get(uri)?;
    if !symbols::code_at(text, pos) {
        return None;
    }
    let prefix = &text[..symbols::offset(text, pos)?];
    let tokens = lithium::source_tokens(prefix);
    let mut stack = Vec::new();
    for (i, (_, w)) in tokens.iter().enumerate() {
        match *w {
            "(" | "[" | "{" => stack.push((i, 0usize)),
            ")" | "]" | "}" => {
                stack.pop();
            }
            "," => {
                if let Some((_, n)) = stack.last_mut() {
                    *n += 1
                }
            }
            _ => {}
        }
    }
    let (open, active) = stack.pop()?;
    if tokens[open].1 != "(" {
        return None;
    }
    let (start, id) = tokens[open.checked_sub(1)?];
    if !id.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let head = &text[..start];
    let at = json!({"line":head.matches('\n').count(),"character":head.rsplit('\n').next()?.encode_utf16().count()});
    let definition = imports::query(root, roots, docs, uri, "definition", &at)
        .or_else(|| symbols::query("definition", text, uri, &at, None))?;
    let url = definition["uri"].as_str()?;
    let external;
    let source = if let Some(doc) = docs.get(url) {
        doc.as_str()
    } else {
        external = fs::read_to_string(file(url)?).ok()?;
        &external
    };
    let offset = symbols::offset(source, &definition["range"]["start"])?;
    let rest = &source[offset..];
    let ts = lithium::source_tokens(rest);
    let mut header = 1;
    if ts.get(header)?.1 == ":" && ts.get(header + 1)?.1 == "=" {
        header += 1;
    }
    if ts.get(header)?.1 == "=" && matches!(ts.get(header + 1)?.1, "fn" | "function") {
        header += 2;
    }
    let first = lithium::after_generics(&ts, header).ok()?;
    if ts.get(first)?.1 != "(" {
        return None;
    }
    let mut params = Vec::new();
    let mut depth = 0usize;
    let mut param = ts[first].0 + 1;
    for (i, &(p, w)) in ts.iter().enumerate().skip(first + 1) {
        match w {
            "(" | "{" | "[" | "<" => depth += 1,
            ")" | "," if depth == 0 => {
                let arg = rest[param..p].trim();
                if !arg.is_empty() {
                    params.push(json!({"label":arg}))
                }
                if w == ")" {
                    return Some(
                        json!({"activeSignature":0,"activeParameter":active,"signatures":[{"label":&rest[..=p],"parameters":params}]}),
                    );
                }
                param = p + 1;
            }
            ">" if ts[i - 1].1 == "-" => {}
            ")" | "}" | "]" | ">" => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

#[test]
fn callable_bindings_and_methods() {
    for (decl, call) in [
        ("let f = fn(x: number) -> number return x end", "f("),
        ("f := fn(x: number) -> number return x end", "f("),
        ("local f = function(x: number) return x end", "f("),
        (
            "fn Obj.double(x: number) -> number return x * 2 end",
            "Obj.double(",
        ),
        (
            "fn Obj:double(x: number) -> number return x * 2 end",
            "Obj:double(",
        ),
    ] {
        let source = format!("let Obj = {{}}\n{decl}\n{call}");
        let docs = HashMap::from([("u".into(), source.clone())]);
        let result = query(
            Path::new("."),
            &Default::default(),
            &docs,
            "u",
            &json!({"line":2,"character":call.len()}),
        )
        .unwrap();
        assert_eq!(
            result["signatures"][0]["parameters"][0]["label"],
            "x: number"
        );
        let items = symbols::query(
            "completion",
            &source,
            "u",
            &json!({"line":2,"character":0}),
            None,
        )
        .unwrap();
        assert!(
            !items
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["label"] == "function")
        );
    }
}

#[test]
fn nested_signature() {
    let text = "fn apply<T>(\nvalue: T, cb: (T, T) -> number\n) -> number\n return cb(value,value)\nend\napply(pair(1,2), ";
    let docs = HashMap::from([("u".into(), text.to_string())]);
    let result = query(
        Path::new("."),
        &Default::default(),
        &docs,
        "u",
        &json!({"line":5,"character":17}),
    )
    .unwrap();
    assert_eq!(result["activeParameter"], 1);
    assert_eq!(
        result["signatures"][0]["parameters"][1]["label"],
        "cb: (T, T) -> number"
    );
}
