use super::*;
use regex::Regex;
use std::sync::LazyLock;

static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*import\s+(?:(?:\*\s+as\s+)?(\w+)|\{([^}]*)\})\s+from\s+["']((?:\.\.?|@[\w-]+)/[^"']+)["']"#)
        .unwrap()
});
static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:(pub|export)\s+)?(?:local\s+)?(?:async\s+)?(fn|function|const|interface|trait|struct|type|let(?:\s+mut)?|local)\s+([a-zA-Z_]\w*(?:[.:][a-zA-Z_]\w*)*)").unwrap()
});

struct Entry {
    name: String,
    detail: String,
    kind: u8,
    range: V,
    public: bool,
}
fn entries(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut tokens = lithium::source_tokens(text).into_iter().peekable();
    let mut offset = 0;
    for (line, s) in text.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += s.len();
        while tokens.peek().is_some_and(|t| t.0 < start) {
            tokens.next();
        }
        if tokens
            .peek()
            .is_none_or(|t| t.0 != start + s.len() - s.trim_start().len())
        {
            continue;
        }
        let Some(cap) = DECL.captures(s) else {
            continue;
        };
        let id = cap.get(3).unwrap();
        let col = s[..id.start()].encode_utf16().count();
        let pos = |character: usize| json!({"line":line,"character":character});
        let kind = match &cap[2] {
            "fn" | "function" if id.as_str().contains(['.', ':']) => 6,
            _ if s[id.end()..]
                .trim_start()
                .strip_prefix('=')
                .is_some_and(|rest| {
                    matches!(
                        rest.trim_start().split(['(', '<', ' ', '\t']).next(),
                        Some("fn" | "function")
                    )
                }) =>
            {
                12
            }
            "fn" | "function" => 12,
            "const" | "let" => 14,
            "interface" | "trait" | "type" => 11,
            "struct" => 23,
            _ => 13,
        };
        entries.push(Entry {
            name: id.as_str().into(),
            detail: s.trim().to_owned(),
            kind,
            public: cap.get(1).is_some(),
            range: json!({"start":pos(col),"end":pos(col+id.len())}),
        });
    }
    entries
}
pub fn outline(text: &str) -> V {
    V::Array(entries(text).iter().map(|e|json!({"name":e.name,"kind":e.kind,"detail":e.detail,"range":e.range,"selectionRange":e.range})).collect())
}
fn module(
    root: &Path,
    roots: &lithium::packages::Roots,
    uri: &str,
    path: &str,
    docs: &HashMap<String, String>,
) -> Option<(String, String)> {
    let root = root.canonicalize().ok()?;
    let (base, extensions) = if let Some(alias) = path.strip_prefix('@') {
        let (key, name) = alias.split_once('/')?;
        let dir = lithium::packages::directory(roots, key)?;
        (root.join(dir).join(name), &["luau", "lua", "lithlu"][..])
    } else {
        (
            file(uri)?.parent()?.join(path),
            &["lithlu", "luau", "lua"][..],
        )
    };
    let mut candidates = Vec::new();
    if base
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| extensions.contains(&ext))
    {
        candidates.push(base);
    } else {
        for ext in extensions {
            let mut filename = base.as_os_str().to_owned();
            filename.push(format!(".{ext}"));
            candidates.push(PathBuf::from(filename));
            candidates.push(base.join(format!("init.{ext}")));
        }
    }
    for candidate in candidates {
        let Ok(canonical) = candidate.canonicalize() else {
            continue;
        };
        if !canonical.starts_with(&root) || !canonical.is_file() {
            continue;
        }
        let target = Url::from_file_path(&canonical).ok()?.to_string();
        if let Some((url, text)) = docs
            .iter()
            .find(|(u, _)| file(u).and_then(|p| p.canonicalize().ok()).as_ref() == Some(&canonical))
        {
            return Some((url.clone(), text.clone()));
        }
        return Some((target, fs::read_to_string(canonical).ok()?));
    }
    None
}
fn ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
pub fn query(
    root: &Path,
    roots: &lithium::packages::Roots,
    docs: &HashMap<String, String>,
    uri: &str,
    method: &str,
    pos: &V,
) -> Option<V> {
    let text = docs.get(uri)?;
    if !text.contains("import") {
        return None;
    }
    let line = pos["line"].as_u64()? as usize;
    let current = text.split('\n').nth(line)?;
    let prefix = String::from_utf16(
        &current
            .encode_utf16()
            .take(pos["character"].as_u64()? as usize)
            .collect::<Vec<_>>(),
    )
    .ok()?;
    let before = prefix.trim_end_matches(ident);
    let suffix = &current[before.len()..];
    let target = &suffix[..suffix.len() - suffix.trim_start_matches(ident).len()];
    let owner = before
        .strip_suffix(['.', ':'])
        .map(|s| &s[s.trim_end_matches(ident).len()..]);
    let completion = method.ends_with("completion");
    if completion && owner.is_none() {
        return None;
    }
    for (row, s) in text.lines().take(line + 1).enumerate() {
        let Some(c) = IMPORT.captures(s) else {
            continue;
        };
        if !symbols::code_at(
            text,
            &json!({"line":row,"character":s.encode_utf16().count()-s.trim_start().encode_utf16().count()}),
        ) {
            continue;
        }
        let member = if let Some(ns) = c.get(1) {
            if owner.is_none() && target == ns.as_str() && method.ends_with("definition") {
                let (url, _) = module(root, roots, uri, &c[3], docs)?;
                return Some(module_location(&url));
            }
            if owner != Some(ns.as_str()) {
                continue;
            }
            target
        } else {
            if owner.is_some() {
                continue;
            }
            let Some(original) = c[2].split(',').find_map(|entry| {
                let mut parts = entry
                    .trim()
                    .strip_prefix("type ")
                    .unwrap_or(entry.trim())
                    .split_whitespace();
                let first = parts.next()?;
                (parts.last().unwrap_or(first) == target).then_some(first)
            }) else {
                continue;
            };
            original
        };
        let (url, data) = module(root, roots, uri, &c[3], docs)?;
        let mut exports = public_entries(&data).into_iter();
        if completion {
            return Some(V::Array(exports.map(|e|json!({"label":e.name,"detail":e.detail,"kind":match e.kind{12=>3,14=>21,23=>22,_=>8}})).collect()));
        }
        let Some(e) = exports.find(|e| e.name == member) else {
            return (method.ends_with("definition") && !url.ends_with(".lithlu"))
                .then(|| module_location(&url));
        };
        return Some(if method.ends_with("hover") {
            json!({"contents":{"kind":"plaintext","value":e.detail}})
        } else {
            json!({"uri":url,"range":e.range})
        });
    }
    None
}

fn module_location(url: &str) -> V {
    let start = json!({"line":0,"character":0});
    json!({"uri":url,"range":{"start":start,"end":start}})
}

// Recognize the common Luau pattern "function M.foo(...) ... end; return M".
// Wally wrappers that call require remain opaque and link to the file itself.
fn public_entries(text: &str) -> Vec<Entry> {
    let tokens = lithium::source_tokens(text);
    let module = match tokens.as_slice() {
        [.., (_, "return"), (_, name)] | [.., (_, "return"), (_, name), (_, ";")] => Some(*name),
        _ => None,
    };
    entries(text)
        .into_iter()
        .filter_map(|mut e| {
            if e.public {
                return Some(e);
            }
            let (owner, member) = e.name.split_once(['.', ':'])?;
            if Some(owner) != module {
                return None;
            }
            let start = e.range["start"]["character"].as_u64()? + owner.len() as u64 + 1;
            e.range["start"]["character"] = json!(start);
            e.name = member.to_owned();
            e.kind = 12;
            Some(e)
        })
        .collect()
}

#[test]
fn relative_luau_and_wally() {
    let root = std::env::temp_dir().join(format!("lithium-lsp-imports-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let uri = Url::from_file_path(root.join("main.lithlu"))
        .unwrap()
        .to_string();
    let roots = lithium::packages::Roots::from([(
        "custom".into(),
        lithium::packages::Root::Folder {
            path: "vendor".into(),
            mount: "ReplicatedStorage.Lib".into(),
        },
    )]);
    for (import, file) in [
        ("@custom/Math", "vendor/Math.luau"),
        ("@pesde/UI", "roblox_packages/UI.luau"),
        ("./foo", "foo.luau"),
        ("./foo.luau", "foo.luau"),
        ("@wally/UI", "Packages/UI.lua"),
        ("@wally-server/Data", "ServerPackages/Data.luau"),
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source = if import.starts_with('@') {
            "return require(script.Parent._Index.Other)"
        } else {
            "local M = {}\nfunction M.foo(x) return x end\nreturn M"
        };
        fs::write(&path, source).unwrap();
        let docs = HashMap::from([(
            uri.clone(),
            format!("import Foo from '{import}'\nFoo.foo()"),
        )]);
        for col in [1, 5] {
            let response = query(
                &root,
                &roots,
                &docs,
                &uri,
                "definition",
                &json!({"line":1,"character":col}),
            )
            .unwrap();
            assert!(response["uri"].as_str().unwrap().ends_with(file));
            assert_eq!(
                response["range"]["start"]["line"],
                usize::from(col == 5 && !import.starts_with('@'))
            );
        }
        fs::remove_file(path).unwrap();
    }
    for sub in ["Packages", "ServerPackages", "roblox_packages", "vendor"] {
        fs::remove_dir(root.join(sub)).unwrap();
    }
    fs::remove_dir(root).unwrap();
}
