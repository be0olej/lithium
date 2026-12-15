export function parseDiagnostics(output: string) {
    return output.split(/\r?\n/).flatMap(line => {
        const match = /^(.+?):(\d+):(\d+):\s*(.+)$/.exec(line);
        if (!match) return [];
        const [, file, row, column, message] = match;
        return [{ file, row: Math.max(0, Number(row) - 1), column: Math.max(0, Number(column) - 1), message }];
    });
}
