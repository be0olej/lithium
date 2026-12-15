mod lsp;
fn error_line(e: &str, source: &str) -> usize {
    e.strip_prefix("syntax error: ")
        .or_else(|| e.strip_prefix("line "))
        .and_then(|s| s.split_once(':'))
        .and_then(|(n, _)| n.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, source.lines().count().max(1))
}
use serde::Deserialize;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    source: PathBuf,
    output: PathBuf,
    sourcemap: PathBuf,
    name: String,
    mount: String,
}
fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            collect(&e.path(), files)?
        } else if kind.is_file() && e.path().extension().is_some_and(|s| s == "lithlu") {
            files.push(e.path())
        }
    }
    Ok(())
}
fn compile(path: &Path) -> Result<String, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}:1:1: {e}", path.display()))?;
    lithium::compile(&source).map_err(|e| {
        let line = error_line(&e, &source);
        format!("{}:{line}:1: {e}", path.display())
    })
}
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?
    }
    fs::write(path, data)
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "lsp" => return lsp::serve(),
        [cmd, path] if cmd == "check" || cmd == "compile" => {
            let code = compile(Path::new(path))?;
            if cmd == "compile" {
                print!("{code}")
            }
        }
        [cmd] if cmd == "build" || cmd == "sourcemap" || cmd == "check" => {
            let cfg: Config = toml::from_str(&fs::read_to_string("lithium.toml")?)?;
            if cfg.sourcemap.extension().is_none_or(|s| s != "json") {
                return Err("sourcemap must end in .json".into());
            }
            let mut files = vec![];
            collect(&cfg.source, &mut files)?;
            files.sort();
            let map = lithium::sourcemap::generate(
                &cfg.name,
                &cfg.mount,
                &cfg.source,
                files.iter().map(PathBuf::as_path),
            )?;
            if cmd != "sourcemap" {
                let codes = files
                    .iter()
                    .map(|p| compile(p))
                    .collect::<Result<Vec<_>, _>>()?;
                if cmd == "build" {
                    for (file, code) in files.iter().zip(codes) {
                        write(
                            &cfg.output
                                .join(file.strip_prefix(&cfg.source)?)
                                .with_extension("luau"),
                            code.as_bytes(),
                        )?
                    }
                }
            }
            if cmd != "check" {
                write(&cfg.sourcemap, &serde_json::to_vec_pretty(&map)?)?
            }
            println!("{} files", files.len())
        }
        _ => {
            return Err(
                "usage: lithium build | check [file.lithlu] | compile file.lithlu | sourcemap | lsp".into(),
            );
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
