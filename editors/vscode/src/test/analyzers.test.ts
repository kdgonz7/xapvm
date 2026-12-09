import assert from "node:assert/strict";
import test from "node:test";
import { parseDiagnostics } from "../diagnosticParser";
import { SemanticTokenItem } from "../tokens";
import { analyzeXap } from "../xapAnalyzer";
import { analyzeXasm } from "../xasmAnalyzer";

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
