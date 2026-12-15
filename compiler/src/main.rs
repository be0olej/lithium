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
    #[serde(default)]
    packages: lithium::packages::Roots,
}
fn config(root: &Path) -> Result<Config, Box<dyn std::error::Error>> {
    Ok(toml::from_str(&fs::read_to_string(
        root.join("lithium.toml"),
    )?)?)
}
fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            collect(&e.path(), files)?
        } else if kind.is_file()
            && e.path()
                .extension()
                .is_some_and(|s| s == "lithlu" || s == "luau")
        {
            files.push(e.path())
        }
    }
    Ok(())
}
fn compile(path: &Path, roots: &lithium::packages::Roots) -> Result<String, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}:1:1: {e}", path.display()))?;
    let result = if path.extension().is_some_and(|s| s == "luau") {
        mlua::Compiler::new()
            .compile(source.trim_start_matches('\u{feff}'))
            .map(|_| source.clone())
            .map_err(|e| e.to_string())
    } else {
        lithium::compile_with_packages(&source, roots)
    };
    result.map_err(|e| {
        let line = error_line(&e, &source);
        format!("{}:{line}:1: {e}", path.display())
    })
}
// Check the actual directories before writing anything, including junctions
// and symlinks under an existing output tree.
fn output_paths(cfg: &Config, files: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let source = cfg.source.canonicalize()?;
    let mut paths = Vec::with_capacity(files.len());
    let mut seen = std::collections::HashSet::new();
    let mut dirs = std::collections::HashSet::new();
    for file in files {
        let relative = file.strip_prefix(&cfg.source).map_err(io::Error::other)?;
        let path = cfg.output.join(relative).with_extension("luau");
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("missing output directory"))?;
        if dirs.insert(parent.to_owned()) {
            fs::create_dir_all(parent)?;
            let dir = parent.canonicalize()?;
            if dir.starts_with(&source) {
                return Err(io::Error::other(
                    "output must be outside the source directory",
                ));
            }
        }
        let key = path.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            return Err(io::Error::other(format!(
                "duplicate output {}",
                path.display()
            )));
        }
        if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
            return Err(io::Error::other(format!(
                "unsafe output {}",
                path.display()
            )));
        }
        paths.push(path);
    }
    Ok(paths)
}
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?
    }
    // Replace the directory entry so an old output hard-linked to a source
    // file can never change that source in place.
    use std::io::Write;
    let temp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = file.write_all(data);
    drop(file);
    if let Err(error) = result.and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "lsp" => return lsp::serve(),
        [cmd, path] if cmd == "check" || cmd == "compile" => {
            let roots = if Path::new("lithium.toml").is_file() {
                config(Path::new("."))?.packages
            } else {
                Default::default()
            };
            let code = compile(Path::new(path), &roots)?;
            if cmd == "compile" {
                print!("{code}")
            }
        }
        [cmd] if cmd == "build" || cmd == "sourcemap" || cmd == "check" => {
            let cfg = config(Path::new("."))?;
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
                    .map(|p| compile(p, &cfg.packages))
                    .collect::<Result<Vec<_>, _>>()?;
                if cmd == "build" {
                    for (path, code) in output_paths(&cfg, &files)?.iter().zip(codes) {
                        write(path, code.as_bytes())?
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
