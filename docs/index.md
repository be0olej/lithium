# Lithium

Lithium turns `.lithlu` source into readable Luau. Start with the two modules in `src`. The inventory module caps a stack at 64 items. The example adds three pieces of wood to five and prints **Wood 5 8** when loaded in a compatible host.

## Install and build

Install stable Rust and a C++ toolchain for the embedded Luau compiler. On Windows select Desktop development with C++ in Visual Studio Build Tools. Open a terminal in the repository root.

```sh
cargo install --path compiler --locked
lithium build
```

Open `out/example.luau` to inspect the result. The build also writes [sourcemap.json](/project). You can skip installation during development by running `cargo run -- build`.

## Write your first file

Save this as `src/health.lithlu`.

```lua
type Player = { health: number? }
local function health(player: Player?): number
    local hp = player?.health ?? 100
    return hp
end
export const startingHealth = health(nil)
```

Run `lithium compile src/health.lithlu` to print Luau. The exported value is 100. Change the argument to `{ health = 0 }` and it becomes 0. Only nil triggers the fallback.

## What gets checked

Lithium passes valid Luau through with a strict header. For extended code it rewrites tokens and validates the result with the embedded Luau compiler. Use a separate Luau analyzer on generated files for static types and trait conformance. This early version can report positions in generated code. Keep new declarations on separate lines.

Continue with [bindings, functions and type checks](/syntax), [safe access](/operators) or [set up VS Code](/editor).
