# Safe access and defaults

When a value might be missing, decide what should happen next. A health display can show a default number. A menu might need to wait for its buttons. A setup script might need to stop immediately if an essential part is missing.

| Goal | Write | What happens |
| --- | --- | --- |
| Read an optional field | `a?.b` | If `a` is nil, the result is nil. Otherwise read `a.b`. |
| Choose a default | `a ?? b` | Evaluate `b` only when `a` is nil. |
| Save a default | `a ??= b` | Assign `b` to `a` only when `a` is nil. |
| Look for a Roblox child now | `a->B` | If `a` exists, call `a:FindFirstChild("B")`. Otherwise return nil. |
| Wait for a Roblox child | `a=>B` | Call `a:WaitForChild("B")`. The parent must exist. |
| Require a value | `a!` | Raise an error if `a` is nil. Otherwise return it. |

## Read a value without changing it

Imagine a player profile whose settings are optional. If the player explicitly turned music off, the menu should respect that choice.

```lua
type Profile = { settings: { music: boolean? }? }

fn musicEnabled(profile: Profile?) -> boolean
    return profile?.settings?.music ?? true
end

print(musicEnabled(nil))                            -- true
print(musicEnabled({}))                             -- true
print(musicEnabled({ settings = { music = false } })) -- false
```

The first `?.` checks the profile. The second checks its settings. Use `?.` at **each step that might receive nil**. With `profile?.settings.music`, the final `.music` could still attempt to index nil.

The default applies only to nil. Luau's `false or true` gives `true`, while `false ?? true` gives `false`. The operator also preserves zero and empty strings. Reading a default leaves the profile unchanged.

## Compute and store a value once

Use `??=` when the next lookup should find the result. Here the second lookup skips the function call because the first one stored a string.

```lua
local cache: { [string]: string } = {}
fn label(key: string) -> string
    print("Computing", key)
    return string.upper(key)
end

local key = "forest"
cache[key] ??= label(key)
cache[key] ??= label(key)
print(cache[key]) -- FOREST
```

You should see `Computing forest` once. Lithium evaluates the table and key once per assignment. If the function returns nil, a later lookup can try again. Write `??=` as a statement on its own line. It works with a variable, field, or indexed entry.

## Find, wait for, or require a child

Use `->` for children that may be absent. A missing child makes the rest of an arrow chain return nil immediately. This Roblox example works even if the map has yet to load.

```lua
local spawnPart = workspace->Map->Spawns->Spawn1
print(spawnPart?.Name ?? "No spawn available")
```

On a Roblox instance, reading an unknown member can raise an error. The `?.` operator checks for a nil receiver only. Choose `->` when the **child itself** might be missing.

The arrow has a different meaning in a declaration. In `fn findSpawn() -> Instance?`, it introduces the return type. In `workspace->Map`, it looks up a child named `Map`.

Use `=>` when a child is expected to arrive later. In this example the parent already exists, and the script schedules the child for creation on the next scheduler cycle.

```lua
local menu = Instance.new("Folder")
task.defer(fn()
    local button = Instance.new("Folder")
    button.Name = "Play"
    button.Parent = menu
end)

local play = menu=>Play
print(play.Name) -- Play
menu:Destroy()
```

The anonymous `fn()` runs after the current task yields. The wait can last forever if the child never appears. Use `menu:WaitForChild("Play", 5)` directly when you need a timeout. Use the method form for dynamic names or names containing spaces, too.

If a missing value indicates a bug, use `!` to stop at the point where it is required.

```lua
fn requireRoot(model: Model) -> BasePart
    return model.PrimaryPart!
end
```

A model with no primary part raises `model.PrimaryPart is nil`. A boolean value of `false` passes the same nil check.

## Combine operators

Arithmetic and comparisons bind more tightly than `??`. Logical `and` and `or` bind less tightly. Add parentheses when the default must be chosen before a calculation.

```lua
fn total(score: number?, bonus: number) -> number
    return (score ?? 0) + bonus
end
print(total(nil, 5)) -- 5
```

Without the parentheses, `score ?? 0 + bonus` adds the bonus only when the score is nil. Parenthesize complex conditional expressions and type casts as well. Compute extended expressions in a local before using them inside an interpolated string. If a fallback needs varargs, capture them in a local first.
