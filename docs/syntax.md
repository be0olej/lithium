# Bindings, functions and type checks

The [inventory example](https://github.com/be0olej/lithium/blob/main/examples/inventory.lithlu) uses all three features. Run `lithium compile examples/inventory.lithlu` from the repository root to see the generated Luau. The module exports a function named `total` that returns 44.

## Choose how a name can change

```lua
let limit: number = 64
let mut count = 0
count += 1

width, height := 1920, 1080
area := width * height
```

| Syntax | Meaning |
| --- | --- |
| `let x = value` | Bind once. Lithium checks reassignment like `const`. |
| `let mut x = value` | A mutable local, optionally annotated. |
| `x, y := pair()` | Create two mutable locals from a single call. |
| `if let x = value then` | Bind a non-nil value inside the branch. |

Short declarations always create fresh locals, even when a name already exists. Use `=` to update an existing variable. A fixed binding still allows changes to fields of its table. The original `local` and `const` forms remain available.

## Write a typed function

```lua
fn apply<T>(value: T, score: (T) -> number) -> number
    return score(value)
end

pub fn twice(n: number) -> number
    return apply(n, function(x) return x * 2 end)
end
```

A bare `fn` declares a local function. In an implementation block it declares a method. The arrow after the parameter list gives the return type. The arrow inside the parameter list belongs to the callback type. Keep the closing `end`.

Use `pub` for an exported function, constant, type, interface, trait or struct. Lithium builds the module return table. For asynchronous work, use `pub async fn load(id: number) -> Profile` with the same body rules as [async functions](/futures).

## Check a table with satisfies

```lua
interface Item { name: string, count: number, note: string? }
let oak = { name = "Oak", count = 4, price = 8 } satisfies Item
let cost = oak.price * oak.count
```

The binding keeps its inferred fields, including `price`. Lithium evaluates the initializer once and emits a scoped typed assignment for the Luau analyzer. Place `satisfies` at the end of an initializer. Use a named type such as `Item`, `Inventory.Item` or `Box<number>`.

Try changing `count = 4` to `count = false`. Lithium reports `Item.count: expected number, got boolean`. Removing `name` reports a missing field. The optional `note` can be omitted.

Lithium catches simple primitive literal mismatches and missing required fields on directly declared table shapes in extended syntax. Use a Luau type checker on the generated files for function bodies, generic constraints, imported types, nested shapes and inferred expressions. Plain Luau still passes through the compiler unchanged apart from its strict header.
