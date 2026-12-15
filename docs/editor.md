# VS Code

The local extension highlights `.pb` files, provides snippets, and runs Lithium from the editor. It reports compiler errors on save. It does not provide a language server or live type checking.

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
2. Open a `.pb` file. If another extension claims this suffix, click the language name in the status bar and choose **Lithium**.
3. Type `asyncdo` and select the snippet. Other prefixes include `asyncfn`, `import` and `exportconst`.
4. Save the file. Open **View → Problems** to inspect any reported locations.

Turn off `lithium.checkOnSave` to check manually with **Lithium: Check File**.

## Build the project

Save all files, then run **Lithium: Build Project**. The command runs `lithium build` in the active file’s workspace folder. In a multi-root workspace, select a file from the desired project first. Open **View → Output → Lithium** for the build log or to diagnose missing compiler errors.
