# Projects and sourcemaps

A **project** tells Lithium where to find your code and how to organize the result. Run project commands from the directory containing `lithium.toml`. The five top-level fields below are required. You can also add an optional [packages table](/packages) for dependency mappings.

```toml
source = "src"
output = "out"
sourcemap = "sourcemap.json"
name = "Lithium"
mount = "ReplicatedStorage"
```

| Field | Purpose |
| --- | --- |
| `source` | Recursively scan this directory for `.lithlu` and `.luau` files. |
| `output` | Write the same directory structure here. Compile Lithium files and preserve existing Luau source bytes. |
| `sourcemap` | Write the instance tree to this JSON file. |
| `name` | Set the name of the root node in the tree. |
| `mount` | Place the source tree under this Roblox service in the map. |

Choose an output folder outside the source directory. Generated files with matching names are overwritten. Remove stale outputs after renaming or deleting sources. Two files cannot claim the same output. For example, choose either `Shop.lithlu` or `Shop.luau` in one directory.

| Command | Result |
| --- | --- |
| `lithium build` | Compile the source tree and write the map |
| `lithium check` | Validate the project without writing |
| `lithium check src/example.lithlu` | Validate one file |
| `lithium compile src/example.lithlu` | Print generated Luau |
| `lithium sourcemap` | Write just the instance tree without compiling |
| `lithium lsp` | Start the language server. The [VS Code extension](/editor) runs this for you. |

## Read the sourcemap

A **sourcemap** connects files on disk to instances in a Roblox game. With the settings above, `src/Bag/View.client.luau` belongs at `game.ReplicatedStorage.Bag.View`. The editor uses this relationship for suggestions and navigation. The map itself never creates instances in Studio.

### Use the map in another tool

Lithium builds a Rojo-style JSON instance tree in Rust. No external executable or project JSON is required. The root is a DataModel named by **name**. Its child is the service chosen by **mount**. Each node has **name** and **className**. Empty **children** and **filePaths** arrays are omitted. Paths point to original files and use forward slashes. Resolve relative paths from the project directory.

| Source | Instance below the service | Class |
| --- | --- | --- |
| src/Bag/init.lithlu | Bag | ModuleScript |
| src/Bag/View.client.lithlu | Bag.View | LocalScript |
| src/Save.server.lithlu | Save | Script |

The same suffix rules apply to `.luau` files. An init script turns its parent folder into the script itself. A folder without an init script becomes a Folder. Keep init scripts below the service root. Two files defining the same instance cause an error. This map describes one mounted tree. It does not map generated line numbers or interpret Rojo project files.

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
