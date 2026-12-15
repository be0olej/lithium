# Async functions and futures

An async function starts work immediately and returns a future. Its return annotation describes the single value that the future will produce. In this example, `load(1)` returns a `Future<string>`.

```lua
async function load(id: number): string
    task.wait(0.1)
    if id < 1 then
        error("Expected a positive ID")
    end
    return `Profile {id}`
end

async do
    local first = load(1)
    local second = load(-1)
    print(await first)
    local value, failure = try await second
    if failure ~= nil then
        warn(failure)
    else
        print(value)
    end
end
```

Both calls start before the first wait. After about a tenth of a second the block prints `Profile 1` and warns about the invalid ID.

- `await future` pauses the current coroutine until completion. It returns the result or raises the original error.
- `try await future` returns `value, nil` on success and `nil, failure` on failure. Assigning only one variable discards the error.
- `async do ... end` starts a separate task and discards its result. Uncaught errors in the block go to the Roblox output.
- Multiple callers can await the same future. Completed futures return immediately.

Use a yieldable context for pending futures. Lithium emits the helper functions directly into the module. They require Roblox's task scheduler. The generated `Future<T>` type is reserved in modules using these helpers. Use named parameters and one return value. Varargs, cancellation and timeouts are unsupported.
