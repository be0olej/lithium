# Structs, contracts and conditional bindings

Suppose you want a counter that starts at zero. It needs somewhere to store its count, a way to increment it, and a way for other code to read the count. You can choose each part independently.

| What you need | What to write | What Luau gets |
| --- | --- | --- |
| Create counters with shared methods | `struct Counter` | A type, a method table and a constructor |
| Define how a counter behaves | `impl Counter` | Functions on the method table |
| Accept any table with a count | `interface Counted` | A table type |
| Describe an operation and check an implementation | `trait Incrementable` and `impl Incrementable for Counter` | A table type, methods and a type check |
| Add a method to an existing method table | `extension Counter` | Another function on that table |
| Use a lookup result only when present | `if let` | A local variable and a nil check |

Each example stands alone. Copy one block at a time into a Lithium file. The comments show what to expect when you run the generated Luau.

## Build a value

A **struct** describes the data shared by a kind of value and provides a constructor to make instances. An **instance** is one particular value, such as the counter for a single player.

A **field** is a named piece of data. This struct has one field called `count`. Its type is `number`. Create two instances by passing two different tables to the constructor.

```lua
struct Counter { count: number }

local first = new Counter({ count = 0 })
local second = Counter.new({ count = 10 })

first.count += 1
print(first.count, second.count) -- 1  10
```

Inside the declaration, `count: number` describes the field. Inside the constructor call, `count = 0` supplies its starting value. The declaration supplies no default. Pass one table with all the required fields.

### Constructor shorthand

`new Counter({ count = 0 })` becomes `Counter.new({ count = 0 })`. Keep `new` and the target on the same line. A dotted target works too. For example, `new Inventory.Item("wood")` calls `Inventory.Item.new("wood")`. The target decides which arguments to accept.

A Lithium struct constructor attaches a **metatable** to the supplied table. A metatable tells Luau how to handle operations such as looking up a missing field. The constructor returns the same table it received. If you keep a reference to the original, changes are visible through both names.

```lua
struct Counter { count: number }

local fields = { count = 3 }
local counter = new Counter(fields)
counter.count += 2

print(fields.count) -- 5
print(counter == fields) -- true
```

## Define methods with impl

A **method** is a function that operates on a particular value. Put the implementation header on its own line. Give each method a bare name and close both the method and the implementation with `end`.

```lua
struct Counter { count: number }

impl Counter
    fn add(amount: number) -> number
        self.count += amount
        return self.count
    end
end

local clicks = new Counter({ count = 0 })
print(clicks:add(3)) -- 3
print(Counter.add(clicks, 2)) -- 5
```

The colon in `clicks:add(3)` passes `clicks` as the first argument. Inside the method, that argument is called **self**. Lithium adds it for you. The second call above passes it explicitly. Writing `clicks.add(3)` would pass the number as the receiver.

### What the generated Luau does

The Luau output below uses the native Luau keyword for declaring functions.

```lua
--!strict
local Counter = {}
Counter.__index = Counter

type Counter = typeof(setmetatable({} :: { count: number }, Counter))

function Counter.new(fields: { count: number }): Counter
    return setmetatable(fields, Counter)
end

function Counter.add(self: Counter, amount: number): number
    self.count += amount
    return self.count
end

local clicks = Counter.new({ count = 0 })
print(clicks:add(3)) -- 3
print(Counter.add(clicks, 2)) -- 5
```

The name `Counter` has two jobs. In `self: Counter`, it names the instance type. In `Counter.add`, it names the table holding the functions. When Luau looks for `add` on `clicks`, the field is absent, so `__index` directs the lookup to `Counter`. Each instance stores its own count and shares the same function.

## Describe a contract

A **contract** describes what a caller can rely on. Lithium uses Luau's structural typing. That means a value can satisfy a contract simply by having the required fields with compatible types.

### Accept matching data with an interface

A function that only reads a count can work with a plain table or a struct instance.

```lua
interface Counted { count: number }
struct Counter { count: number }

fn report(item: Counted)
    print(item.count)
end

local snapshot = { count = 7 } satisfies Counted
report(snapshot) -- 7
report(new Counter({ count = 12 })) -- 12
```

Lithium emits `type Counted = { count: number }`. The interface exists only in type annotations. It has no constructor. The `satisfies` clause asks for a check at the declaration while keeping the inferred type of `snapshot`.

### Check an implementation with a trait

Use a trait when you want an explicit place to check that a particular implementation provides an operation.

```lua
struct Counter { count: number }
trait Incrementable { add: (Counter, number) -> number }

impl Incrementable for Counter
    fn add(amount: number) -> number
        self.count += amount
        return self.count
    end
end

local visits = new Counter({ count = 9 })
print(visits:add(1)) -- 10
```

Read the signature from left to right. The first parameter is the receiver, the second is the amount, and the arrow points to the result type. The receiver is explicit in the trait and implicit in the method definition.

Both `trait` and `interface` produce Luau table types. The extra check comes from `impl Incrementable for Counter`. After defining the methods, Lithium emits a private function that accepts a `Counter` and returns it as an `Incrementable`. A Luau type checker can flag a missing method or an incompatible signature there. Nothing calls that function at runtime.

Lithium catches some simple literal mismatches during compilation. Run a Luau type checker on the generated files for full signature checking. Values from external sources still need runtime validation.

## Extend a method table

Use `impl` for the main methods and `extension` to group additional methods separately. Both write to the same table. Even instances created before the extension can see a new method once its definition has run.

```lua
struct Counter { count: number }
local visits = new Counter({ count = 9 })

extension Counter
    fn reset()
        self.count = 0
    end
end

visits:reset()
print(visits.count) -- 0
```

Choose a target with a writable method table and a type of the same name. Defining a method twice replaces the earlier function. An extension cannot add methods to a Roblox engine class such as `Part`.

## Reuse types with generics

A **type parameter** stands for a type you choose later. In `Box<T>`, the letter `T` connects the type of the stored value to the type returned by `unbox`.

```lua
interface Readable<T> { value: T }
struct Box<T> { value: T }

fn unbox<T>(item: Readable<T>) -> T
    return item.value
end

local score: Box<number> = new Box({ value = 42 })
local title: Box<string> = new Box({ value = "Level 1" })
print(unbox(score) + 1) -- 43
print(unbox(title)) -- Level 1
```

Use angle brackets in type annotations. At runtime both values use the same `Box.new` constructor. The generated constructor is generic, so Luau can infer the type argument from the fields.

A method can also introduce its own type parameters. Here `T` is the input type and `U` is the result of calling the supplied function.

```lua
struct Mapper {}

impl Mapper
    fn apply<T, U>(
        value: T,
        transform: (T) -> U
    ) -> U
        return transform(value)
    end
end

local mapper = new Mapper({})
local result = mapper:apply(21, fn(n: number) -> string
    return tostring(n * 2)
end)
print(result) -- 42
```

Use plain type parameters for structs. Implementation and extension headers currently take simple names. For operations on `Box<T>`, use a generic function like `unbox` above instead of writing `impl Box<T>`.

To share these declarations across modules, `pub struct` publishes both the constructor table and the type. `pub interface` and `pub trait` publish types only. The equivalent `export` spelling also works.

## Bind a non-nil value

A lookup can return `nil` when a key is missing. Use `if let` to evaluate the lookup once and give the result a name inside the successful branch.

```lua
struct Counter { count: number }

local counters: { [string]: Counter } = {
    visits = new Counter({ count = 5 }),
}

fn show(key: string)
    if let counter = counters[key] then
        print(counter.count)
    else
        print("Unknown counter")
    end
end

show("visits") -- 5
show("downloads") -- Unknown counter
```

Lithium stores the result in a temporary variable, tests it with `~= nil`, then creates the local `counter` inside the branch. That name goes out of scope at `else` or `end`.

The distinction matters for Boolean settings. An explicit `false` is a saved preference.

```lua
local flags: { [string]: boolean } = { sound = false }
if let enabled = flags["sound"] then
    print(enabled) -- false
else
    print("No preference")
end
```

Use one binding name per condition. For an inline function or an `if` expression, assign the result to a local before testing it. To try another binding when the first lookup fails, put a second `if let` inside the `else` branch.
