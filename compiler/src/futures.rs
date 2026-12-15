use super::constructs::tokens;

// Completion and subscription run without yielding. Multiple waiters may read
// the same settled future, including futures resolved synchronously by spawn.
const RUNTIME: &str = r#"type Future<T> = {
    done: boolean,
    success: boolean,
    value: T?,
    failure: any,
    waiters: {thread},
}
local function __pbSpawn<T>(work: () -> T): Future<T>
    local future: Future<T> = {done = false, success = false, value = nil, failure = nil, waiters = {}}
    task.spawn(function()
        local ok, result = pcall(work)
        if ok then
            future.value = result
        else
            future.failure = result
        end
        future.success = ok
        future.done = true
        for _, waiting in ipairs(future.waiters) do
            task.defer(waiting)
        end
        table.clear(future.waiters)
    end)
    return future
end
local function __pbTry<T>(future: Future<T>): (T?, any)
    if not future.done then
        table.insert(future.waiters, coroutine.running())
        coroutine.yield()
    end
    return future.value, future.failure
end
local function __pbAwait<T>(future: Future<T>): T
    local value, failure = __pbTry(future)
    if not future.success then error(failure, 2) end
    return value :: T
end
"#;

enum Block {
    Ordinary,
    Async,
    Spawn,
}

fn name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

fn balanced(ts: &[(usize, &str)], start: usize) -> Result<usize, String> {
    let mut depth = 0;
    for (i, (_, t)) in ts.iter().enumerate().skip(start) {
        match *t {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => {}
        }
    }
    Err("unclosed async parameter list or await operand".into())
}

pub fn lower(source: &str) -> Result<String, String> {
    if !source.contains("async") && !source.contains("await") {
        return Ok(source.into());
    }
    let ts = tokens(source);
    let word = |i: usize| ts.get(i).map_or("", |t| t.1);
    let start = |i: usize| ts.get(i).map_or(source.len(), |t| t.0);
    let end = |i: usize| start(i) + word(i).len();
    let mut prefix = "__pb".to_owned();
    while source.contains(&prefix) {
        prefix.push('_');
    }
    let mut blocks = Vec::new();
    let mut edits = Vec::<(usize, usize, String)>::new();
    let mut runtime = false;
    let mut i = 0;
    while i < ts.len() {
        let prev = word(i.wrapping_sub(1));
        let next = word(i + 1);
        match word(i) {
            "async" if next == "function" && !matches!(prev, "." | ":") => {
                let anonymous = matches!(word(i + 2), "(" | "<");
                if !anonymous && !name(word(i + 2)) {
                    return Err("expected a name or parameter list after async fn".into());
                }
                let mut j = i + 2 + usize::from(!anonymous);
                while matches!(word(j), "." | ":") && name(word(j + 1)) {
                    j += 2;
                }
                let qualified = j > i + 3;
                j = crate::constructs::after_generics(&ts, j)?;
                if word(j) != "(" {
                    return Err("expected async function parameter list".into());
                }
                let close = balanced(&ts, j)?;
                if source[start(j)..end(close)].contains("...") {
                    return Err("async functions require named parameters".into());
                }
                let local = if anonymous || prev == "local" || qualified {
                    ""
                } else {
                    "local "
                };
                edits.push((start(i), start(i + 1), local.into()));
                edits.push((
                    end(close),
                    end(close),
                    format!("\n    return {prefix}Spawn(function()"),
                ));
                blocks.push(Block::Async);
                runtime = true;
                i = close + 1;
                continue;
            }
            "async" if next == "do" && !matches!(prev, "." | ":" | "while" | "in" | "=") => {
                edits.push((start(i), end(i + 1), "task.spawn(function()".into()));
                blocks.push(Block::Spawn);
                i += 2;
                continue;
            }
            "await"
                if !matches!(prev, "." | ":" | "function")
                    && (name(next) || next == "(")
                    && !matches!(
                        next,
                        "end" | "then" | "else" | "do" | "or" | "and" | "until" | "in"
                    ) =>
            {
                let fallible = prev == "try";
                let helper = if fallible { "Try" } else { "Await" };
                let mut j = if next == "(" {
                    balanced(&ts, i + 1)?
                } else {
                    i + 1
                };
                loop {
                    match word(j + 1) {
                        "." | ":" if name(word(j + 2)) => j += 2,
                        "(" | "[" if !source[end(j)..start(j + 1)].contains('\n') => {
                            j = balanced(&ts, j + 1)?
                        }
                        _ => break,
                    }
                }
                edits.push((
                    start(if fallible { i - 1 } else { i }),
                    end(i),
                    format!("{prefix}{helper}("),
                ));
                edits.push((end(j), end(j), ")".into()));
                runtime = true;
            }
            "function" | "do" if !blocks.is_empty() => blocks.push(Block::Ordinary),
            "if" if !blocks.is_empty()
                && !matches!(
                    prev,
                    "=" | "return"
                        | "("
                        | "["
                        | "{"
                        | ","
                        | "and"
                        | "or"
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "not"
                ) =>
            {
                blocks.push(Block::Ordinary)
            }
            "end" => match blocks.pop() {
                Some(Block::Async) => edits.push((start(i), end(i), "end)\nend".into())),
                Some(Block::Spawn) => edits.push((start(i), end(i), "end)".into())),
                _ => {}
            },
            _ => {}
        }
        i += 1;
    }
    if !blocks.is_empty() {
        return Err("missing end in async function or async do".into());
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    if runtime {
        let offset = start(0);
        out.push_str(&source[..offset]);
        cursor = offset;
        out.push_str(&RUNTIME.replace("__pb", &prefix));
    }
    edits.sort_by_key(|e| e.0);
    for (a, b, replacement) in edits {
        if a < cursor {
            return Err("overlapping async expressions".into());
        }
        out.push_str(&source[cursor..a]);
        out.push_str(&replacement);
        cursor = b;
    }
    out.push_str(&source[cursor..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_and_failure() {
        let code = lower(
            r#"
async function read(flag: boolean): boolean
    if flag then error("failed") end
    return false
end
local future = read(false)
assert(await future == false)
assert(await future == false)
local value, failure = try await read(true)
assert(value == nil and string.find(failure, "failed"))
"#,
        )
        .unwrap();
        let lua = mlua::Lua::new();
        lua.load("task = {spawn = function(f) f() end}")
            .exec()
            .unwrap();
        lua.load(code).exec().unwrap();
    }
    #[test]
    fn sample() {
        let s=lower("--!strict\nlocal async function load(id: number): Profile\nif id > 0 then return decode(id) end\nerror('bad id')\nend\nasync do\nlocal value = await load(1)\nlocal safe = try await load(2)\nend").unwrap();
        assert!(s.starts_with("--!strict\ntype Future"));
        assert!(
            s.contains("local function load(id: number)\n    return __pbSpawn(function(): Profile")
        );
        assert!(s.contains("__pbAwait( load(1))"));
        assert!(s.contains("__pbTry( load(2))"));
        assert!(s.ends_with("end)"));
    }
    #[test]
    fn nested() {
        let s = lower("async function f() return await g(await h()) end").unwrap();
        assert!(s.contains("return __pbAwait( g(__pbAwait( h()))) end)"));
        assert!(lower("async do print(1)").is_err());
    }
    #[test]
    fn ignores_strings() {
        let s = "-- await load(1)\nprint('async function hello()')\napi:await()";
        assert_eq!(lower(s).unwrap(), s);
    }
}
