use lithium::sourcemap::{Node, generate};
use lsp_server::{Connection, Message, Notification, Response};
use serde_json::{Value as V, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
use url::Url;
mod imports;
mod signature;
mod symbols;

fn project(root: &Path) -> Option<Node> {
    let cfg: super::Config =
        toml::from_str(&fs::read_to_string(root.join("lithium.toml")).ok()?).ok()?;
    let dir = root.join(cfg.source);
    let mut paths = vec![];
    super::collect(&dir, &mut paths).ok()?;
    generate(
        &cfg.name,
        &cfg.mount,
        &dir,
        paths.iter().map(PathBuf::as_path),
    )
    .ok()
}
fn file(uri: &str) -> Option<PathBuf> {
    Url::parse(uri).ok()?.to_file_path().ok()
}
fn diagnostic(text: &str, roots: &lithium::packages::Roots) -> Vec<V> {
    let Err(error) = lithium::compile_with_packages(text, roots) else {
        return vec![];
    };
    let line = super::error_line(&error, text) - 1;
    vec![json!({"severity":1,"source":"Lithium","message":error,
 "range":{"start":{"line":line,"character":0},"end":{"line":line,"character":text.lines().nth(line).unwrap_or("").encode_utf16().count()}}})]
}
pub fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let (connection, threads) = Connection::stdio();
    let init = connection.initialize(json!({
    "textDocumentSync":{"openClose":true,"change":1,"save":true},
    "signatureHelpProvider":{"triggerCharacters":["(",","]},"documentSymbolProvider":true,"hoverProvider":true,"definitionProvider":true,
    "completionProvider":{"triggerCharacters":[".",">"]}
    }))?;
    let root = init["rootUri"]
        .as_str()
        .and_then(file)
        .unwrap_or(std::env::current_dir()?);
    let mut tree = project(&root);
    let mut roots = super::config(&root).map(|c| c.packages).unwrap_or_default();
    let mut docs = HashMap::<String, String>::new();
    for msg in &connection.receiver {
        match msg {
            Message::Request(req) => {
                if connection.handle_shutdown(&req)? {
                    break;
                }
                let uri = req.params["textDocument"]["uri"].as_str().unwrap_or("");
                let result = match req.method.as_str() {
                    "textDocument/signatureHelp" => Response::new_ok(
                        req.id,
                        signature::query(&root, &roots, &docs, uri, &req.params["position"]),
                    ),
                    "textDocument/documentSymbol" => {
                        Response::new_ok(req.id, docs.get(uri).map(|s| imports::outline(s)))
                    }
                    "textDocument/completion"
                    | "textDocument/hover"
                    | "textDocument/definition" => {
                        let answer = docs.get(uri).and_then(|s| {
                            if !symbols::code_at(s, &req.params["position"]) {
                                return None;
                            }
                            if let Some(result) = imports::query(
                                &root,
                                &roots,
                                &docs,
                                uri,
                                &req.method,
                                &req.params["position"],
                            ) {
                                return Some(result);
                            }
                            symbols::query(
                                &req.method,
                                s,
                                uri,
                                &req.params["position"],
                                tree.as_ref(),
                            )
                        });
                        Response::new_ok(req.id, answer)
                    }
                    _ => Response::new_err(req.id, -32601, "Unsupported request".into()),
                };
                connection.sender.send(result.into())?;
            }
            Message::Notification(n) => {
                let d = &n.params["textDocument"];
                let uri = d["uri"].as_str().unwrap_or("");
                let diagnostics = match n.method.as_str() {
                    "workspace/didChangeWatchedFiles" | "textDocument/didSave" => {
                        tree = project(&root);
                        roots = super::config(&root).map(|c| c.packages).unwrap_or_default();
                        continue;
                    }
                    "textDocument/didClose" => {
                        docs.remove(uri);
                        vec![]
                    }
                    "textDocument/didOpen" | "textDocument/didChange" => {
                        let Some(text) = d["text"].as_str().or_else(|| {
                            n.params["contentChanges"].as_array()?.last()?["text"].as_str()
                        }) else {
                            continue;
                        };
                        docs.insert(uri.to_owned(), text.to_owned());
                        diagnostic(text, &roots)
                    }
                    _ => continue,
                };
                let mut payload = json!({"uri":uri,"diagnostics":diagnostics});
                if d["version"].is_number() {
                    payload["version"] = d["version"].clone();
                }
                connection.sender.send(
                    Notification::new("textDocument/publishDiagnostics".into(), payload).into(),
                )?;
            }
            _ => {}
        }
    }
    drop(connection);
    threads.join()?;
    Ok(())
}
