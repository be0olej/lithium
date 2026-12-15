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

pub(super) fn query(
    method: &str,
    text: &str,
    uri: &str,
    pos: &V,
    tree: Option<&Node>,
) -> Option<V> {
    static DECL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:export\s+)?(?:local\s+)?(?:async\s+)?(function|const|struct|interface|trait|type|local)\s+([a-zA-Z_]\w*)").unwrap()
    });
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
    for sep in ["?.", "->", "=>", "."] {
        if let Some(base) = before.strip_suffix(sep) {
            let chain = CHAIN.captures(base)?;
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
    for (i, l) in text.lines().enumerate().take(row + 1) {
        let Some(cap) = DECL.captures(l) else {
            continue;
        };
        let m = cap.get(2)?;
        let label = m.as_str();
        let start = l[..m.start()].encode_utf16().count();
        let detail = l.trim();
        if complete {
            let kind = match &cap[1] {
                "function" => 3,
                "const" => 21,
                "struct" => 22,
                "interface" | "trait" => 8,
                "type" => 25,
                _ => 6,
            };
            results.insert(label, json!({"label":label,"kind":kind,"detail":detail}));
        } else if name == label {
            found = Some(if info {
                hover(detail)
            } else {
                json!({"uri":uri,"range":range(i,start,start+label.len())})
            });
        }
    }
    if complete {
        for word in "const local new import export function type async await try struct trait interface impl extension if let then else end return".split_whitespace(){
 results.entry(word).or_insert_with(||json!({"label":word,"kind":14}));
 }
        Some(V::Array(results.into_values().collect()))
    } else {
        found
    }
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
