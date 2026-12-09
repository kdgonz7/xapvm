import {
  FoldRange,
  OutlineNode,
  SemanticTokenItem,
  TokenModifier,
  sortSemanticTokens,
} from "./tokens";

export const XASM_MNEMONICS = new Set([
  "halt",
  "push",
  "pushs",
  "pop",
  "dup",
  "swap",
  "add",
  "sub",
  "mul",
  "div",
  "mod",
  "eq",
  "lt",
  "gt",
  "not",
  "jmp",
  "jz",
  "jnz",
  "call",
  "ret",
  "load",
  "store",
  "ld8",
  "st8",
  "print",
  "prints",
  "loadg",
  "storeg",
  "refl",
  "refg",
  "loadr",
  "storer",
  "alloc",
  "free",
  "hload8",
  "hstore8",
  "hload64",
  "hstore64",
  "hlen",
  "gccollect",
  "gclive",
  "spawn",
  "join",
  "yield",
  "mutexnew",
  "mutexlock",
  "mutexunlock",
  "hprints",
  "hfromdata",
  "fileread",
  "filewrite",
]);

const BRANCH_MNEMONICS = new Set(["jmp", "jz", "jnz"]);
const CALL_MNEMONICS = new Set(["call", "spawn"]);
const DATA_REF_MNEMONICS = new Set(["push", "pushs"]);
const INT_RE = /^-?\d+$/;

interface WordSpan {
  text: string;
  char: number;
  length: number;
}

type LineKind =
  | { kind: "empty" }
  | { kind: "section"; section: "data" | "code"; directive: WordSpan }
  | { kind: "directive"; name: ".entry" | ".memory" | ".stack"; directive: WordSpan; arg?: WordSpan }
  | {
      kind: "dataEntry";
      label?: WordSpan;
      colonChar?: number;
      strSpan?: WordSpan;
    }
  | {
      kind: "codeStmt";
      label?: WordSpan;
      colonChar?: number;
      mnemonic?: WordSpan;
      args: WordSpan[];
    };

interface AnalyzedLine {
  lineIdx: number;
  lineLength: number;
  sectionAtStart: "data" | "code";
  comment?: { char: number; length: number };
  parsed: LineKind;
}

export interface XasmAnalysis {
  tokens: SemanticTokenItem[];
  outline: OutlineNode[];
  foldRanges: FoldRange[];
}

function splitCommentIndex(line: string): number {
  let inStr = false;
  let escaped = false;
  for (let i = 0; i < line.length; i++) {
    const ch = line[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") {
        escaped = true;
      } else if (ch === '"') {
        inStr = false;
      }
    } else if (ch === '"') {
      inStr = true;
    } else if (ch === ";") {
      return i;
    }
  }
  return -1;
}

function scanWords(line: string, start: number, end: number): WordSpan[] {
  const words: WordSpan[] = [];
  let i = start;
  while (i < end) {
    while (i < end && (line[i] === " " || line[i] === "\t")) {
      i++;
    }
    if (i >= end) {
      break;
    }
    const wStart = i;
    while (i < end && line[i] !== " " && line[i] !== "\t") {
      i++;
    }
    words.push({
      text: line.slice(wStart, i),
      char: wStart,
      length: i - wStart,
    });
  }
  return words;
}

function findLabelColonOutsideString(line: string, start: number, end: number): number {
  let inStr = false;
  let escaped = false;
  for (let i = start; i < end; i++) {
    const ch = line[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (inStr) {
      if (ch === "\\") {
        escaped = true;
      } else if (ch === '"') {
        inStr = false;
      }
    } else if (ch === '"') {
      inStr = true;
    } else if (ch === ":") {
      return i;
    } else if (ch === " " || ch === "\t") {
      return -1;
    }
  }
  return -1;
}

function findQuotedSpan(line: string, start: number, end: number): WordSpan | undefined {
  let i = start;
  while (i < end && (line[i] === " " || line[i] === "\t")) {
    i++;
  }
  if (i >= end || line[i] !== '"') {
    return undefined;
  }
  const qStart = i;
  i++;
  let escaped = false;
  while (i < end) {
    const ch = line[i];
    if (escaped) {
      escaped = false;
    } else if (ch === "\\") {
      escaped = true;
    } else if (ch === '"') {
      i++;
      break;
    }
    i++;
  }
  return {
    text: line.slice(qStart, i),
    char: qStart,
    length: i - qStart,
  };
}

function parseLine(
  rawLine: string,
  lineIdx: number,
  section: "data" | "code"
): AnalyzedLine {
  const commentIdx = splitCommentIndex(rawLine);
  const codeEnd = commentIdx >= 0 ? commentIdx : rawLine.length;
  const comment =
    commentIdx >= 0
      ? { char: commentIdx, length: rawLine.length - commentIdx }
      : undefined;

  let trimStart = 0;
  while (trimStart < codeEnd && (rawLine[trimStart] === " " || rawLine[trimStart] === "\t")) {
    trimStart++;
  }
  let trimEnd = codeEnd;
  while (trimEnd > trimStart && (rawLine[trimEnd - 1] === " " || rawLine[trimEnd - 1] === "\t")) {
    trimEnd--;
  }

  if (trimStart >= trimEnd) {
    return {
      lineIdx,
      lineLength: rawLine.length,
      sectionAtStart: section,
      comment,
      parsed: { kind: "empty" },
    };
  }

  const trimmed = rawLine.slice(trimStart, trimEnd);

  if (trimmed === ".data" || trimmed === ".code") {
    const targetSec = trimmed === ".data" ? "data" : "code";
    return {
      lineIdx,
      lineLength: rawLine.length,
      sectionAtStart: section,
      comment,
      parsed: {
        kind: "section",
        section: targetSec,
        directive: {
          text: trimmed,
          char: trimStart,
          length: trimmed.length,
        },
      },
    };
  }

  for (const dirName of [".entry", ".memory", ".stack"] as const) {
    if (
      trimmed === dirName ||
      trimmed.startsWith(`${dirName} `) ||
      trimmed.startsWith(`${dirName}\t`)
    ) {
      const restWords = scanWords(rawLine, trimStart + dirName.length, trimEnd);
      return {
        lineIdx,
        lineLength: rawLine.length,
        sectionAtStart: section,
        comment,
        parsed: {
          kind: "directive",
          name: dirName,
          directive: {
            text: dirName,
            char: trimStart,
            length: dirName.length,
          },
          arg: restWords[0],
        },
      };
    }
  }

  const colonIdx = findLabelColonOutsideString(rawLine, trimStart, trimEnd);
  let label: WordSpan | undefined;
  let stmtStart = trimStart;
  if (colonIdx >= 0) {
    let lblEnd = colonIdx;
    while (lblEnd > trimStart && (rawLine[lblEnd - 1] === " " || rawLine[lblEnd - 1] === "\t")) {
      lblEnd--;
    }
    if (lblEnd > trimStart) {
      label = {
        text: rawLine.slice(trimStart, lblEnd),
        char: trimStart,
        length: lblEnd - trimStart,
      };
    }
    stmtStart = colonIdx + 1;
  }

  if (section === "data") {
    const strSpan = findQuotedSpan(rawLine, stmtStart, trimEnd);
    return {
      lineIdx,
      lineLength: rawLine.length,
      sectionAtStart: section,
      comment,
      parsed: {
        kind: "dataEntry",
        label,
        colonChar: colonIdx >= 0 ? colonIdx : undefined,
        strSpan,
      },
    };
  }

  const words = scanWords(rawLine, stmtStart, trimEnd);
  return {
    lineIdx,
    lineLength: rawLine.length,
    sectionAtStart: section,
    comment,
    parsed: {
      kind: "codeStmt",
      label,
      colonChar: colonIdx >= 0 ? colonIdx : undefined,
      mnemonic: words[0],
      args: words.slice(1),
    },
  };
}

function makeNode(
  name: string,
  detail: string,
  kind: OutlineNode["kind"],
  line: number,
  startChar: number,
  endLine: number,
  endChar: number,
  selSpan: WordSpan
): OutlineNode {
  return {
    name,
    detail,
    kind,
    startLine: line,
    startChar,
    endLine,
    endChar,
    selStartLine: line,
    selStartChar: selSpan.char,
    selEndLine: line,
    selEndChar: selSpan.char + selSpan.length,
    children: [],
  };
}

export function analyzeXasm(text: string): XasmAnalysis {
  const rawLines = text.split(/\r?\n/);
  const analyzed: AnalyzedLine[] = [];

  // Pass 1: parse lines, track section transitions, and collect labels.
  let activeSection: "data" | "code" = "code";
  const dataLabels = new Set<string>();
  const codeLabels = new Set<string>();
  const callableLabels = new Set<string>();
  let entryLabel: string | undefined;

  for (let i = 0; i < rawLines.length; i++) {
    const entry = parseLine(rawLines[i], i, activeSection);
    analyzed.push(entry);

    if (entry.parsed.kind === "section") {
      activeSection = entry.parsed.section;
    } else if (entry.parsed.kind === "directive") {
      if (entry.parsed.name === ".entry" && entry.parsed.arg) {
        entryLabel = entry.parsed.arg.text;
        callableLabels.add(entry.parsed.arg.text);
      }
    } else if (entry.parsed.kind === "dataEntry") {
      if (entry.parsed.label) {
        dataLabels.add(entry.parsed.label.text);
      }
    } else if (entry.parsed.kind === "codeStmt") {
      if (entry.parsed.label) {
        codeLabels.add(entry.parsed.label.text);
      }
      const mn = entry.parsed.mnemonic?.text.toLowerCase();
      if (mn && CALL_MNEMONICS.has(mn) && entry.parsed.args[0]) {
        callableLabels.add(entry.parsed.args[0].text);
      }
    }
  }

  // Pass 2: build hierarchical outline (by .data / .code sections) + fold ranges.
  const outline: OutlineNode[] = [];
  const foldRanges: FoldRange[] = [];
  let currentSectionNode: OutlineNode | undefined;
  let activeCodeLabelNode: OutlineNode | undefined;
  let lastNonEmptyLine = Math.max(0, rawLines.length - 1);

  while (lastNonEmptyLine > 0 && rawLines[lastNonEmptyLine].trim().length === 0) {
    lastNonEmptyLine--;
  }

  const closeActiveLabel = (endLine: number) => {
    if (!activeCodeLabelNode) {
      return;
    }
    const clampedEnd = Math.max(activeCodeLabelNode.startLine, endLine);
    activeCodeLabelNode.endLine = clampedEnd;
    activeCodeLabelNode.endChar = rawLines[clampedEnd]?.length ?? 0;
    if (clampedEnd > activeCodeLabelNode.startLine) {
      foldRanges.push({
        start: activeCodeLabelNode.startLine,
        end: clampedEnd,
      });
    }
    activeCodeLabelNode = undefined;
  };

  const closeCurrentSection = (endLine: number) => {
    closeActiveLabel(endLine);
    if (!currentSectionNode) {
      return;
    }
    const clampedEnd = Math.max(currentSectionNode.startLine, endLine);
    currentSectionNode.endLine = clampedEnd;
    currentSectionNode.endChar = rawLines[clampedEnd]?.length ?? 0;
    if (clampedEnd > currentSectionNode.startLine) {
      foldRanges.push({
        start: currentSectionNode.startLine,
        end: clampedEnd,
      });
    }
    currentSectionNode = undefined;
  };

  const ensureImplicitCodeSection = (lineIdx: number, lineLen: number) => {
    if (!currentSectionNode) {
      currentSectionNode = makeNode(
        ".code",
        "implicit section",
        "section",
        lineIdx,
        0,
        lineIdx,
        lineLen,
        { text: "", char: 0, length: 0 }
      );
      outline.push(currentSectionNode);
    }
  };

  for (const item of analyzed) {
    const p = item.parsed;
    if (p.kind === "empty") {
      continue;
    }

    if (p.kind === "section") {
      closeCurrentSection(item.lineIdx - 1);
      const secNode = makeNode(
        p.directive.text,
        p.section === "data" ? "data segment" : "code segment",
        "section",
        item.lineIdx,
        p.directive.char,
        item.lineIdx,
        item.lineLength,
        p.directive
      );
      outline.push(secNode);
      currentSectionNode = secNode;
      continue;
    }

    if (p.kind === "directive") {
      const dirNode = makeNode(
        p.directive.text,
        p.arg?.text ?? "",
        "directive",
        item.lineIdx,
        p.directive.char,
        item.lineIdx,
        item.lineLength,
        p.directive
      );
      if (currentSectionNode) {
        currentSectionNode.children.push(dirNode);
      } else {
        outline.push(dirNode);
      }
      continue;
    }

    if (p.kind === "dataEntry") {
      if (p.label) {
        ensureImplicitCodeSection(item.lineIdx, item.lineLength);
        const dataNode = makeNode(
          p.label.text,
          p.strSpan?.text ?? "",
          "data",
          item.lineIdx,
          p.label.char,
          item.lineIdx,
          item.lineLength,
          p.label
        );
        currentSectionNode!.children.push(dataNode);
      }
      continue;
    }

    if (p.kind === "codeStmt" && p.label) {
      closeActiveLabel(item.lineIdx - 1);
      ensureImplicitCodeSection(item.lineIdx, item.lineLength);
      const isEntry = entryLabel === p.label.text;
      const isFn = isEntry || callableLabels.has(p.label.text);
      const labelNode = makeNode(
        p.label.text,
        isEntry ? "entry" : isFn ? "proc" : "label",
        isFn ? "function" : "label",
        item.lineIdx,
        p.label.char,
        item.lineIdx,
        item.lineLength,
        p.label
      );
      currentSectionNode!.children.push(labelNode);
      activeCodeLabelNode = labelNode;
    }
  }
  closeCurrentSection(lastNonEmptyLine);

  // Pass 3: emit semantic tokens.
  const semantic: SemanticTokenItem[] = [];

  for (const item of analyzed) {
    const p = item.parsed;
    const line = item.lineIdx;

    if (p.kind === "section") {
      semantic.push({
        line,
        char: p.directive.char,
        length: p.directive.length,
        type: "namespace",
        modifiers: ["declaration"],
      });
    } else if (p.kind === "directive") {
      semantic.push({
        line,
        char: p.directive.char,
        length: p.directive.length,
        type: "macro",
        modifiers: ["defaultLibrary"],
      });
      if (p.arg) {
        if (p.name === ".entry") {
          semantic.push({
            line,
            char: p.arg.char,
            length: p.arg.length,
            type: "function",
            modifiers: codeLabels.has(p.arg.text) ? ["static"] : [],
          });
        } else if (INT_RE.test(p.arg.text)) {
          semantic.push({
            line,
            char: p.arg.char,
            length: p.arg.length,
            type: "number",
            modifiers: [],
          });
        }
      }
    } else if (p.kind === "dataEntry") {
      if (p.label) {
        semantic.push({
          line,
          char: p.label.char,
          length: p.label.length,
          type: "variable",
          modifiers: ["declaration", "readonly"],
        });
      }
      if (p.strSpan) {
        semantic.push({
          line,
          char: p.strSpan.char,
          length: p.strSpan.length,
          type: "string",
          modifiers: [],
        });
      }
    } else if (p.kind === "codeStmt") {
      if (p.label) {
        const isEntry = entryLabel === p.label.text;
        const isFn = isEntry || callableLabels.has(p.label.text);
        const mods: TokenModifier[] = ["declaration"];
        if (isEntry) {
          mods.push("static");
        }
        semantic.push({
          line,
          char: p.label.char,
          length: p.label.length,
          type: isFn ? "function" : "property",
          modifiers: mods,
        });
      }

      if (p.mnemonic) {
        const mn = p.mnemonic.text.toLowerCase();
        if (XASM_MNEMONICS.has(mn)) {
          semantic.push({
            line,
            char: p.mnemonic.char,
            length: p.mnemonic.length,
            type: "keyword",
            modifiers: [],
          });
        }

        for (let ai = 0; ai < p.args.length; ai++) {
          const arg = p.args[ai];
          if (ai === 0 && (CALL_MNEMONICS.has(mn) || BRANCH_MNEMONICS.has(mn))) {
            const isFnTarget =
              CALL_MNEMONICS.has(mn) || callableLabels.has(arg.text);
            semantic.push({
              line,
              char: arg.char,
              length: arg.length,
              type: isFnTarget ? "function" : "property",
              modifiers: [],
            });
          } else if (ai === 0 && DATA_REF_MNEMONICS.has(mn)) {
            if (INT_RE.test(arg.text)) {
              semantic.push({
                line,
                char: arg.char,
                length: arg.length,
                type: "number",
                modifiers: [],
              });
            } else if (dataLabels.has(arg.text) || mn === "pushs") {
              semantic.push({
                line,
                char: arg.char,
                length: arg.length,
                type: "variable",
                modifiers: ["readonly"],
              });
            }
          } else if (INT_RE.test(arg.text)) {
            semantic.push({
              line,
              char: arg.char,
              length: arg.length,
              type: "number",
              modifiers: [],
            });
          }
        }
      }
    }

    if (item.comment) {
      semantic.push({
        line,
        char: item.comment.char,
        length: item.comment.length,
        type: "comment",
        modifiers: [],
      });
    }
  }

  return {
    tokens: sortSemanticTokens(semantic),
    outline,
    foldRanges,
  };
}
