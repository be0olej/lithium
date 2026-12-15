mod bindings;
pub use constructs::after_generics;
mod constructs;
mod contracts;
mod expressions;
mod functions;
mod futures;
mod modules;
pub mod packages;
pub mod sourcemap;

/// Lexical tokens shared with the language server. String contents are opaque.
pub fn source_tokens(source: &str) -> Vec<(usize, &str)> {
    constructs::tokens(source)
}

/// Compile a single UTF-8 source file without executing it.
pub fn compile(input: &str) -> Result<String, String> {
    compile_with_packages(input, &packages::Roots::new())
}

/// Compile imports against the project's Roblox service and folder mappings.
pub fn compile_with_packages(input: &str, roots: &packages::Roots) -> Result<String, String> {
    let source = input.trim_start_matches('\u{feff}');
    let rewritten = constructs::constructors(source);
    let source = rewritten.as_ref();
    let compiler = mlua::Compiler::new();
    // Leave valid Luau alone, including contextual identifiers and type arrows.
    let code = if compiler.compile(source).is_ok() {
        source.to_owned()
    } else {
        let code = bindings::lower(source)?;
        let code = functions::lower(&code)?;
        let code = contracts::lower(&code)?;
        let code = constructs::lower(&code)?;
        let code = modules::with_packages(&code, roots)?;
        let code = expressions::lower(&code)?;
        let code = futures::lower(&code)?;
        compiler.compile(&code).map_err(|err| err.to_string())?;
        code
    };
    if code.starts_with("--!strict") {
        Ok(code)
    } else {
        Ok(format!("--!strict\n{code}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constructor_syntax() {
        let code = compile("local v = new Vector3(1,1,1)").unwrap();
        assert_eq!(code, "--!strict\nlocal v = Vector3.new(1,1,1)");
        let code = compile(
            r#"
struct Point { x: number }
local Types = { Point = Point }
local Box = {new = function(p) return p end}
const p = new Box(new Types.Point({x = 42}))
return p.x
"#,
        )
        .unwrap();
        assert_eq!(mlua::Lua::new().load(code).eval::<i32>().unwrap(), 42);
    }
    #[test]
    fn contextual_new() {
        let s = r#"--!strict
-- new Vector3()
local new = function(x) return x end
local t = { new = new }
local text = "new Box()"
local x = new
print(t.new(text))
return new(x)"#;
        assert_eq!(compile(s).unwrap(), s);
    }
    #[test]
    fn pending_future_resumes_both_waiters() {
        let code = compile(
            r#"
async function load(): number
    coroutine.yield()
    return 12
end
local pending = load()
local total = 0
async do
    local value = await pending
    total += value
end
async do
    local value = await pending
    total += value
end
assert(total == 0)
assert(coroutine.resume(worker))
assert(total == 24)
"#,
        )
        .unwrap();
        let lua = mlua::Lua::new();
        lua.load(
            r#"
task = {
    spawn = function(f)
        local t = coroutine.create(f)
        worker = worker or t
        assert(coroutine.resume(t))
    end,
    defer = function(t) assert(coroutine.resume(t)) end,
}
"#,
        )
        .exec()
        .unwrap();
        lua.load(code).exec().unwrap();
    }
    #[test]
    fn plain() {
        let s = "--!strict\ntype Callback = (number) -> string\nlocal const = '??'\nreturn const";
        assert_eq!(compile(s).unwrap(), s);
    }
    #[test]
    fn access() {
        let code = compile(
            r#"
local player = {Character = {Humanoid = {Health = false}}}
local workspace = nil
local hp = player?.Character?.Humanoid?.Health ?? 100
local spawn = workspace->Map->Spawns->Spawn1
local cache = {}
local key = "test"
local calls = 0
local function compute(k) calls += 1 return false end
cache[key] ??= compute(key)
cache[key] ??= compute(key)
local model = { PrimaryPart = 42 }
local root = model.PrimaryPart!
assert(root == 42 and calls == 1 and hp == false and spawn == nil)
"#,
        )
        .unwrap();
        mlua::Lua::new().load(code).exec().unwrap();
    }
    #[test]
    fn methods() {
        let code = compile(
            r#"
struct Point { x: number, y: number }
impl Point
 function sum(): number
  return self.x + self.y
 end
end
const p = Point.new({x = 1, y = 2})
if let n = p:sum() then
 assert(n == 3)
else
 error("missing")
end
"#,
        )
        .unwrap();
        mlua::Lua::new().load(code).exec().unwrap();
    }
    #[test]
    fn modules_and_tasks() {
        compile(
            r#"import { add, type Item } from "./inventory"
import * as React from "@packages/react"
export const MAX = 64
async function load(id: number): Profile
 local raw = store:GetAsync(`p/{id}`)
 return decode(raw)
end
async do
 local profile = await load(1)
 local safe = try await load(2)
end
"#,
        )
        .unwrap();
    }
}
