# Learn Lithium

Lithium adds syntax to Luau. You write a `.lithlu` file, and the Rust compiler produces a `.luau` file that your Luau environment can run. You can keep using ordinary Luau functions, tables and loops.

**New to interfaces and structs?** Start with [one stack of wood](/walkthrough). You'll give a table a method and see why a function that only needs a count can also accept a plain table.

## Install the compiler

Install stable Rust and a C++ compiler for the bundled Luau frontend. On Windows, choose **Desktop development with C++** in Visual Studio Build Tools. If you already have the repository, run only the last two commands from its root.

```sh
git clone https://github.com/be0olej/lithium.git
cd lithium
cargo install --path compiler --locked
lithium build
```

The sample project contains two files. Open `out/inventory.luau` to see the generated module and `out/example.luau` to see how it's used. The build also creates [sourcemap.json](/project) so tools can find the original sources.

## Compile one file

Save this as `src/health.lithlu`.

```lua
interface Player { health: number? }

fn healthOf(player: Player?) -> number
    return player?.health ?? 100
end

pub const startingHealth = healthOf(nil)
pub const emptyHealth = healthOf({ health = 0 })
```

A **field** is a named value in a table. Here, `health` may hold a number or `nil`. The parameter `player` can also be `nil`. The function reads the field if the player exists and uses 100 only when the result is `nil`. That preserves a health value of zero.

```sh
lithium check src/health.lithlu
lithium compile src/health.lithlu
```

The first command checks the file. The second prints the generated Luau. Neither command runs the program. When a Luau host loads the module, it returns a table with `startingHealth = 100` and `emptyHealth = 0`. Run `lithium build` again to write `out/health.luau`.

## Pick a guide

| I want to… | Read |
| --- | --- |
| Understand a type, a value and a method | [One stack of wood](/walkthrough) |
| Choose between a plain table, an interface and a struct | [Structs, interfaces and traits](/constructs) |
| Declare variables, write generic functions or check a table | [Bindings and types](/syntax) |
| Handle missing values or Roblox children | [Safe access](/operators) |
| Share code between files | [Modules](/modules) |
| Use a library from Wally, pesde or another manager | [Luau packages](/packages) |
| Wait for work that might fail | [Async and futures](/futures) |
| Configure a project or use the map in another tool | [Projects and sourcemaps](/project) |
| Get completion and navigate to definitions | [VS Code](/editor) |

## What a successful check means

Lithium recognizes constructor shorthand, passes through valid Luau, and rewrites extended syntax when needed. The embedded Luau compiler checks the resulting syntax. Lithium also checks some direct reassignments and literal type mismatches in extended code.

The generated `--!strict` header asks a Luau analyzer to check types. Run an analyzer on the generated files for checks such as whether a function returns the promised type or an implementation provides every required method. Diagnostics can refer to generated line numbers when a declaration expands into several lines.

[See the compiler pipeline on GitHub](https://github.com/be0olej/lithium/blob/main/compiler/src/lib.rs)
