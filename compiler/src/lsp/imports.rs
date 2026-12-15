use super::*;
use regex::Regex;
use std::sync::LazyLock;

static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*import\s+(?:\*\s+as\s+(\w+)|\{([^}]*)\})\s+from\s+["'](\.\.?/[^"']+)["']"#)
        .unwrap()
});
static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:(pub|export)\s+)?(?:local\s+)?(?:async\s+)?(fn|function|const|interface|trait|struct|type|let(?:\s+mut)?|local)\s+([a-zA-Z_]\w*)").unwrap()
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
    uri: &str,
    path: &str,
    docs: &HashMap<String, String>,
) -> Option<(String, String)> {
    let base = file(uri)?.parent()?.join(path);
    let root = root.canonicalize().ok()?;
    for candidate in [base.with_extension("lithlu"), base.join("init.lithlu")] {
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
        .strip_suffix('.')
        .map(|s| &s[s.trim_end_matches(ident).len()..]);
    let completion = method.ends_with("completion");
    if completion && owner.is_none() {
        return None;
    }
    for s in text.lines().take(line + 1) {
        let Some(c) = IMPORT.captures(s) else {
            continue;
        };
        let member = if let Some(ns) = c.get(1) {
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
        let (url, data) = module(root, uri, &c[3], docs)?;
        let mut exports = entries(&data).into_iter().filter(|e| e.public);
        if completion {
            return Some(V::Array(exports.map(|e|json!({"label":e.name,"detail":e.detail,"kind":match e.kind{12=>3,14=>21,23=>22,_=>8}})).collect()));
        }
        let e = exports.find(|e| e.name == member)?;
        return Some(if method.ends_with("hover") {
            json!({"contents":{"kind":"plaintext","value":e.detail}})
        } else {
            json!({"uri":url,"range":e.range})
        });
    }
    None
}
