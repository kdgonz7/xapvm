export interface ParsedDiagnostic {
  severity: "error" | "warning";
  file?: string;
  line: number;
  col?: number;
  message: string;
}

const FILE_LINE_COL_RE = /^(error|warning):\s+(.+?):(\d+):(\d+):\s+(.*)$/;
const LINE_COL_RE = /^(error|warning):\s+(\d+):(\d+):\s+(.*)$/;
const XASM_LINE_RE = /^(error|warning):\s+line\s+(\d+):\s+(.*)$/;
const GENERIC_RE = /^(error|warning):\s+(.*)$/;

/**
 * Parse stderr lines produced by `xapvm check <file>` (and `xap-lang` / `xap-asm`).
 */
export function parseDiagnostics(stderr: string): ParsedDiagnostic[] {
  const results: ParsedDiagnostic[] = [];
  const lines = stderr.split(/\r?\n/);

  for (const raw of lines) {
    const line = raw.trim();
    if (!line) {
      continue;
    }

    let m = FILE_LINE_COL_RE.exec(line);
    if (m) {
      results.push({
        severity: m[1] === "warning" ? "warning" : "error",
        file: m[2],
        line: Number.parseInt(m[3], 10),
        col: Number.parseInt(m[4], 10),
        message: m[5],
      });
      continue;
    }

    m = LINE_COL_RE.exec(line);
    if (m) {
      results.push({
        severity: m[1] === "warning" ? "warning" : "error",
        line: Number.parseInt(m[2], 10),
        col: Number.parseInt(m[3], 10),
        message: m[4],
      });
      continue;
    }

    m = XASM_LINE_RE.exec(line);
    if (m) {
      results.push({
        severity: m[1] === "warning" ? "warning" : "error",
        line: Number.parseInt(m[2], 10),
        message: m[3],
      });
      continue;
    }

    m = GENERIC_RE.exec(line);
    if (m) {
      results.push({
        severity: m[1] === "warning" ? "warning" : "error",
        line: 1,
        col: 1,
        message: m[2],
      });
    }
  }

  return results;
}
