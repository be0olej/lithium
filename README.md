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
- [Step-by-step example with generated Luau](docs/walkthrough.md)
- [Bindings, functions and type checks](docs/syntax.md)
- [Operators](docs/operators.md)
- [Modules](docs/modules.md)
- [Luau packages, Wally and pesde](docs/packages.md)
- [Structs, interfaces, traits and implementations](docs/constructs.md)
- [Async](docs/futures.md)
- [Configuration and map API](docs/project.md)
- [VS Code](docs/editor.md)

The compiler emits --!strict and validates syntax. Run a Luau type checker separately. Syntax and editor design take inspiration from [Alloy](https://alloy-luau.github.io/) and its [extensions](https://github.com/alloy-luau/extensions).

## Publish the VS Code extension

The [extension workflow](https://github.com/be0olej/lithium/actions/workflows/vscode.yml) tests and packages the extension on relevant main branch pushes. Use **Run workflow** for a preview artifact without publishing.

For a release, commit the desired version in editors/vscode/package.json and its lockfile. Push main first. From the repository root, tag the exact release commit using the manifest version. For example, for version 0.3.1 run

```sh
git tag vscode-v0.3.1
git push origin vscode-v0.3.1
```

The tag must match the manifest. GitHub Releases receives the VSIX automatically. The CLI is installed separately.

For optional [Marketplace publishing](https://code.visualstudio.com/api/working-with-extensions/publishing-extension), set up the following before tagging.

1. Ensure the publisher ID in editors/vscode/package.json belongs to your Marketplace account. The current value is lithium-local. Changing it changes the extension identity.
2. In GitHub Settings → Environments, create **vscode-marketplace**. Restrict deployments to trusted release tags, and store a Marketplace Publish token as the environment secret **VSCE_PAT**.
3. Under Settings → Secrets and variables → Actions → Variables, create the repository variable **PUBLISH_VSCODE** with value **true**.

Marketplace publishing reuses the tested GitHub release artifact. If credentials fail, fix the secret and rerun the failed job.
