import { test } from "node:test";
import { deepEqual } from "node:assert/strict";
import { parseDiagnostics } from "./diagnostics";

test("preserves drive letters and message punctuation", () => {
    const file = "C:\\n&d\\my app\\main.lithlu";
    deepEqual(parseDiagnostics(file + ":5:2: expected: expression\r\n"), [
        { file, row: 4, column: 1, message: "expected: expression" }
    ]);
});

test("skips logs, retains multiple locations and clamps zero", () => {
    deepEqual(parseDiagnostics("Building\na.lithlu:0:0: A\na.lithlu:1:8: B"), [
        { file: "a.lithlu", row: 0, column: 0, message: "A" },
        { file: "a.lithlu", row: 0, column: 7, message: "B" }
    ]);
});
