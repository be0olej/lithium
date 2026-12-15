import { LanguageClient } from "vscode-languageclient/node";

import * as vscode from "vscode";
import { execFile } from "node:child_process";
import { dirname, isAbsolute } from "node:path";
import { parseDiagnostics } from "./diagnostics";

const clients: LanguageClient[] = [];
export async function deactivate() {
    await Promise.all(clients.splice(0).map(client => client.stop()));
}

export function activate(context: vscode.ExtensionContext) {
    const problems = vscode.languages.createDiagnosticCollection("lithium");
    const output = vscode.window.createOutputChannel("Lithium");
    const config = vscode.workspace.getConfiguration("lithium");
    const command = config.get<string>("executable", "lithium");
    const folders = vscode.workspace.workspaceFolders ?? [];
    const live = config.get<boolean>("languageServer", true) && folders.length > 0;
    if (live && (command === "lithium" || isAbsolute(command))) {
        for (const folder of folders) {
            const watcher = vscode.workspace.createFileSystemWatcher(
                new vscode.RelativePattern(folder, "**/{*.lithlu,*.luau,*.lua,lithium.toml}"));
            context.subscriptions.push(watcher);
            const client = new LanguageClient("lithium-" + folder.index, "Lithium", {
                command, args: ["lsp"], options: { cwd: folder.uri.fsPath }
            }, {
                workspaceFolder: folder,
                documentSelector: [{language:"lithium", scheme:"file", pattern: folders.length === 1 ? undefined : folder.uri.fsPath.split("\\").join("/") + "/**/*.lithlu"}],
                synchronize: {fileEvents: watcher},
                outputChannel: output
            });
            clients.push(client);
            void client.start().catch(error => output.appendLine(String(error)));
        }
    }
    const checks = new WeakMap<vscode.TextDocument, symbol>();

    function run(build: boolean, doc = vscode.window.activeTextEditor?.document, quiet = false) {
        const folder = doc && vscode.workspace.getWorkspaceFolder(doc.uri);
        const root = folder ?? vscode.workspace.workspaceFolders?.[0];
        if (build && !root) {
            void vscode.window.showWarningMessage("Open the folder containing lithium.toml first.");
            return;
        }
        if (!build && (!doc || doc.languageId !== "lithium" || doc.uri.scheme !== "file" || doc.isDirty)) {
            void vscode.window.showWarningMessage("Save and select a local Lithium file first.");
            return;
        }
        const cwd = build ? root!.uri.fsPath : folder?.uri.fsPath ?? dirname(doc!.fileName);
        const executable = vscode.workspace.getConfiguration("lithium").get<string>("executable", "lithium");
        if (!executable || (executable !== "lithium" && !isAbsolute(executable))) {
            void vscode.window.showErrorMessage("Set lithium.executable to an absolute path or lithium.");
            return;
        }
        const args = build ? ["build"] : ["check", doc!.fileName];
        const token = Symbol();
        const version = doc?.version;
        if (!build && doc) checks.set(doc, token);
        execFile(executable, args, { cwd, windowsHide: true, encoding: "utf8" }, (error, stdout, stderr) => {
            if (!build && doc && (doc.isClosed || version !== doc.version || checks.get(doc) !== token)) return;
            const report = [stdout, stderr].filter(Boolean).join("\n").trim();
            output.appendLine([args.join(" "), report, error?.message].filter(Boolean).join("\n"));
            if (build) output.show(true);
            const issues = parseDiagnostics(report);
            if (!live && !build && doc) {
                problems.set(doc.uri, issues.map(({ row, column, message }) => {
                    const start = doc.validatePosition(new vscode.Position(row, column));
                    const range = doc.getWordRangeAtPosition(start) ?? new vscode.Range(start, start);
                    return new vscode.Diagnostic(range, message);
                }));
            }
            if (error && (build || !issues.length)) {
                output.show(true);
                void vscode.window.showErrorMessage("Lithium failed. See the Lithium output channel for details.");
            } else if (!quiet && !issues.length) {
                vscode.window.setStatusBarMessage(build ? "Lithium built project" : "Lithium check passed", 3000);
            }
        });
    }

    context.subscriptions.push(problems, output,
        vscode.commands.registerCommand("lithium.check", () => run(false)),
        vscode.commands.registerCommand("lithium.build", () => run(true)),
        vscode.workspace.onDidCloseTextDocument(doc => problems.delete(doc.uri)),
        vscode.workspace.onDidSaveTextDocument(doc => {
            if (!live && doc.languageId === "lithium" && doc.uri.scheme === "file" &&
                vscode.workspace.getConfiguration("lithium", doc.uri).get("checkOnSave", true)) {
                run(false, doc, true);
            }
        })
    );
}
