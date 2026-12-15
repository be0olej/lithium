//! Keep the public examples in sync with the actual compiler.
use std::{fs, path::Path};

#[test]
fn documentation_examples() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs");
    for page in fs::read_dir(docs).unwrap() {
        let path = page.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        let markdown = fs::read_to_string(&path).unwrap();
        let mut lines = markdown.lines().enumerate();
        let mut generated = Vec::new();
        while let Some((row, line)) = lines.next() {
            if !matches!(line.trim(), "```lua" | "```luau" | "```lithlu") {
                continue;
            }
            let mut code = String::new();
            loop {
                let (_, next) = lines.next().expect("unclosed example");
                if next.trim() == "```" {
                    break;
                }
                code.push_str(next);
                code.push('\n');
            }
            let site = format!("{}:{}", path.display(), row + 2);
            let output = lithium::compile(&code).unwrap_or_else(|e| panic!("{site}: {e}"));
            let lua = mlua::Lua::new();
            lua.load("print = function(...) end").exec().unwrap();
            match path.file_stem().and_then(|x| x.to_str()) {
                Some("walkthrough") => {
                    assert!(lua.load(&output).eval::<bool>().unwrap(), "{site}");
                    generated.push(output.split_whitespace().collect::<String>());
                }
                Some("index") => {
                    let exports = lua.load(output).eval::<mlua::Table>().unwrap();
                    assert_eq!(exports.get::<i64>("startingHealth").unwrap(), 100);
                    assert_eq!(exports.get::<i64>("emptyHealth").unwrap(), 0);
                }
                Some("constructs" | "syntax") => {
                    lua.load(output)
                        .exec()
                        .unwrap_or_else(|e| panic!("{site}: {e}"));
                }
                _ => {}
            }
        }
        if path.ends_with("walkthrough.md") {
            assert_eq!(generated.len(), 2);
            assert_eq!(generated[0], generated[1], "the printed Luau changed");
        }
    }
}
