import {
  XAP_BUILTIN_DOCS,
  XAP_MACRO_DOCS,
  XAP_NAMESPACE_DOCS,
  XASM_DIRECTIVE_DOCS,
  XASM_INSTRUCTION_DOCS,
  isInsideStringOrComment,
} from "./hoverDocs";
import { OutlineNode } from "./tokens";
import {
  BUILTIN_MACROS,
  NS_BUILTINS,
  STANDALONE_BUILTINS,
  XAP_KEYWORDS,
  analyzeXap,
} from "./xapAnalyzer";
import { XASM_MNEMONICS, analyzeXasm } from "./xasmAnalyzer";

export type CompletionKind =
  | "function"
  | "module"
  | "keyword"
  | "constant"
  | "variable"
  | "property"
  | "reference";

export interface CompletionSpec {
  label: string;
  kind: CompletionKind;
  detail?: string;
  documentation?: string;
  insertText?: string;
  isSnippet?: boolean;
  replaceStart?: number;
  replaceEnd?: number;
}

const XAP_BUILTIN_SNIPPETS: Record<string, { detail: string; snippet: string }> = {
  print: { detail: "(...args) -> void", snippet: "print(${1:expr})" },
  println: { detail: "(...args) -> void", snippet: "println(${1:expr})" },
  assert: { detail: "(cond[, msg]) -> void", snippet: "assert(${1:cond})" },
  max: { detail: "(a, b) -> i64", snippet: "max(${1:a}, ${2:b})" },
  min: { detail: "(a, b) -> i64", snippet: "min(${1:a}, ${2:b})" },
  "gc.alloc": { detail: "(size) -> handle", snippet: "alloc(${1:size})" },
  "gc.free": { detail: "(handle) -> void", snippet: "free(${1:handle})" },
  "gc.read": { detail: "(handle, offset) -> i64", snippet: "read(${1:handle}, ${2:offset})" },
  "gc.write": { detail: "(handle, offset, val) -> void", snippet: "write(${1:handle}, ${2:offset}, ${3:val})" },
  "gc.read8": { detail: "(handle, offset) -> u8", snippet: "read8(${1:handle}, ${2:offset})" },
  "gc.write8": { detail: "(handle, offset, byte) -> void", snippet: "write8(${1:handle}, ${2:offset}, ${3:byte})" },
  "gc.len": { detail: "(handle) -> i64", snippet: "len(${1:handle})" },
  "gc.collect": { detail: "() -> freed", snippet: "collect()" },
  "gc.live": { detail: "() -> count", snippet: "live()" },
  "gc.str": { detail: '("lit") -> handle', snippet: 'str("${1:text}")' },
  "gc.print": { detail: "(handle) -> void", snippet: "print(${1:handle})" },
  "gc.prints": { detail: "(handle, offset, len) -> void", snippet: "prints(${1:handle}, ${2:offset}, ${3:len})" },
  "fs.read": { detail: "(path) -> handle | 0", snippet: "read(${1:path})" },
  "fs.write": { detail: "(path, data) -> 1 | 0", snippet: "write(${1:path}, ${2:data})" },
  "thread.spawn": { detail: "(fn_name, ...args) -> tid", snippet: "spawn(${1:worker})" },
  "thread.join": { detail: "(tid) -> i64", snippet: "join(${1:tid})" },
  "thread.yield": { detail: "() -> void", snippet: "yield()" },
  "mutex.new": { detail: "() -> mid", snippet: "new()" },
  "mutex.lock": { detail: "(mid) -> void", snippet: "lock(${1:mid})" },
  "mutex.unlock": { detail: "(mid) -> void", snippet: "unlock(${1:mid})" },
};

const XAP_MACRO_SNIPPETS: Record<string, { detail: string; snippet: string }> = {
  include: { detail: "file macro", snippet: 'include("${1:lib/file.xap}")' },
  const: { detail: "file macro", snippet: "const(${1:NAME}, ${2:0})" },
  entry: { detail: "file macro", snippet: "entry(${1:main})" },
  target: { detail: "file macro", snippet: "target(${1:xvm})" },
  memory: { detail: "file macro", snippet: "memory(${1:4096})" },
  stack: { detail: "file macro", snippet: "stack(${1:1024})" },
  feature: { detail: "file macro", snippet: "feature(${1:asserts})" },
  trace: { detail: "fn macro", snippet: "trace" },
  deprecated: { detail: "fn macro", snippet: 'deprecated("${1:reason}")' },
};

const XASM_DIRECTIVE_ITEMS: { label: string; detail: string; snippet?: string }[] = [
  { label: ".data", detail: "Data segment header" },
  { label: ".code", detail: "Code segment header" },
  { label: ".entry", detail: "Entry label directive", snippet: ".entry ${1:main}" },
  { label: ".memory", detail: "Linear memory size directive", snippet: ".memory ${1:4096}" },
  { label: ".stack", detail: "Max call depth directive", snippet: ".stack ${1:1024}" },
];

const XASM_INSTR_OPERANDS: Record<string, string> = {
  push: "${1:0}",
  pushs: "${1:label}",
  jmp: "${1:label}",
  jz: "${1:label}",
  jnz: "${1:label}",
  call: "${1:label} ${2:argc}",
  spawn: "${1:label} ${2:argc}",
  load: "${1:slot}",
  store: "${1:slot}",
  loadg: "${1:slot}",
  storeg: "${1:slot}",
  refl: "${1:slot}",
  refg: "${1:slot}",
};

function parseParams(detail: string): string[] {
  const inner = detail.trim().replace(/^\(/, "").replace(/\)$/, "").trim();
  if (!inner) {
    return [];
  }
  return inner.split(",").map((p) => p.trim()).filter(Boolean);
}

function buildUserFnSnippet(name: string, detail: string): string {
  const params = parseParams(detail);
  if (params.length === 0) {
    return `${name}()`;
  }
  const placeholders = params.map((p, idx) => `\${${idx + 1}:${p}}`).join(", ");
  return `${name}(${placeholders})`;
}

export function getXapCompletions(
  docText: string,
  lineIdx: number,
  charPos: number,
  extraOutline: OutlineNode[] = []
): CompletionSpec[] {
  const lines = docText.split(/\r?\n/);
  const lineText = lines[lineIdx] ?? "";

  if (isInsideStringOrComment(lineText, charPos, "slash")) {
    return [];
  }

  const beforeCursor = lineText.slice(0, charPos);

  // Macro attribute context: `#[...`
  const macroMatch = /#\[\s*([A-Za-z_][A-Za-z0-9_]*)?$/.exec(beforeCursor);
  if (macroMatch) {
    const prefixLen = (macroMatch[1] ?? "").length;
    const replaceStart = charPos - prefixLen;
    return Array.from(BUILTIN_MACROS).map((name) => {
      const meta = XAP_MACRO_SNIPPETS[name];
      return {
        label: name,
        kind: "property",
        detail: meta?.detail ?? "macro",
        documentation: XAP_MACRO_DOCS[name],
        insertText: meta?.snippet ?? name,
        isSnippet: true,
        replaceStart,
        replaceEnd: charPos,
      };
    });
  }

  // Namespaced built-in member context: `gc.`, `fs.`, `thread.`, `mutex.`
  const memberMatch = /\b([A-Za-z_][A-Za-z0-9_]*)\.([A-Za-z0-9_]*)$/.exec(
    beforeCursor
  );
  if (memberMatch && NS_BUILTINS[memberMatch[1]]) {
    const ns = memberMatch[1];
    const replaceStart = charPos - memberMatch[2].length;
    return Array.from(NS_BUILTINS[ns]).map((member) => {
      const full = `${ns}.${member}`;
      const meta = XAP_BUILTIN_SNIPPETS[full];
      return {
        label: member,
        kind: "function",
        detail: meta?.detail ?? full,
        documentation: XAP_BUILTIN_DOCS[full],
        insertText: meta?.snippet ?? `${member}()`,
        isSnippet: true,
        replaceStart,
        replaceEnd: charPos,
      };
    });
  }

  const items: CompletionSpec[] = [];
  const seen = new Set<string>();

  // Built-in namespaces
  for (const ns of Object.keys(NS_BUILTINS)) {
    seen.add(ns);
    items.push({
      label: ns,
      kind: "module",
      detail: "built-in namespace",
      documentation: XAP_NAMESPACE_DOCS[ns],
    });
  }

  // Standalone built-ins
  for (const fn of STANDALONE_BUILTINS) {
    seen.add(fn);
    const meta = XAP_BUILTIN_SNIPPETS[fn];
    items.push({
      label: fn,
      kind: "function",
      detail: meta?.detail ?? "built-in",
      documentation: XAP_BUILTIN_DOCS[fn],
      insertText: meta?.snippet ?? `${fn}()`,
      isSnippet: true,
    });
  }

  // User symbols from current file + #[include(...)] files
  const { outline } = analyzeXap(docText);
  const allOutline = [...outline, ...extraOutline];

  for (const node of allOutline) {
    if (seen.has(node.name)) {
      continue;
    }
    seen.add(node.name);
    if (node.kind === "function") {
      items.push({
        label: node.name,
        kind: "function",
        detail: `fn ${node.name}${node.detail}`,
        insertText: buildUserFnSnippet(node.name, node.detail),
        isSnippet: true,
      });
    } else if (node.kind === "constant") {
      items.push({
        label: node.name,
        kind: "constant",
        detail: "const",
      });
    } else if (node.kind === "variable") {
      items.push({
        label: node.name,
        kind: "variable",
        detail: "global",
      });
    }
  }

  // Keywords
  for (const kw of XAP_KEYWORDS) {
    items.push({
      label: kw,
      kind: "keyword",
      detail: "keyword",
    });
  }

  return items;
}

function collectXasmSymbols(outline: OutlineNode[]): {
  codeLabels: { name: string; isFn: boolean }[];
  dataLabels: { name: string; detail: string }[];
} {
  const codeLabels: { name: string; isFn: boolean }[] = [];
  const dataLabels: { name: string; detail: string }[] = [];
  const seenCode = new Set<string>();
  const seenData = new Set<string>();

  for (const sec of outline) {
    for (const child of sec.children) {
      if (child.kind === "data") {
        if (!seenData.has(child.name)) {
          seenData.add(child.name);
          dataLabels.push({ name: child.name, detail: child.detail });
        }
      } else if (child.kind === "function" || child.kind === "label") {
        if (!seenCode.has(child.name)) {
          seenCode.add(child.name);
          codeLabels.push({
            name: child.name,
            isFn: child.kind === "function",
          });
        }
      }
    }
  }

  return { codeLabels, dataLabels };
}

export function getXasmCompletions(
  docText: string,
  lineIdx: number,
  charPos: number
): CompletionSpec[] {
  const lines = docText.split(/\r?\n/);
  const lineText = lines[lineIdx] ?? "";

  if (isInsideStringOrComment(lineText, charPos, "semicolon")) {
    return [];
  }

  const beforeCursor = lineText.slice(0, charPos);
  const trimmedLeft = beforeCursor.replace(/^\s+/, "");

  // Typing a header/section directive (`.`, `.da`, `.en`, ...)
  const dotMatch = /(?:^|\s)(\.[A-Za-z0-9_]*)$/.exec(beforeCursor);
  if (dotMatch && /^\.[A-Za-z0-9_]*$/.test(trimmedLeft)) {
    const replaceStart = charPos - dotMatch[1].length;
    return XASM_DIRECTIVE_ITEMS.map((d) => ({
      label: d.label,
      kind: "keyword",
      detail: d.detail,
      documentation: XASM_DIRECTIVE_DOCS[d.label],
      insertText: d.snippet ?? d.label,
      isSnippet: Boolean(d.snippet),
      replaceStart,
      replaceEnd: charPos,
    }));
  }

  // Strip optional leading `label:` on the current line.
  const colonIdx = trimmedLeft.indexOf(":");
  const stmtBefore =
    colonIdx >= 0 && !trimmedLeft.slice(0, colonIdx).includes(" ")
      ? trimmedLeft.slice(colonIdx + 1)
      : trimmedLeft;

  const endsWithSpace = /\s$/.test(stmtBefore);
  const words = stmtBefore.trim().length > 0 ? stmtBefore.trim().split(/\s+/) : [];

  // Operand position (first token already finished)
  if (words.length >= 2 || (words.length === 1 && endsWithSpace)) {
    const head = words[0].toLowerCase();
    const argIndex = endsWithSpace ? words.length - 1 : words.length - 2;
    if (argIndex !== 0) {
      return [];
    }

    const { outline } = analyzeXasm(docText);
    const { codeLabels, dataLabels } = collectXasmSymbols(outline);

    if (
      head === ".entry" ||
      head === "jmp" ||
      head === "jz" ||
      head === "jnz" ||
      head === "call" ||
      head === "spawn"
    ) {
      return codeLabels.map((lbl) => ({
        label: lbl.name,
        kind: lbl.isFn ? "function" : "reference",
        detail: lbl.isFn ? "code procedure" : "code label",
      }));
    }

    if (head === "push" || head === "pushs") {
      return dataLabels.map((lbl) => ({
        label: lbl.name,
        kind: "constant",
        detail: lbl.detail || "data label",
      }));
    }

    return [];
  }

  // Mnemonic or section/header directive start
  const items: CompletionSpec[] = [];

  for (const d of XASM_DIRECTIVE_ITEMS) {
    items.push({
      label: d.label,
      kind: "keyword",
      detail: d.detail,
      documentation: XASM_DIRECTIVE_DOCS[d.label],
      insertText: d.snippet ?? d.label,
      isSnippet: Boolean(d.snippet),
    });
  }

  for (const op of XASM_MNEMONICS) {
    const opSnippet = XASM_INSTR_OPERANDS[op];
    items.push({
      label: op,
      kind: "keyword",
      detail: "XASM instruction",
      documentation: XASM_INSTRUCTION_DOCS[op],
      insertText: opSnippet ? `${op} ${opSnippet}` : op,
      isSnippet: Boolean(opSnippet),
    });
  }

  return items;
}
