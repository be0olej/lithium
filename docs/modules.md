# Constants and modules

## Bind a name once

```lua
const MAX: number = 64
const counts = { apples = 3 }
counts.apples += 1
```

Lithium emits a local variable and checks direct reassignments during compilation. Writing `MAX = 65` or `MAX += 1` is an error. Tables remain mutable. Use one initialized name per declaration. The check tracks simple scopes and may miss writes or flag valid shadowing inside complex nested expressions.

## Publish a module

In `inventory.lithlu`, export the public names at file scope. Keep helpers private with `local`.

```lua
export type Item = { name: string, count: number }
export const MAX = 64

export function add(item: Item, amount: number): number
    return math.min(MAX, item.count + amount)
end
```

Lithium appends a return table for value exports. Leave out a manual return when using these exports. Types use Luau's native `export type`. You can also publish an `export async function` or an `export struct`.

## Import by name or namespace

In a sibling file, select values and types together. Use `as` to choose a local name.

```lua
import { add, MAX as limit, type Item } from "./inventory"

local item: Item = { name = "apple", count = 3 }
print(add(item, 2), limit)
```

A named import emits one `require` plus local bindings and type aliases. For the entire module, use a namespace.

```lua
import * as React from "@packages/react"
```

Paths are passed unchanged to `require`. Configure aliases such as `@packages` in the target runtime. If your Roblox setup expects ModuleScript instances, use ordinary Luau `local inventory = require(script.Parent.inventory)` instead.
