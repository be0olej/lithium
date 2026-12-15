use super::*;
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

fn range(line: usize, start: usize, end: usize) -> V {
    json!({"start":{"line":line,"character":start},"end":{"line":line,"character":end}})
}
fn hover(detail: &str) -> V {
    json!({"contents":{"kind":"plaintext","value":detail}})
}
fn segment(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn script_path(node: &Node, path: &Path, parts: &mut Vec<String>) -> bool {
    if node.file_paths.iter().any(|p| Path::new(p) == path) {
        return true;
    }
    for child in &node.children {
        parts.push(child.name.clone());
        if script_path(child, path, parts) {
            return true;
        }
        parts.pop();
    }
    false
}
fn resolve<'a>(root: &'a Node, uri: &str, chain: &str) -> Option<&'a Node> {
    let normalized = chain
        .replace("->", ".")
        .replace("=>", ".")
        .replace("?.", ".");
    let mut names = normalized.split('.');
    let mut path = vec![];
    match names.next()? {
        "game" => {}
        "workspace" => path.push("Workspace".into()),
        "script" => {
            if !script_path(root, &file(uri)?, &mut path) {
                return None;
            }
        }
        _ => return None,
    }
    for name in names {
        if name == "Parent" {
            path.pop()?;
        } else {
            path.push(name.into())
        }
    }
    path.iter()
        .try_fold(root, |node, n| node.children.iter().find(|c| c.name == *n))
}

pub(super) fn offset(text: &str, pos: &V) -> Option<usize> {
    let mut lines = text.split('\n');
    let row = pos["line"].as_u64()? as usize;
    let mut start = 0;
    for _ in 0..row {
        start += lines.next()?.len() + 1;
    }
    let col = pos["character"].as_u64()? as usize;
    Some(
        start
            + String::from_utf16(&lines.next()?.encode_utf16().take(col).collect::<Vec<_>>())
                .ok()?
                .len(),
    )
}

pub(super) fn code_at(text: &str, pos: &V) -> bool {
    let Some(end) = offset(text, pos) else {
        return false;
    };
    // A probe at the cursor disappears if the lexer is inside a string or comment.
    let mut probe = text[..end].to_owned();
    probe.push('$');
    lithium::source_tokens(&probe).last() == Some(&(end, "$"))
}

#[derive(Clone, Copy)]
struct Symbol<'a> {
    offset: usize,
    kind: u8,
    ty: Option<&'a str>,
}
type Symbols<'a> = BTreeMap<&'a str, Symbol<'a>>;

fn visible<'a>(text: &'a str, end: usize, receiver: Option<&str>) -> Symbols<'a> {
    let tokens = lithium::source_tokens(text);
    let word = |i: usize| tokens.get(i).map_or("", |t| t.1);
    let ident = |i| word(i).starts_with(|c: char| c == '_' || c.is_ascii_alphabetic());
    let binding = |i: usize, kind| {
        let kind = if (word(i + 1) == "=" && matches!(word(i + 2), "fn" | "function"))
            || (word(i + 1) == ":"
                && word(i + 2) == "="
                && matches!(word(i + 3), "fn" | "function"))
        {
            3
        } else {
            kind
        };
        let ty = match (word(i + 1), word(i + 2), word(i + 3)) {
            (":", "=", "new") => Some(word(i + 4)),
            (":", "=", _) => None,
            (":", ty, _) => Some(ty),
            ("=", "new", ty) => Some(ty),
            ("=", ty, ".") if word(i + 4) == "new" => Some(ty),
            _ => None,
        };
        (
            word(i),
            Symbol {
                offset: tokens[i].0,
                kind,
                ty,
            },
        )
    };
    let mut scopes = vec![Symbols::new()];
    let mut fields: BTreeMap<&str, Symbols<'_>> = BTreeMap::new();
    for (i, &(at, w)) in tokens.iter().enumerate() {
        if at > end {
            break;
        }
        let prev = word(i.wrapping_sub(1));
        if matches!(prev, "." | ":") && !text[tokens[i - 1].0..at].contains('\n') {
            continue;
        }
        let nested = scopes.len() > 1;
        let current = scopes.last_mut().unwrap();
        match w {
            "function" | "fn" if ident(i + 1) || matches!(word(i + 1), "(" | "<") => {
                let mut params = Symbols::new();
                let mut j = i + 1;
                if ident(j) {
                    while matches!(word(j + 1), "." | ":") && ident(j + 2) {
                        j += 2;
                    }
                    if j == i + 1 {
                        current.extend([binding(j, 3)]);
                    } else {
                        let owner = word(j - 2);
                        fields.entry(owner).or_default().extend([binding(j, 2)]);
                        if word(j - 1) == ":" {
                            params.insert(
                                "self",
                                Symbol {
                                    offset: tokens[j - 2].0,
                                    kind: 6,
                                    ty: Some(owner),
                                },
                            );
                        }
                    }
                    j += 1;
                }
                j = lithium::after_generics(&tokens, j).unwrap_or(j);
                if word(j) == "(" {
                    let mut depth = 1;
                    j += 1;
                    while depth > 0 && j < tokens.len() && tokens[j].0 <= end {
                        if depth == 1 && matches!(word(j - 1), "(" | ",") && ident(j) {
                            params.extend([binding(j, 6)]);
                        }
                        match word(j) {
                            "(" | "{" | "[" => depth += 1,
                            ")" | "}" | "]" => depth -= 1,
                            _ => {}
                        }
                        j += 1;
                    }
                }
                scopes.push(params);
            }
            "do" | "repeat" | "impl" | "extension" => scopes.push(Symbols::new()),
            "if" if !matches!(prev, "=" | "return" | "(" | ",") => scopes.push(Symbols::new()),
            "else" | "elseif" if nested => scopes.last_mut().unwrap().clear(),
            "end" | "until" if nested => {
                scopes.pop();
            }
            "struct" | "trait" | "type" | "interface" if ident(i + 1) => {
                let kind = match w {
                    "struct" => 22,
                    "type" => 25,
                    _ => 8,
                };
                current.extend([binding(i + 1, kind)]);
                let mut j = i + 2 + usize::from(word(i + 2) == "=");
                j = lithium::after_generics(&tokens, j).unwrap_or(j);
                if word(j) != "{" {
                    continue;
                }
                let mut members = Symbols::new();
                let mut depth = 1;
                j += 1;
                while depth > 0 && j < tokens.len() {
                    if depth == 1 && ident(j) && word(j + 1) == ":" {
                        members.extend([binding(j, 5)]);
                    }
                    match word(j) {
                        "(" | "{" | "[" => depth += 1,
                        ")" | "}" | "]" => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                fields.insert(word(i + 1), members);
            }
            "local" | "let" | "const" if !matches!(word(i + 1), "function" | "fn") => {
                let mutable = w == "let" && word(i + 1) == "mut" && ident(i + 2);
                let mut j = i + 1 + usize::from(mutable);
                while ident(j) {
                    current.extend([binding(j, if w == "local" || mutable { 6 } else { 21 })]);
                    if word(j + 1) != "," {
                        break;
                    }
                    j += 2;
                }
            }
            ":" if word(i + 1) == "=" && i > 0 => {
                let mut j = i - 1;
                while ident(j) {
                    current.extend([binding(j, 6)]);
                    if j < 2 || word(j - 1) != "," {
                        break;
                    }
                    j -= 2;
                }
            }
            _ => {}
        }
    }
    let mut all = Symbols::new();
    for scope in scopes {
        all.extend(scope);
    }
    if let Some(base) = receiver {
        let ty = all.get(base).and_then(|s| s.ty).unwrap_or(base);
        return fields.remove(ty).unwrap_or_default();
    }
    all
}

pub(super) fn query(
    method: &str,
    text: &str,
    uri: &str,
    pos: &V,
    tree: Option<&Node>,
) -> Option<V> {
    static CHAIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:^|[^\w.])((?:game|workspace|script)(?:(?:\.|\?\.|->|=>)\w+)*)$").unwrap()
    });
    let row = pos["line"].as_u64()? as usize;
    let col = pos["character"].as_u64()? as usize;
    let line = text.split('\n').nth(row)?;
    let byte = String::from_utf16(&line.encode_utf16().take(col).collect::<Vec<_>>())
        .ok()?
        .len();
    let prefix = &line[..byte];
    let before = prefix.trim_end_matches(segment);
    let name = &line[before.len()..line.len() - line[byte..].trim_start_matches(segment).len()];
    let complete = method.ends_with("completion");
    let info = method.ends_with("hover");
    let mut results = BTreeMap::new();
    let mut receiver = None;
    for sep in ["?.", "->", "=>", ".", ":"] {
        if let Some(base) = before.strip_suffix(sep) {
            if sep == ":" {
                receiver = Some(&base[base.trim_end_matches(segment).len()..]);
                break;
            }
            let Some(chain) = CHAIN.captures(base) else {
                receiver = Some(&base[base.trim_end_matches(segment).len()..]);
                break;
            };
            let node = resolve(tree?, uri, &chain[1])?;
            if complete {
                return Some(V::Array(
                    node.children
                        .iter()
                        .map(|c| json!({"label":c.name,"kind":6,"detail":c.class_name}))
                        .collect(),
                ));
            }
            let child = node.children.iter().find(|c| c.name == name)?;
            if info {
                return Some(hover(&format!("{} · {}", child.name, child.class_name)));
            }
            let target = Url::from_file_path(child.file_paths.first()?).ok()?;
            return Some(json!({"uri":target.as_str(),"range":range(0,0,0)}));
        }
    }
    let mut found = None;
    let end = offset(text, pos)?;
    for (label, symbol) in visible(text, end, receiver) {
        if !complete && name != label {
            continue;
        }
        let head = &text[..symbol.offset];
        let line_start = head.rfind('\n').map_or(0, |n| n + 1);
        let detail = text[line_start..].lines().next()?.trim();
        if complete {
            results.insert(
                label,
                json!({"label":label,"kind":symbol.kind,"detail":detail}),
            );
        } else if info {
            found = Some(hover(detail));
        } else {
            let row = head.bytes().filter(|b| *b == b'\n').count();
            let start = head[line_start..].encode_utf16().count();
            found = Some(json!({"uri":uri,"range":range(row,start,start+label.len())}));
        }
    }
    if complete && receiver.is_some() {
        return Some(V::Array(results.into_values().collect()));
    }
    if complete {
        for word in "const local new import export pub fn type async await try struct trait interface impl extension if let mut satisfies then else end return".split_whitespace() {
            results.entry(word).or_insert_with(|| json!({"label":word,"kind":14}));
        }
        Some(V::Array(results.into_values().collect()))
    } else {
        found
    }
}

#[test]
fn declarations() {
    let source = "let hp: number = 1\nlet mut score = 0\nx := 1\n  a, b := pair()\npub async fn load() -> number\npub fn save()\npub type Id = number\npub struct Point {}\npub const MAX = 2\nlet id = x satisfies Id\nprint(b)";
    let at = json!({"line":10,"character":6});
    let items = query("completion", source, "u", &at, None).unwrap();
    for (label, kind) in [
        ("hp", 21),
        ("score", 6),
        ("x", 6),
        ("a", 6),
        ("b", 6),
        ("load", 3),
        ("save", 3),
        ("Id", 25),
        ("Point", 22),
        ("MAX", 21),
        ("id", 21),
        ("fn", 14),
        ("mut", 14),
        ("pub", 14),
        ("satisfies", 14),
    ] {
        assert!(
            items
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["label"] == label && v["kind"] == kind),
            "{label}"
        );
    }
    assert_eq!(
        query("definition", source, "u", &at, None).unwrap()["range"],
        range(3, 5, 6)
    );
    assert_eq!(
        query("hover", source, "u", &at, None).unwrap(),
        hover("a, b := pair()")
    );
}

#[test]
fn navigation() {
    let mut root = Node::new("Game", "DataModel");
    let dir = std::env::current_dir().unwrap();
    let path = dir.join("Bag.lithlu");
    root.insert(Path::new("Bag.lithlu"), &path).unwrap();
    let request = |kind, s: &str| {
        query(
            kind,
            s,
            "file:///a.lithlu",
            &json!({"line":0,"character":s.encode_utf16().count()}),
            Some(&root),
        )
        .unwrap()
    };
    assert_eq!(request("completion", "game->")[0]["label"], "Bag");
    assert_eq!(
        request("definition", "game.Bag")["uri"],
        Url::from_file_path(path).unwrap().as_str()
    );
    assert_eq!(
        request("hover", "print('🚀', game=>Bag")["contents"]["value"],
        "Bag · ModuleScript"
    );
    let source = "const MAX = 64\nprint(MAX)";
    let at = json!({"line":1,"character":7});
    assert_eq!(
        query("definition", source, "u", &at, None).unwrap()["range"]["start"]["character"],
        6
    );
    assert_eq!(
        query("hover", source, "u", &at, None).unwrap()["contents"]["value"],
        "const MAX = 64"
    );
}

#[test]
fn scopes_and_fields() {
    let text = "interface Person { name: string }\nstruct Pair { x: number, y: number }\nfn greet(p: Person)\nlet inner = 1\np.\nend\n--[[\nlet bogus = 1\n]]\nlet pair = new Pair({x=1,y=2})\npair.\nprint()";
    let complete = |row, col| {
        query(
            "completion",
            text,
            "u",
            &json!({"line":row,"character":col}),
            None,
        )
        .unwrap()
    };
    assert_eq!(complete(4, 2)[0]["label"], "name");
    assert_eq!(complete(10, 5).as_array().unwrap().len(), 2);
    let outside = complete(11, 6);
    for label in ["inner", "p", "bogus"] {
        assert!(
            !outside
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == label)
        );
    }
    assert!(!code_at(text, &json!({"line":7,"character":4})));
    assert!(!code_at("print('abc')", &json!({"line":0,"character":8})));
    assert!(code_at(text, &json!({"line":4,"character":2})));
}
