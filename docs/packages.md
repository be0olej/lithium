# Use Luau packages

A **package** is a library distributed for other projects to use. A **package manager** downloads it and its dependencies. Lithium's job is to translate imports into the `require` calls that load those libraries in your project.

There are two common layouts. Keep your own Luau modules inside the source tree. Keep a package manager's installation outside the source tree so its wrapper files, dependencies and folder layout stay together.

## Mix Lithium and Luau in one project

Suppose an existing library lives at `src/MathTools.luau`. Its module returns a table containing a function called `double`. Keep the library as it is. Create `src/example.lithlu` beside it.

```lua
import MathTools from "./MathTools"

let answer = MathTools.double(21)
print(answer) -- 42
```

Run `lithium build`. The output contains `out/example.luau` and a byte-for-byte copy of `out/MathTools.luau`. Lithium checks the Luau file's syntax without rewriting its directives or declarations. Both original files appear in the sourcemap. Avoid putting `MathTools.lithlu` beside `MathTools.luau` because they would create the same output.

The example assumes a host that resolves relative strings. In a Roblox hierarchy where the library is a sibling ModuleScript, you can also write `let MathTools = require(script.Parent.MathTools)`.

## Import from Wally

Use [Wally](https://github.com/UpliftGames/wally) to install dependencies with `wally install`. Suppose your dependency alias is `React` and the installed `Packages` folder appears under `ReplicatedStorage` in your game. Keep the entire installation together, including any internal dependency directories.

```lua
import React from "@wally/React"
let element = React.createElement("Frame", {})
```

The first line binds the **entire return value** of the module to `React`. It works even when a module returns a single callable value. Use a named import when the module returns a table and you want a specific field.

```lua
import { createElement as make } from "@wally/React"
let element = make("Frame", {})
```

For the whole-module import, the generated Luau loads the package with `require(game:GetService("ReplicatedStorage")["Packages"]["React"])`. Use the exact capitalization of the installed module. The path uses your local dependency alias, so it needs no registry scope or version.

## Use pesde or another manager

A [pesde Roblox project](https://docs.pesde.dev/guides/roblox/) can use the same pattern. For example, if the installed module is called `UI` and your Roblox tree matches the default below, write `import UI from "@pesde/UI"`.

These are Lithium's default mappings. The folder on disk helps the editor find definitions. The mount tells generated code where to find the module in Roblox.

| Import prefix | Project folder | Roblox mount |
| --- | --- | --- |
| `@wally/` | `Packages` | `ReplicatedStorage.Packages` |
| `@wally-server/` | `ServerPackages` | `ServerScriptService.ServerPackages` |
| `@pesde/` | `roblox_packages` | `ReplicatedStorage.roblox_packages` |
| `@pesde-server/` | `roblox_server_packages` | `ServerScriptService.roblox_server_packages` |

Use server mounts from server scripts. Lithium does not install or sync packages. Your sync tool or Studio setup must expose the folder at the chosen mount before the code runs.

### Configure a custom folder

For another manager or a different Roblox hierarchy, append this section to [lithium.toml](/project). Each key defines an alias without the leading `@`. Use a dot between the service and each child in `mount`.

```toml
[packages]
vendor = { path = "deps", mount = "ReplicatedStorage.Libraries" }
pesde = { path = "roblox_packages", mount = "ReplicatedStorage.Shared.Packages" }
```

```lua
import Tool from "@vendor/Tool"
import UI from "@pesde/UI"
```

F12 on `Tool` looks for a module in `deps`. At runtime the generated code loads the child named `Tool` under `ReplicatedStorage.Libraries`. Use a slash for nested imports such as `@vendor/Math/Vector`. Components may contain ASCII letters, digits, underscores, hyphens and spaces.

If you only need to change the runtime mount, a string such as `wally = "ReplicatedStorage.Shared.Packages"` keeps the built-in editor folder. Unconfigured aliases pass through as strings for hosts with their own resolution rules.

## Troubleshoot imports

- **Build succeeds, but the module fails to load.** Check the generated `require`, the mounted folder in Roblox, and the exact module name. Compilation does not load dependencies.
- **F12 opens a small wrapper.** Some packages expose a file that forwards another module's result. Lithium follows direct declarations and opens the wrapper when it cannot infer exports. It never executes the package for completion.
- **A package's types are missing.** The module must expose the types to your Luau analyzer. A runtime wrapper may hide them. An import cannot reconstruct missing type information.
- **The library targets a different runtime.** Lithium can load compatible Luau modules. A library that depends on APIs unavailable in the target host needs a separate adaptation.

See the [import pass](https://github.com/be0olej/lithium/blob/main/compiler/src/modules.rs) and [package mapping code](https://github.com/be0olej/lithium/blob/main/compiler/src/packages.rs) for the exact translation rules.
