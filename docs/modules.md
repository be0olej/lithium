# Constants and modules

A **module** is a file that shares selected names with other files. The author **exports** those names. A caller **imports** the ones it needs. A shop can keep its inventory rules in one module so every caller uses the same limit.

## Write the inventory module

Save this as `src/inventory.lithlu`.

```lua
pub type Item = { name: string, count: number }
pub const MAX = 64

fn cap(count: number) -> number
    return math.min(MAX, count)
end

pub fn add(item: Item, amount: number) -> number
    return cap(item.count + amount)
end
```

Each declaration has a different job.

| Name | What another file can do |
| --- | --- |
| `Item` | Describe an inventory table in a type annotation. |
| `MAX` | Read the shared limit of 64. |
| `add` | Compute a capped count. The caller chooses whether to store the result. |
| `cap` | Nothing directly. This helper is local to the inventory module. |

Use `pub` at file scope to mark a declaration as public. You can change how `cap` works without asking callers to change how they call `add`.

## Use the module

Save this as `src/shop.lithlu`, beside the inventory file. This example assumes your runtime supports relative string paths in `require`.

```lua
import { add, MAX as limit, type Item } from "./inventory"

let oak: Item = { name = "Oak", count = 60 }
oak.count = add(oak, 8)
print(oak.count == limit) -- true
```

The call requests eight more pieces. The helper caps 68 at 64. Assigning the result to `oak.count` updates a field, so the [fixed binding](/syntax) `oak` stays intact.

The import selects three names with one call to `require`.

- `add` keeps its original name.
- `MAX as limit` gives the value a local name. Other files still import it as `MAX`.
- `type Item` creates a local type alias. Without `type`, Lithium would try to read a runtime field named `Item`.

Check both files with `lithium check` from your [project root](/project). To see how the compiler translates each side, run these commands.

```sh
lithium compile src/inventory.lithlu
lithium compile src/shop.lithlu
```

Compilation prints the generated Luau. Run the generated shop script in a compatible runtime to see the printed result.

## Keep names together with a namespace

When a file uses several related functions, importing the whole module makes their origin visible at each call. This is an alternative version of `shop.lithlu`.

```lua
import * as Inventory from "./inventory"

let oak: Inventory.Item = { name = "Oak", count = 60 }
oak.count = Inventory.add(oak, 8)
print(Inventory.MAX) -- 64
```

Use a named import for a small selection of names. Use a namespace when multiple modules offer a function like `add` or when you want to group a module's API under one name. Lithium checks direct reassignment of imported values and namespace bindings. That check does not freeze the returned table.

## Understand what a module returns

For the inventory example, Lithium emits a local constant binding, local functions, a Luau `export type` declaration and a final return table containing `MAX` and `add`. The type alias has no runtime value. Leave out a manual top-level return when Lithium generates that table.

The longer spellings work too. This module provides the same public names as the first example.

```lua
export type Item = { name: string, count: number }
export const MAX = 64

export fn add(item: Item, amount: number) -> number
    return math.min(MAX, item.count + amount)
end
```

You can also publish [structs, interfaces and traits](/constructs), or use [`pub async fn`](/futures) for a function that returns a future.

### Modules that only share types

Even an import containing only type names emits a runtime `require`. Loading the module can therefore run its top-level code. Keep shared type files free of initialization work when possible.

A file containing only ordinary Luau `export type` declarations can pass through unchanged. If your runtime expects a returned value, supply one explicitly in that plain Luau file.

```lua
export type Item = { name: string, count: number }
return {}
```

## Resolve paths in your runtime

Relative paths pass through to `require`. See [Luau packages](/packages) for Wally and configured aliases. A project sourcemap describes the instance tree. It does not configure runtime aliases or convert strings to ModuleScript references.

For example, this line depends on your runtime resolving the `@packages` alias.

```lua
import * as React from "@packages/react"
print(React)
```

For a Roblox script beside an inventory ModuleScript, you can use Luau's ordinary instance-based `require` directly.

```lua
local Inventory = require(script.Parent.inventory)
local oak: Inventory.Item = { name = "Oak", count = 60 }
print(Inventory.add(oak, 8)) -- 64
```

If compilation succeeds but loading fails, check the generated folder layout, module name and runtime path rules. If a loaded value is `nil`, check that its spelling matches the export and that you imported a value rather than a type.
