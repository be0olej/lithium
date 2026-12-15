# VS Code

The local extension highlights `.lithlu` files, provides snippets, and runs Lithium from the editor. The Rust language server checks unsaved text and provides completion, hover and navigation.

## Install from source

With Node.js 22 or newer, run these commands from the repository root.

```sh
cd editors/vscode
npm ci --ignore-scripts
npm test
npm run package
```

In VS Code, open the Command Palette and choose **Extensions: Install from VSIX…**. Select the generated `.vsix` file in `editors/vscode`.

Install the compiler on your PATH or set **Lithium › Executable** in user settings to the absolute path of your compiled binary. Restart VS Code after changing PATH.

## Check a file

1. Open the trusted project folder containing `lithium.toml`.
2. Open a `.lithlu` file. If another extension claims this suffix, click the language name in the status bar and choose **Lithium**.
3. Type `asyncdo` and select the snippet. Other prefixes include `asyncfn`, `import` and `exportconst`.
4. Save the file. Open **View → Problems** to inspect any reported locations.

## Try the language server

Install the matching compiler with `cargo install --path compiler --locked --force` from the repository root. Reload VS Code after upgrading. The extension starts `lithium lsp` over standard input and output for each trusted workspace folder.

Open `src/example.lithlu` in the example project and try these steps.

1. Type `local bag = script.Parent.` and press Ctrl+Space. Choose **inventory**.
2. Hover over **inventory** to see its class. Press F12 on the name to open its source file.
3. Type `local limit: number = 64` and then `print(limit)` on the next line. Hover over the reference to see the declaration.
4. Delete the value after the equals sign on the last line of a declaration at the end of the file. Check Problems, then restore the value without saving.

The server builds the native instance tree in memory from lithium.toml and source paths. File events refresh it. Use `game.ReplicatedStorage`, `script.Parent`, or `workspace` when mounted under Workspace. Dot access, optional access and child lookup arrows work for simple chains.

Local lookup uses earlier single-line declarations. It can confuse shadowed names, comments and nested scopes. Diagnostics cover compilation errors and may use generated line numbers. Full Luau type inference, API member lists and imported symbol resolution are outside this version.

For CLI-only checks, disable `lithium.languageServer` and reload the window. In that mode `lithium.checkOnSave` controls automatic checks. **Lithium: Check File** checks the saved file manually.

## Build the project

Save all files, then run **Lithium: Build Project**. The command runs `lithium build` in the active file’s workspace folder. In a multi-root workspace, select a file from the desired project first. Open **View → Output → Lithium** for the build log or to diagnose missing compiler errors.
