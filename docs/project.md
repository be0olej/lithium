# Projects and sourcemaps

Run commands from the directory containing `lithium.toml`. All five fields are required.

```toml
source = "src"
output = "out"
sourcemap = "sourcemap.json"
name = "Lithium"
mount = "ReplicatedStorage"
```

Use a dedicated output directory. Generated files with matching names are overwritten. Remove stale outputs after renaming or deleting sources.

| Command | Result |
| --- | --- |
| `lithium build` | Compile the source tree and write the map |
| `lithium check` | Validate the project without writing |
| `lithium check src/example.lithlu` | Validate one file |
| `lithium compile src/example.lithlu` | Print generated Luau |
| `lithium sourcemap` | Write just the instance tree without compiling |

## Use the map in another tool

Lithium builds a Rojo-style JSON instance tree in Rust. No external executable or project JSON is required. The root is a DataModel named by **name**. Its child is the service chosen by **mount**. Each node has **name** and **className**. Empty **children** and **filePaths** arrays are omitted. Paths point to original files and use forward slashes. Resolve relative paths from the project directory.

| Source | Instance below the service | Class |
| --- | --- | --- |
| src/Bag/init.lithlu | Bag | ModuleScript |
| src/Bag/View.client.lithlu | Bag.View | LocalScript |
| src/Save.server.lithlu | Save | Script |

A folder without an init script becomes a Folder. Keep init scripts below the service root. Two files defining the same instance cause an error. This map describes one mounted tree. It does not map generated line numbers or interpret Rojo project files.

## Rust integration

Add the compiler directory as a path dependency named lithium and include serde_json. The API accepts an in-memory list of source paths.

```rust
use std::path::Path;
use lithium::sourcemap::generate;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let files = ["src/Bag/init.lithlu", "src/Bag/View.client.lithlu"].map(Path::new);
    let root = generate("Game", "ReplicatedStorage", Path::new("src"), files)?;
    println!("{}", serde_json::to_string_pretty(&root)?);
    Ok(())
}
```

For custom trees, construct `Node::new(name, class)` and call `insert(relative_path, source_path)` on a node. Use `lithium::compile(source)` independently to obtain Luau text.
