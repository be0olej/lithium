import { build } from "esbuild";

await build({
    entryPoints: ["src/extension.ts"],
    bundle: true,
    platform: "node",
    external: ["vscode"],
    outfile: "dist/extension.js",
});
