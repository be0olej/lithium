# <img src="docs/public/lithium.png" width="42" alt=""> Lithium

[Read the documentation](https://be0olej.github.io/lithium/)

Write .lithlu files and compile them to strict Luau with Rust. This is an experimental compiler with a native sourcemap generator and a TypeScript VS Code extension.

## Try the included project

Install stable Rust and a C++ compiler for the bundled Luau frontend. On Windows use Visual Studio Build Tools with Desktop development with C++. From this directory run

```sh
cargo install --path compiler --locked
lithium build
lithium compile src/example.lithlu
```

Inspect **out/example.luau** and **sourcemap.json**. Use **cargo test** for the Rust tests. To preview the VitePress guide use Node 22+, run **npm ci** and then **npm run docs**.

- [Getting started](docs/index.md)
- [Operators](docs/operators.md)
- [Modules](docs/modules.md)
- [Structs and bindings](docs/constructs.md)
- [Async](docs/futures.md)
- [Configuration and map API](docs/project.md)
- [VS Code](docs/editor.md)

The compiler emits --!strict and validates syntax. Run a Luau type checker separately. Syntax and editor design take inspiration from [Alloy](https://alloy-luau.github.io/) and its [extensions](https://github.com/alloy-luau/extensions).
