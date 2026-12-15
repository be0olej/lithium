use lithium::compile;

#[test]
fn typed_literals() {
    for (src, expected) in [
        ("let score: number = false", "expected number"),
        ("let mut label: string = 4", "expected string"),
        (
            "interface Bag { size: number }\nlet b = {} satisfies Bag",
            "missing field Bag.size",
        ),
        (
            "interface Bag { size: number }\nlet b = {size = false} satisfies Bag",
            "Bag.size",
        ),
        ("let a = 3\na += 2", "cannot reassign"),
    ] {
        assert!(compile(src).unwrap_err().contains(expected), "{src}")
    }
}

#[test]
fn combined() {
    let code = compile(
        r#"
pub interface Item { name: string, count: number, note: string? }
let one = { name = "log", count = 2, extra = 4 } satisfies Item
let two = {
    name = "ore",
    count = 3,
} satisfies Item
fn apply<T>(v: T, f: (T) -> number) -> number
    return f(v)
end
pub fn total() -> number
    let mut sum: number = 0
    a, b := one, two
    for _, item in {a,b} do
        sum += apply(item, function(x) return x.count end)
    end
    return sum + (one?.extra ?? 0)
end
"#,
    )
    .unwrap();
    let lua = mlua::Lua::new();
    let module: mlua::Table = lua.load(code).eval().unwrap();
    assert_eq!(
        module
            .get::<mlua::Function>("total")
            .unwrap()
            .call::<i64>(())
            .unwrap(),
        9
    );
}

#[test]
fn generic_async() {
    compile("pub async fn echo<T>(value: T) -> T\n return value\nend").unwrap();
}

#[test]
fn inventory_example() {
    let source = include_str!("../../examples/inventory.lithlu");
    let lua = mlua::Lua::new();
    let module: mlua::Table = lua.load(compile(source).unwrap()).eval().unwrap();
    assert_eq!(
        module
            .get::<mlua::Function>("total")
            .unwrap()
            .call::<i64>(())
            .unwrap(),
        44
    );
    compile("interface Box<T> { value: T }\nlet response = { value = 1 } satisfies Box<number>")
        .unwrap();
}

#[test]
fn anonymous_async_fn() {
    let code = compile(
        "let double = async fn(n: number) -> number return n * 2 end\nreturn await double(4)",
    )
    .unwrap();
    let lua = mlua::Lua::new();
    lua.load("task = {spawn = function(f) f() end}")
        .exec()
        .unwrap();
    assert_eq!(lua.load(code).eval::<i64>().unwrap(), 8);
}
