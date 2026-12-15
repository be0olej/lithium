use lsp_server::Message;
use serde_json::{Value, json};
use std::{
    io::{BufReader, Write},
    process::{Command, Stdio},
};
use url::Url;

#[test]
fn edit_and_navigate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let uri = Url::from_file_path(root.join("src/example.lithlu"))
        .unwrap()
        .to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lithium"))
        .arg("lsp")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut send = |mut v: Value| {
        v["jsonrpc"] = json!("2.0");
        let data = v.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{}", data.len(), data).unwrap();
        input.flush().unwrap();
    };
    let mut read = || serde_json::to_value(Message::read(&mut output).unwrap().unwrap()).unwrap();
    send(json!({"id":1,"method":"initialize","params":{"capabilities":{}}}));
    assert_eq!(read()["result"]["capabilities"]["hoverProvider"], true);
    send(json!({"method":"initialized","params":{}}));
    send(
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":1,"text":"local x ="}}}),
    );
    assert_eq!(read()["params"]["diagnostics"][0]["severity"], 1);
    send(
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"local x = script.Parent.inventory"}]}}),
    );
    assert_eq!(read()["params"]["diagnostics"], json!([]));
    send(
        json!({"id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":27}}}),
    );
    assert!(
        read()["result"]["uri"]
            .as_str()
            .unwrap()
            .ends_with("/inventory.lithlu")
    );
    let inventory = Url::from_file_path(root.join("src/inventory.lithlu"))
        .unwrap()
        .to_string();
    send(
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":inventory,"version":1,"text":"pub fn double(x: number) -> number\n return x * 2\nend\nlet hidden = 0"}}}),
    );
    assert_eq!(read()["params"]["diagnostics"], json!([]));
    let source = "import * as Bag from \"./inventory\"\nimport { double as twice } from \"./inventory\"\nlet n = Bag.double(twice(3))";
    send(
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":3},"contentChanges":[{"text":source}]}}),
    );
    assert_eq!(read()["params"]["diagnostics"], json!([]));
    send(
        json!({"id":4,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":12}}}),
    );
    let response = read();
    assert_eq!(response["result"][0]["label"], "double");
    assert_eq!(response["result"].as_array().unwrap().len(), 1);
    send(
        json!({"id":5,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":21}}}),
    );
    assert_eq!(read()["result"]["uri"], inventory);
    send(
        json!({"id":6,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":uri}}}),
    );
    assert_eq!(read()["result"][0]["name"], "n");
    send(json!({"id":3,"method":"shutdown","params":null}));
    assert_eq!(read()["id"], 3);
    send(json!({"method":"exit","params":null}));
    drop(input);
    assert!(child.wait().unwrap().success());
}
