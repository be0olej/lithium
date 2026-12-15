import { test } from "node:test";
import { deepEqual } from "node:assert/strict";
import { parseDiagnostics } from "./diagnostics";

test("preserves drive letters and message punctuation", () => {
    const file = "C:\\n&d\\my app\\main.pb";
    deepEqual(parseDiagnostics(file + ":5:2: expected: expression\r\n"), [
        { file, row: 4, column: 1, message: "expected: expression" }
    ]);
});

test("skips logs, retains multiple locations and clamps zero", () => {
    deepEqual(parseDiagnostics("Building\na.pb:0:0: A\na.pb:1:8: B"), [
        { file: "a.pb", row: 0, column: 0, message: "A" },
        { file: "a.pb", row: 0, column: 7, message: "B" }
    ]);
});
