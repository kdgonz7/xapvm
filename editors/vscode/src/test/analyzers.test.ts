import assert from "node:assert/strict";
import test from "node:test";
import { getXapCompletions, getXasmCompletions } from "../completions";
import { parseDiagnostics } from "../diagnosticParser";
import {
  XAP_BUILTIN_DOCS,
  XAP_MACRO_DOCS,
  XAP_NAMESPACE_DOCS,
  XASM_DIRECTIVE_DOCS,
  XASM_INSTRUCTION_DOCS,
  getXapHover,
  getXasmHover,
} from "../hoverDocs";
import { SemanticTokenItem } from "../tokens";
import {
  BUILTIN_MACROS,
  NS_BUILTINS,
  STANDALONE_BUILTINS,
  analyzeXap,
} from "../xapAnalyzer";
import { XASM_MNEMONICS, analyzeXasm } from "../xasmAnalyzer";

function findToken(
  tokens: SemanticTokenItem[],
  text: string,
  word: string,
  lineIdx?: number
): SemanticTokenItem | undefined {
  const lines = text.split(/\r?\n/);
  return tokens.find((t) => {
    if (lineIdx !== undefined && t.line !== lineIdx) {
      return false;
    }
    const slice = lines[t.line]?.slice(t.char, t.char + t.length);
    return slice === word;
  });
}

function assertStrictlySorted(tokens: SemanticTokenItem[]): void {
  for (let i = 1; i < tokens.length; i++) {
    const prev = tokens[i - 1];
    const curr = tokens[i];
    const ok =
      curr.line > prev.line ||
      (curr.line === prev.line && curr.char >= prev.char);
    assert.ok(
      ok,
      `tokens not sorted at index ${i}: (${prev.line},${prev.char}) before (${curr.line},${curr.char})`
    );
  }
}

test("analyzeXap produces outline and scope-aware semantic tokens", () => {
  const src = [
    `#[include("lib/mem.xap")]`,
    `#[const(LIMIT, 4)]`,
    `let g_count = 10;`,
    ``,
    `#[deprecated("use new_helper")]`,
    `fn old_helper(x) {`,
    `    let g_count = x + 1;`,
    `    g_count = g_count + LIMIT;`,
    `    return g_count;`,
    `}`,
    ``,
    `fn main() {`,
    `    let blk = gc.alloc(8);`,
    `    let data = fs.read("a.txt");`,
    `    println(old_helper(g_count));`,
    `    gc.free(blk);`,
    `    // trailing comment`,
    `}`,
  ].join("\n");

  const { tokens, outline } = analyzeXap(src);
  assertStrictlySorted(tokens);

  // Outline: LIMIT (const), g_count (variable), old_helper (function), main (function)
  assert.equal(outline.length, 4);
  assert.deepEqual(
    outline.map((n) => [n.name, n.kind]),
    [
      ["LIMIT", "constant"],
      ["g_count", "variable"],
      ["old_helper", "function"],
      ["main", "function"],
    ]
  );

  const includeMacro = findToken(tokens, src, "include", 0);
  assert.equal(includeMacro?.type, "macro");
  assert.ok(includeMacro?.modifiers.includes("defaultLibrary"));

  const limitDecl = findToken(tokens, src, "LIMIT", 1);
  assert.equal(limitDecl?.type, "variable");
  assert.deepEqual(limitDecl?.modifiers, ["declaration", "readonly", "static"]);

  const globalDecl = findToken(tokens, src, "g_count", 2);
  assert.equal(globalDecl?.type, "variable");
  assert.deepEqual(globalDecl?.modifiers, ["declaration", "static"]);

  const deprecatedFnDecl = findToken(tokens, src, "old_helper", 5);
  assert.equal(deprecatedFnDecl?.type, "function");
  assert.deepEqual(deprecatedFnDecl?.modifiers, ["declaration", "deprecated"]);

  const paramDecl = findToken(tokens, src, "x", 5);
  assert.equal(paramDecl?.type, "parameter");
  assert.deepEqual(paramDecl?.modifiers, ["declaration"]);

  // Local `let g_count` shadows global `g_count` (no static modifier)
  const localShadow = findToken(tokens, src, "g_count", 6);
  assert.equal(localShadow?.type, "variable");
  assert.deepEqual(localShadow?.modifiers, ["declaration"]);

  // Modification on local LHS of `=`
  const localMod = findToken(tokens, src, "g_count", 7);
  assert.equal(localMod?.type, "variable");
  assert.ok(localMod?.modifiers.includes("modification"));

  // Built-in namespaces and functions
  const gcNs = findToken(tokens, src, "gc", 12);
  assert.equal(gcNs?.type, "namespace");
  assert.deepEqual(gcNs?.modifiers, ["defaultLibrary"]);

  const allocFn = findToken(tokens, src, "alloc", 12);
  assert.equal(allocFn?.type, "function");
  assert.deepEqual(allocFn?.modifiers, ["defaultLibrary"]);

  const fsNs = findToken(tokens, src, "fs", 13);
  assert.equal(fsNs?.type, "namespace");

  const readFn = findToken(tokens, src, "read", 13);
  assert.equal(readFn?.type, "function");

  const printlnFn = findToken(tokens, src, "println", 14);
  assert.equal(printlnFn?.type, "function");
  assert.deepEqual(printlnFn?.modifiers, ["defaultLibrary"]);

  // Deprecated call + unshadowed global reference
  const deprecatedCall = findToken(tokens, src, "old_helper", 14);
  assert.equal(deprecatedCall?.type, "function");
  assert.deepEqual(deprecatedCall?.modifiers, ["deprecated"]);

  const globalUse = findToken(tokens, src, "g_count", 14);
  assert.equal(globalUse?.type, "variable");
  assert.deepEqual(globalUse?.modifiers, ["static"]);
});

test("analyzeXasm outlines by sections and resolves labels across passes", () => {
  const src = [
    `; factorial program`,
    `.memory 4096`,
    `.stack 128`,
    ``,
    `.data`,
    `prefix: "fact(10) = "`,
    `nl: "\\n"`,
    ``,
    `.code`,
    `.entry main`,
    `main:`,
    `    pushs prefix`,
    `    prints`,
    `    push 10`,
    `    call fact 1`,
    `    print`,
    `    halt`,
    ``,
    `fact:`,
    `    load 0`,
    `    push 2`,
    `    lt`,
    `    jz recurse`,
    `    push 1`,
    `    ret`,
    ``,
    `recurse:`,
    `    load 0`,
    `    ret`,
  ].join("\n");

  const { tokens, outline, foldRanges } = analyzeXasm(src);
  assertStrictlySorted(tokens);

  assert.equal(outline.length, 4);
  assert.equal(outline[0].name, ".memory");
  assert.equal(outline[0].kind, "directive");
  assert.equal(outline[1].name, ".stack");
  assert.equal(outline[1].kind, "directive");

  const dataSection = outline[2];
  assert.equal(dataSection.name, ".data");
  assert.equal(dataSection.kind, "section");
  assert.deepEqual(
    dataSection.children.map((c) => [c.name, c.kind]),
    [
      ["prefix", "data"],
      ["nl", "data"],
    ]
  );

  const codeSection = outline[3];
  assert.equal(codeSection.name, ".code");
  assert.equal(codeSection.kind, "section");
  assert.deepEqual(
    codeSection.children.map((c) => [c.name, c.kind]),
    [
      [".entry", "directive"],
      ["main", "function"],
      ["fact", "function"],
      ["recurse", "label"],
    ]
  );

  // Folding ranges include sections and multi-line labels
  assert.ok(foldRanges.some((r) => r.start === 4 && r.end === 7));
  assert.ok(foldRanges.some((r) => r.start === 8 && r.end === 28));
  assert.ok(foldRanges.some((r) => r.start === 10 && r.end === 17));

  // Two-pass semantic checks
  assert.equal(findToken(tokens, src, "prefix", 11)?.type, "variable");
  assert.deepEqual(findToken(tokens, src, "prefix", 11)?.modifiers, ["readonly"]);

  assert.equal(findToken(tokens, src, "fact", 14)?.type, "function");
  assert.equal(findToken(tokens, src, "recurse", 22)?.type, "property");
  assert.equal(findToken(tokens, src, "fact", 18)?.type, "function");
  assert.equal(findToken(tokens, src, "recurse", 26)?.type, "property");
  assert.equal(findToken(tokens, src, "main", 10)?.type, "function");
  assert.ok(findToken(tokens, src, "main", 10)?.modifiers.includes("static"));
});

test("analyzeXasm wraps instructions without explicit section in implicit .code", () => {
  const src = ["main:", "  push 1", "  halt"].join("\n");
  const { outline } = analyzeXasm(src);
  assert.equal(outline.length, 1);
  assert.equal(outline[0].name, ".code");
  assert.equal(outline[0].children[0].name, "main");
});

test("parseDiagnostics handles Windows Xap paths, warnings, and XASM errors", () => {
  const sample = [
    String.raw`warning: C:\Users\speed\proj\main.xap:4:1: function ` + "`old_fn` is deprecated",
    String.raw`error: C:\Users\speed\proj\lib\ini.xap:18:12: undefined variable ` + "`missing`",
    `error: 9:3: expected ';'`,
    `error: line 14: unknown instruction \`bogus\``,
  ].join("\n");

  const diags = parseDiagnostics(sample);
  assert.equal(diags.length, 4);

  assert.deepEqual(diags[0], {
    severity: "warning",
    file: String.raw`C:\Users\speed\proj\main.xap`,
    line: 4,
    col: 1,
    message: "function `old_fn` is deprecated",
  });
  assert.deepEqual(diags[1], {
    severity: "error",
    file: String.raw`C:\Users\speed\proj\lib\ini.xap`,
    line: 18,
    col: 12,
    message: "undefined variable `missing`",
  });
  assert.deepEqual(diags[2], {
    severity: "error",
    line: 9,
    col: 3,
    message: "expected ';'",
  });
  assert.deepEqual(diags[3], {
    severity: "error",
    line: 14,
    message: "unknown instruction `bogus`",
  });
});

test("hoverDocs covers every Xap built-in/macro and every XASM instruction/directive", () => {
  for (const name of STANDALONE_BUILTINS) {
    assert.ok(XAP_BUILTIN_DOCS[name]?.length, `missing Xap doc for ${name}`);
  }
  for (const [ns, members] of Object.entries(NS_BUILTINS)) {
    assert.ok(XAP_NAMESPACE_DOCS[ns]?.length, `missing Xap namespace doc for ${ns}`);
    for (const member of members) {
      const full = `${ns}.${member}`;
      assert.ok(XAP_BUILTIN_DOCS[full]?.length, `missing Xap doc for ${full}`);
    }
  }
  for (const macro of BUILTIN_MACROS) {
    assert.ok(XAP_MACRO_DOCS[macro]?.length, `missing Xap macro doc for ${macro}`);
  }

  for (const dir of [".data", ".code", ".entry", ".memory", ".stack"]) {
    assert.ok(XASM_DIRECTIVE_DOCS[dir]?.length, `missing XASM directive doc for ${dir}`);
  }
  assert.equal(XASM_MNEMONICS.size, 51);
  for (const op of XASM_MNEMONICS) {
    assert.ok(XASM_INSTRUCTION_DOCS[op]?.length, `missing XASM doc for ${op}`);
  }
});

test("getXapHover resolves namespaced built-ins, standalone built-ins, macros, and skips strings/comments", () => {
  const line = '    let blk = gc.alloc(max(8, 4)); // println("gc.free")';
  const onNs = getXapHover(line, line.indexOf("gc"));
  assert.ok(onNs?.markdown.includes("gc.alloc(size)"));
  assert.equal(line.slice(onNs!.start, onNs!.end), "gc.alloc");

  const onDot = getXapHover(line, line.indexOf(".alloc"));
  assert.ok(onDot?.markdown.includes("gc.alloc(size)"));

  const onMember = getXapHover(line, line.indexOf("alloc"));
  assert.ok(onMember?.markdown.includes("gc.alloc(size)"));

  const onMax = getXapHover(line, line.indexOf("max"));
  assert.ok(onMax?.markdown.includes("max(a, b)"));

  assert.equal(getXapHover(line, line.indexOf("println")), undefined);
  assert.equal(getXapHover('let s = "gc.alloc";', 10), undefined);

  const macroLine = "#[const(LIMIT, 4)]";
  const onMacro = getXapHover(macroLine, 3);
  assert.ok(onMacro?.markdown.includes("#[const(NAME, expr)]"));
});

test("getXasmHover resolves case-insensitive opcodes, directives, and ignores labels/operands/comments", () => {
  const dirLine = "  .entry main ; comment";
  assert.ok(getXasmHover(dirLine, 3)?.markdown.includes(".entry <label>"));
  assert.equal(getXasmHover(dirLine, dirLine.indexOf("comment")), undefined);

  const callLine = "loop: CALL halt 1 ; jmp add";
  assert.equal(getXasmHover(callLine, 1), undefined);
  const onCall = getXasmHover(callLine, callLine.indexOf("CALL") + 1);
  assert.ok(onCall?.markdown.includes("call <label> <argc>"));
  assert.ok(onCall?.markdown.includes("17"));
  assert.equal(getXasmHover(callLine, callLine.indexOf("halt") + 1), undefined);
  assert.equal(getXasmHover(callLine, callLine.indexOf("jmp") + 1), undefined);

  const dataLine = 'msg: "push 1 halt"';
  assert.equal(getXasmHover(dataLine, dataLine.indexOf("push")), undefined);
});

test("getXapCompletions suggests builtins, macros, file functions, included symbols, and skips strings/comments", () => {
  const doc = [
    `#[const(MAX_LEN, 64)]`,
    `let g_flag = 1;`,
    `fn helper(a, b) { return a + b; }`,
    `fn main() {`,
    `    gc.`,
    `    let x = `,
    `    // println(`,
    `    let s = "gc.`,
    `}`,
    `#[`,
  ].join("\n");

  const gcItems = getXapCompletions(doc, 4, "    gc.".length);
  assert.equal(gcItems.length, NS_BUILTINS.gc.size);
  const allocItem = gcItems.find((i) => i.label === "alloc");
  assert.equal(allocItem?.insertText, "alloc(${1:size})");
  assert.ok(allocItem?.documentation?.includes("gc.alloc(size)"));

  const includedOutline = analyzeXap(`fn ext_fn(cfg) { return cfg; }`).outline;
  const generalItems = getXapCompletions(doc, 5, "    let x = ".length, includedOutline);
  const labels = new Set(generalItems.map((i) => i.label));
  for (const b of STANDALONE_BUILTINS) {
    assert.ok(labels.has(b), `missing standalone builtin ${b}`);
  }
  for (const ns of Object.keys(NS_BUILTINS)) {
    assert.ok(labels.has(ns), `missing namespace ${ns}`);
  }
  assert.equal(
    generalItems.find((i) => i.label === "helper")?.insertText,
    "helper(${1:a}, ${2:b})"
  );
  assert.equal(
    generalItems.find((i) => i.label === "ext_fn")?.insertText,
    "ext_fn(${1:cfg})"
  );
  assert.ok(labels.has("MAX_LEN"));
  assert.ok(labels.has("g_flag"));

  const macroItems = getXapCompletions(doc, 9, "#[".length);
  assert.equal(macroItems.length, BUILTIN_MACROS.size);
  assert.ok(macroItems.find((i) => i.label === "include")?.documentation);

  assert.deepEqual(getXapCompletions(doc, 6, "    // println(".length), []);
  assert.deepEqual(getXapCompletions(doc, 7, '    let s = "gc.'.length), []);
});

test("getXasmCompletions suggests headers, instructions, and context-aware labels", () => {
  const doc = [
    `.data`,
    `msg: "hi"`,
    `.code`,
    `.entry `,
    `main:`,
    `    pushs `,
    `    call `,
    `    `,
    `  .da`,
    `    ; halt`,
  ].join("\n");

  const headerDot = getXasmCompletions(doc, 8, "  .da".length);
  assert.equal(headerDot.length, 5);
  assert.deepEqual(
    headerDot.map((h) => h.label),
    [".data", ".code", ".entry", ".memory", ".stack"]
  );
  assert.equal(headerDot[0].replaceStart, 2);

  const stmtStart = getXasmCompletions(doc, 7, 4);
  const stmtLabels = new Set(stmtStart.map((i) => i.label));
  for (const op of XASM_MNEMONICS) {
    assert.ok(stmtLabels.has(op), `missing instruction ${op}`);
  }
  for (const hdr of [".data", ".code", ".entry", ".memory", ".stack"]) {
    assert.ok(stmtLabels.has(hdr), `missing header ${hdr}`);
  }

  const entryArgs = getXasmCompletions(doc, 3, ".entry ".length);
  assert.deepEqual(entryArgs.map((i) => i.label), ["main"]);

  const callArgs = getXasmCompletions(doc, 6, "    call ".length);
  assert.deepEqual(callArgs.map((i) => i.label), ["main"]);

  const pushsArgs = getXasmCompletions(doc, 5, "    pushs ".length);
  assert.deepEqual(pushsArgs.map((i) => i.label), ["msg"]);

  assert.deepEqual(getXasmCompletions(doc, 9, "    ; halt".length), []);
});
