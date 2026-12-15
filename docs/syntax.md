# Bindings, functions and type checks

Imagine a shop selling four pieces of oak for eight coins each. The price stays fixed while the number of pieces in the basket changes. That difference guides which kind of variable to use.

## Choose a binding

A **binding** gives a value a name. Start with `let` for a name you intend to assign once. Add `mut` when the code needs to assign a different value later.

```lua
let price: number = 8
let mut count = 0
count += 4
let cost = price * count
print(cost) -- 32
```

Read `let price: number = 8` as “give the number 8 the name price.” The annotation after `:` states the expected type. With `let cost = price * count`, the Luau analyzer can infer a type from the expression instead.

| Write | When to use it |
| --- | --- |
| `let price = 8` | The binding stays fixed. `const price = 8` has the same reassignment check. |
| `let mut count = 0` | Later code updates the binding. Luau's `local count = 0` also works. |
| `count := 0` | Declare a fresh mutable local with a short name. |
| `count = 4` | Assign to an existing variable. |

### What stays fixed?

A table has its own contents. Fixing the name that refers to it still allows changes to those contents.

```lua
let basket = { count = 1 }
basket.count += 3
print(basket.count) -- 4
```

Replacing the whole table would change the binding. Lithium rejects this example.

```text
let basket = { count = 1 }
basket = { count = 4 }
```

### Declare several names together

Use `:=` to capture multiple results from a single call. Each name becomes a new local, even if the same name exists in an outer scope.

```lua
fn dimensions() -> (number, number)
    return 4, 8
end

width, height := dimensions()
do
    width := 2
    print(width * height) -- 16
end
print(width * height) -- 32
```

The inner `width` hides the outer one until `end`. To change the outer variable instead, use `width = 2` in the block.

## Describe the values a function accepts

A **type alias** names a type you want to reuse. Here, `Item` describes a table. The `?` in `string?` means the value may be a string or `nil`, so callers can omit the note.

```lua
type Item = { name: string, count: number, note: string? }

fn subtotal(item: Item, price: number) -> number
    return item.count * price
end

let oak: Item = { name = "Oak", count = 4 }
print(subtotal(oak, 8)) -- 32
```

A standalone `fn` declares a local function. Its parameters appear inside parentheses, and the type after `->` describes the result. The body ends with `end`, just like a Luau function. Use [`pub fn`](/modules) to share a function with another file. Inside an [implementation block](/constructs), `fn` defines a method.

## Write callbacks and methods with fn

An **anonymous function** is a function written where a value is expected. Use one for a short operation that belongs to a single call. This example sorts prices from lowest to highest. The callback returns true when the left value should come first.

```lua
let prices = { 8, 2, 5 }
table.sort(prices, fn(left: number, right: number) -> boolean
    return left < right
end)
print(prices[1]) -- 2
```

You can also attach functions to an ordinary table. Use a dot when all arguments are explicit. Use a colon when the method needs the receiving table as `self`.

```lua
let cart = { count = 1 }

fn cart.double(n: number) -> number
    return n * 2
end

fn cart:add(n: number)
    self.count += n
end

cart:add(cart.double(3))
print(cart.count) -- 7
```

To publish this table, declare it with `pub const cart` and keep the method definitions as shown. Existing Luau declarations using `function` remain valid. Prefer `fn` for new Lithium declarations, and avoid naming a variable `fn` in files with anonymous callbacks.

## Keep extra fields with satisfies

Use an annotation like `let oak: Item` when the rest of your code should use the declared shape. Use `satisfies` when you also need fields specific to this value.

```lua
interface Item { name: string, count: number, note: string? }

let oak = {
    name = "Oak",
    count = 4,
    price = 8,
} satisfies Item

print(oak.price * oak.count) -- 32
```

The interface describes the fields every item needs. Oak also has a price. Lithium evaluates the initializer once, keeps the inferred type of `oak`, then emits a temporary typed assignment for the Luau analyzer. This lets the analyzer check compatibility while keeping `oak.price` available.

Put `satisfies` at the end of the initializer, on the same line as its closing brace. Use a named target such as `Item`, `Inventory.Item` or `Box<number>`. Give an inline table type a name first.

## Reuse a function across types

A **generic** type parameter stands for a type chosen at each use. In `Box<T>`, the caller can choose what goes inside the box. In `unbox<T>`, the same `T` connects the input field to the return type.

```lua
type Box<T> = { value: T }

fn unbox<T>(box: Box<T>) -> T
    return box.value
end

let quantity: Box<number> = { value = 4 }
let label: Box<string> = { value = "Oak" }
print(unbox(quantity) * 8) -- 32
print(unbox(label)) -- Oak
```

A function can also take another function as an argument. This argument is called a **callback**.

```lua
fn apply<T>(value: T, score: (T) -> number) -> number
    return score(value)
end

fn double(n: number) -> number
    return n * 2
end

print(apply(16, double)) -- 32
```

The first arrow in `apply` belongs to `score`. It says the callback accepts a value of type `T` and returns a number. The last arrow says `apply` itself returns a number. The [inventory example](https://github.com/be0olej/lithium/blob/main/examples/inventory.lithlu) uses this pattern to total two kinds of wood.

## Know which checks run

Run `lithium check src/shop.lithlu` to check a saved file. Use `lithium compile src/shop.lithlu` to see the generated Luau.

- **Lithium** checks generated Luau syntax. When translating Lithium extensions, it also checks direct reassignment of fixed names, simple primitive literal mismatches and missing required fields in straightforward table literals declared against earlier local shapes. Complex shadowing and computed keys can evade these checks.
- **A Luau type analyzer** reads the generated `--!strict` code. Use it to check function calls, return types, generic arguments, imported types, nested tables and inferred expressions. Code that already parses as ordinary Luau generally skips Lithium's extra checks.
- **Your program** must validate data from outside the program before relying on it. Type annotations and `satisfies` do not inspect incoming data at runtime.

For example, this file fails a Lithium check with `Item.count: expected number, got boolean`. Replace `false` with a number to fix it.

```text
interface Item { name: string, count: number }
let oak = { name = "Oak", count = false } satisfies Item
```

Next, [share a type and a function between files](/modules), or see [conditional bindings](/constructs) for working with optional values.
