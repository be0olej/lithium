# Safe access

```lua
local hp = player?.Character?.Humanoid?.Health ?? 100
local spawn = workspace->Map->Spawns->Spawn1
local gui = player.PlayerGui=>Hud=>Health
cache[key] ??= compute(key)
local root = model.PrimaryPart!
```

| Form | Meaning |
| --- | --- |
| `a?.b` | Return nil when a is nil. Otherwise read b. |
| `a->b` | Return nil when a is nil. Otherwise call FindFirstChild("b"). |
| `a=>b` | Call WaitForChild("b"). The receiver must exist. This can yield indefinitely. |
| `a ?? b` | Evaluate b only if a is nil. Preserve false and zero. |
| `a ??= b` | Assign b only if the destination holds nil. |
| `a!` | Raise an error when a is nil. |

A nil guard cannot catch errors thrown by a property getter. Use child lookup for Roblox children that might be missing.

Keep conditional assignment on its own line. Parenthesize mixed logical and coalescing expressions. Move extended expressions out of interpolated strings and capture varargs in a local before using them in a fallback.
