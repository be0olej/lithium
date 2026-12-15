# One stack of wood

Imagine an inventory with a stack of 62 pieces of wood. Picking up two more should fill the stack. We want to change the count and then ask whether the stack is full.

Those two operations need different information. **Adding** belongs to a stack that can change. **Checking fullness** only needs a number called `count`. This distinction is a reason to use a struct and an interface together.

## Read the whole example

Save this as `src/stack.lithlu`. Run `lithium compile src/stack.lithlu` to inspect the result. When loaded as a module, the example returns `true`.

```lua
interface Counted { count: number }
struct Stack { name: string, count: number }

impl Stack
    fn add(amount: number)
        self.count += amount
    end
end

fn isFull(item: Counted) -> boolean
    return item.count >= 64
end

let wood = new Stack({ name = "Wood", count = 62 })
wood:add(2)
return isFull(wood)
```

## Follow the value

1. **Describe what the reader needs.** An interface is a type describing the fields a value must provide. `Counted` says a caller must supply a numeric `count`. The function `isFull` can read that field without knowing the item's name.
2. **Create a value.** A struct defines a type and a constructor. A constructor is a function that prepares an instance. Here `new Stack(...)` passes a table to `Stack.new`. The returned table is the instance called `wood`.
3. **Give it behavior.** An `impl` block groups functions that act on instances. Such a function is a **method**. Inside `add`, the name `self` refers to the particular stack receiving the call.
4. **Call the method.** The colon in `wood:add(2)` supplies `wood` as the first argument. Within the method, `self.count` changes from 62 to 64. The binding `wood` still refers to the same table.
5. **Read the result.** `isFull(wood)` evaluates `64 >= 64`, which is true. The function never uses `name` or `add`.

Try replacing the final line with `return isFull({ count = 63 })`. The result is false. The plain table fits the interface because it has the required field. It has no `add` method, so calling `:add(2)` on it would fail.

## Inspect the generated Luau

Here is the compiler output with whitespace adjusted. Look for the difference between the two lines that start with `type` and the lines that create tables and functions.

```lua
--!strict
type Counted = { count: number }
local Stack = {}
Stack.__index = Stack
type Stack = typeof(setmetatable({} :: { name: string, count: number }, Stack))
function Stack.new(fields: { name: string, count: number }): Stack
    return setmetatable(fields, Stack)
end

function Stack.add(self: Stack, amount: number)
    self.count += amount
end

local function isFull(item: Counted): boolean
    return item.count >= 64
end

local wood = Stack.new({ name = "Wood", count = 62 })
wood:add(2)
return isFull(wood)
```

**Why are there two things named Stack?** In `type Stack`, the name describes an instance to the type checker. In `Stack.new`, it refers to the actual table holding shared functions. Luau keeps type names and value names separate.

**How does wood find add?** A metatable is a table that controls certain operations on another table. The constructor attaches `Stack` as the metatable of the supplied fields. When Luau looks for a missing key such as `add`, the `__index` setting sends that lookup to `Stack`. Two stacks therefore share the same method while keeping their own counts.

**Where did Counted go?** Its type declaration remains in the source for a Luau analyzer. It creates no runtime table and performs no runtime validation. You can pass an ordinary table to `isFull` without constructing a `Counted`.

## When to add another concept

| If you need… | Use |
| --- | --- |
| A one-off record with a count | A plain table |
| A function that accepts several kinds of records | An interface such as `Counted` |
| A consistent way to construct records with methods | A struct and an `impl` |
| A named set of methods that an implementation should provide | A trait and `impl TraitName for Stack` |
| More methods on an existing writable method table | An `extension` |

Continue with [structs, interfaces and traits](/constructs) to see the last two cases. The [compiler's declaration pass](https://github.com/be0olej/lithium/blob/main/compiler/src/constructs.rs) contains the rules that produced this example.
