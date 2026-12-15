# Structs, contracts and conditional bindings

## Constructor shorthand

Write `new` followed by the constructor name and parentheses on the same line.

```lua
local position = new Vector3(1, 1, 1)
local origin = new CFrame(position)
local item = new Inventory.Item("wood")
```

Lithium emits ordinary calls to the target’s `.new` function.

```lua
local position = Vector3.new(1, 1, 1)
local origin = CFrame.new(position)
local item = Inventory.Item.new("wood")
```

Arguments pass through unchanged. Existing `.new(...)` calls still work. For a Lithium struct, pass the field table as a single argument.

## Build a value

A struct defines a Luau type and a table with a `new` constructor. Pass a table containing the required fields. The constructor sets its metatable in place, so existing references see the same object.

```lua
struct Point { x: number, y: number }

impl Point
    function move(dx: number, dy: number)
        self.x += dx
        self.y += dy
    end
end

local p = new Point({ x = 3, y = 4 })
p:move(2, 1)
print(p.x, p.y) -- 5  5
```

Declare methods with a bare name inside an `impl` block. Lithium inserts a typed `self` parameter. Use a colon to call the method. Put the implementation header on its own line and define methods before calling them.

## Describe a contract

Use an interface to describe a table shape. Any matching table can be passed to a function expecting the interface.

```lua
interface Named { name: string }

local function greet(person: Named)
    print("Hello", person.name)
end

greet({ name = "Kit" })
```

A trait also describes a shape. With `impl Trait for Struct`, Lithium emits a type check in the generated Luau. Run a Luau type checker on the output to catch missing or incompatible members. The first parameter of a method in a trait is the receiver.

```lua
trait Measurable { length: (Point) -> number }

impl Measurable for Point
    function length(): number
        return math.sqrt(self.x ^ 2 + self.y ^ 2)
    end
end

print(p:length())
```

Use `export struct` to publish both constructor and type. Use `export interface` or `export trait` to publish a type only. Ordinary Luau `type` aliases work too.

## Extend a method table

An extension adds methods to an existing writable table using the same convention as `impl Point`. All instances sharing that method table see the change. Use a target with both a value and a type of the same name. This cannot patch Roblox engine classes.

```lua
extension Point
    function reset()
        self.x = 0
        self.y = 0
    end
end

p:reset()
```

## Bind a non-nil value

`if let` evaluates the expression once. The binding is visible only in the successful branch. A result of `false` still enters that branch.

```lua
local flags: { [string]: boolean } = { sound = false }
if let enabled = flags["sound"] then
    print(enabled) -- false
else
    print("No preference")
end
```

Use a single name and a simple expression. Assign inline functions or conditional expressions to a local before testing them. For another conditional binding in the fallback branch, nest a second `if let` inside `else`.
