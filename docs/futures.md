# Async functions and futures

A **future** represents the outcome of one operation. You can start a request, do other work, and collect the result later. This is useful when an operation spends time waiting, for example while loading player data.

The examples use Roblox's task scheduler. Compile each example separately and run the generated Luau in a Roblox script. Lithium includes the future helpers in the generated file.

## Start work and read the result

```lua
async fn loadName(id: number) -> string
    task.wait(0.1)
    return `Player {id}`
end

async do
    local pending = loadName(7)
    print("Loading...")
    local name = await pending
    print(name)
end
```

The script prints `Loading...` and then `Player 7`. Here's what happens in order.

1. `async do` starts a separate task. The surrounding script can continue when the task yields.
2. Calling `loadName(7)` starts the function immediately. It reaches `task.wait`, so the caller gets a pending future.
3. The caller prints the loading message. At `await pending`, it pauses until the future finishes.
4. The function returns a string. The caller resumes and prints it.

The annotation `-> string` describes the **eventual result**. The call returns a `Future<string>`, and `await` retrieves the string. If a future is already complete, reading it requires no wait.

## Store an async callback

An anonymous `async fn` lets you store an operation in a variable or pass it to another function. Creating the callback does not start any work. Calling it creates a fresh future each time.

```lua
local greet = async fn(name: string) -> string
    task.wait()
    return `Hello, {name}`
end

async do
    print(await greet("Sam")) -- Hello, Sam
end
```

Use `async do` for a task you want to start once. Use an async callback when another part of your program should decide when to start it.

## Start independent requests together

Start both calls before awaiting either result. That lets their waits overlap.

```lua
async fn loadScore(id: number) -> number
    task.wait(0.1)
    print("Loaded", id)
    return id * 10
end

async do
    local first = loadScore(1)
    local second = loadScore(2)
    local a = await first
    local b = await second
    print(a + b)       -- 30
    print(await first) -- 10
end
```

There are two calls to `loadScore`. Awaiting `first` again reads its stored result. Multiple tasks can share the same future. If the second request needs the first result as input, await the first one before starting the second.

Roblox schedules this work cooperatively. A long calculation that never yields can still delay the caller. Adding `async` alone does not make CPU-heavy work run in parallel.

## Handle a failed request

Use `await` when an error should stop the current operation. Use `try await` when you can recover, for example by showing a placeholder.

```lua
async fn loadProfile(id: number) -> string
    if id < 1 then
        error("Expected a positive ID")
    end
    return `Profile {id}`
end

async do
    local profile, failure = try await loadProfile(-1)
    if failure ~= nil then
        warn(failure)
        print("Guest")
    else
        print(profile)
    end
end
```

This prints a warning containing `Expected a positive ID` and then prints `Guest`. Change `-1` to `1` to see the success path.

| Expression | Success | Failure |
| --- | --- | --- |
| `await pending` | Returns the value | Raises the stored error |
| `try await pending` | Returns `value, nil` | Returns `nil, failure` |

Capture both results when you need to know what went wrong. With one variable, Luau discards the second result. Check the error explicitly because `false` can be a successful value. Use a non-nil error message so failure is distinguishable from a successful nil result.

## Practical limits

- Use `async do` for work whose result you do not need to collect. It returns no future. Uncaught errors in that task appear in Roblox Output.
- Await pending work in a context that can yield, such as an async function or an `async do` block. A pending future pauses only the waiting coroutine.
- Both named and anonymous `async fn` declarations require named parameters instead of varargs. Only the first returned value is stored. Return a table to carry several fields.
- Access fields on the resolved value with `(await request).Name`. Writing `await request.Name` awaits the field itself.
- Keep the type name `Future<T>` available for the compiler's helpers. There is no built-in cancellation or timeout. A future whose operation never finishes will keep its waiters suspended.
