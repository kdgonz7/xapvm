import {
  OutlineNode,
  SemanticTokenItem,
  TokenModifier,
  sortSemanticTokens,
} from "./tokens";

export const XAP_KEYWORDS = new Set([
  "fn",
  "let",
  "if",
  "else",
  "while",
  "return",
  "true",
  "false",
]);

export const BUILTIN_MACROS = new Set([
  "include",
  "const",
  "entry",
  "target",
  "memory",
  "stack",
  "feature",
  "trace",
  "deprecated",
]);

export const STANDALONE_BUILTINS = new Set([
  "print",
  "println",
  "assert",
  "max",
  "min",
]);

export const NS_BUILTINS: Record<string, Set<string>> = {
  gc: new Set([
    "alloc",
    "free",
    "read",
    "write",
    "read8",
    "write8",
    "len",
    "collect",
    "live",
    "str",
    "print",
    "prints",
  ]),
  fs: new Set(["read", "write"]),
  thread: new Set(["spawn", "join", "yield"]),
  mutex: new Set(["new", "lock", "unlock"]),
};

type RawKind =
  | "comment"
  | "string"
  | "int"
  | "keyword"
  | "ident"
  | "macroStart"
  | "rbracket"
  | "lparen"
  | "rparen"
  | "lbrace"
  | "rbrace"
  | "comma"
  | "dot"
  | "semi"
  | "eq"
  | "op";

interface RawToken {
  kind: RawKind;
  text: string;
  line: number;
  char: number;
  length: number;
}

interface FnDeclInfo {
  name: string;
  nameTokIdx: number;
  params: string[];
  deprecated: boolean;
  startLine: number;
  startChar: number;
  endLine: number;
  endChar: number;
  selEndLine: number;
  selEndChar: number;
}

export interface XapAnalysis {
  tokens: SemanticTokenItem[];
  outline: OutlineNode[];
}

function isIdentStart(ch: string): boolean {
  return (ch >= "a" && ch <= "z") || (ch >= "A" && ch <= "Z") || ch === "_";
}

function isIdentPart(ch: string): boolean {
  return isIdentStart(ch) || (ch >= "0" && ch <= "9");
}

function isDigit(ch: string): boolean {
  return ch >= "0" && ch <= "9";
}

function lexXap(text: string): RawToken[] {
  const tokens: RawToken[] = [];
  const lines = text.split(/\r?\n/);

  for (let lineIdx = 0; lineIdx < lines.length; lineIdx++) {
    const lineStr = lines[lineIdx];
    const n = lineStr.length;
    let i = 0;

    while (i < n) {
      const ch = lineStr[i];
      if (ch === " " || ch === "\t") {
        i++;
        continue;
      }

      if (ch === "/" && lineStr[i + 1] === "/") {
        tokens.push({
          kind: "comment",
          text: lineStr.slice(i),
          line: lineIdx,
          char: i,
          length: n - i,
        });
        break;
      }

      if (ch === '"') {
        const start = i;
        i++;
        let escaped = false;
        while (i < n) {
          const c = lineStr[i];
          if (escaped) {
            escaped = false;
          } else if (c === "\\") {
            escaped = true;
          } else if (c === '"') {
            i++;
            break;
          }
          i++;
        }
        tokens.push({
          kind: "string",
          text: lineStr.slice(start, i),
          line: lineIdx,
          char: start,
          length: i - start,
        });
        continue;
      }

      if (isDigit(ch)) {
        const start = i;
        while (i < n && (isDigit(lineStr[i]) || lineStr[i] === "_")) {
          i++;
        }
        tokens.push({
          kind: "int",
          text: lineStr.slice(start, i),
          line: lineIdx,
          char: start,
          length: i - start,
        });
        continue;
      }

      if (isIdentStart(ch)) {
        const start = i;
        while (i < n && isIdentPart(lineStr[i])) {
          i++;
        }
        const word = lineStr.slice(start, i);
        tokens.push({
          kind: XAP_KEYWORDS.has(word) ? "keyword" : "ident",
          text: word,
          line: lineIdx,
          char: start,
          length: word.length,
        });
        continue;
      }

      if (ch === "#" && lineStr[i + 1] === "[") {
        tokens.push({
          kind: "macroStart",
          text: "#[",
          line: lineIdx,
          char: i,
          length: 2,
        });
        i += 2;
        continue;
      }

      const two = lineStr.slice(i, i + 2);
      if (
        two === "==" ||
        two === "!=" ||
        two === "<=" ||
        two === ">=" ||
        two === "&&" ||
        two === "||"
      ) {
        tokens.push({
          kind: "op",
          text: two,
          line: lineIdx,
          char: i,
          length: 2,
        });
        i += 2;
        continue;
      }

      let kind: RawKind = "op";
      switch (ch) {
        case "]":
          kind = "rbracket";
          break;
        case "(":
          kind = "lparen";
          break;
        case ")":
          kind = "rparen";
          break;
        case "{":
          kind = "lbrace";
          break;
        case "}":
          kind = "rbrace";
          break;
        case ",":
          kind = "comma";
          break;
        case ".":
          kind = "dot";
          break;
        case ";":
          kind = "semi";
          break;
        case "=":
          kind = "eq";
          break;
        default:
          kind = "op";
          break;
      }

      if (
        kind !== "op" ||
        ch === "<" ||
        ch === ">" ||
        ch === "+" ||
        ch === "-" ||
        ch === "*" ||
        ch === "/" ||
        ch === "%" ||
        ch === "!"
      ) {
        tokens.push({
          kind,
          text: ch,
          line: lineIdx,
          char: i,
          length: 1,
        });
      }
      i++;
    }
  }

  return tokens;
}

function nextCodeIndex(tokens: RawToken[], idx: number): number {
  let i = idx;
  while (i < tokens.length && tokens[i].kind === "comment") {
    i++;
  }
  return i;
}

function findMatchingDelim(
  tokens: RawToken[],
  openIdx: number,
  openKind: RawKind,
  closeKind: RawKind
): number {
  let depth = 0;
  for (let i = openIdx; i < tokens.length; i++) {
    if (tokens[i].kind === openKind) {
      depth++;
    } else if (tokens[i].kind === closeKind) {
      depth--;
      if (depth === 0) {
        return i;
      }
    }
  }
  return tokens.length - 1;
}

function isLocalScopeActive(scopes: Set<string>[], name: string): boolean {
  for (let i = scopes.length - 1; i >= 0; i--) {
    if (scopes[i].has(name)) {
      return true;
    }
  }
  return false;
}

export function analyzeXap(text: string): XapAnalysis {
  const rawTokens = lexXap(text);
  const codeIndices: number[] = [];
  for (let i = 0; i < rawTokens.length; i++) {
    if (rawTokens[i].kind !== "comment") {
      codeIndices.push(i);
    }
  }

  const consts = new Set<string>();
  const globals = new Set<string>();
  const functions = new Map<string, FnDeclInfo>();
  const outline: OutlineNode[] = [];
  const constDeclTokIndices = new Set<number>();

  // Pass 1: collect top-level macros (#[const]), top-level globals (let), and fn declarations.
  let braceDepth = 0;
  let pendingDeprecated = false;

  for (let ci = 0; ci < codeIndices.length; ci++) {
    const ti = codeIndices[ci];
    const tok = rawTokens[ti];

    if (tok.kind === "lbrace") {
      braceDepth++;
      pendingDeprecated = false;
      continue;
    }
    if (tok.kind === "rbrace") {
      braceDepth = Math.max(0, braceDepth - 1);
      continue;
    }

    if (braceDepth !== 0) {
      continue;
    }

    if (tok.kind === "macroStart") {
      const endMacroTi = findMatchingDelim(rawTokens, ti, "macroStart", "rbracket");
      const nameTi = nextCodeIndex(rawTokens, ti + 1);
      if (nameTi < rawTokens.length && rawTokens[nameTi].kind === "ident") {
        const macroName = rawTokens[nameTi].text;
        if (macroName === "deprecated") {
          pendingDeprecated = true;
        } else if (macroName === "const") {
          const lpTi = nextCodeIndex(rawTokens, nameTi + 1);
          const constIdentTi =
            lpTi < rawTokens.length && rawTokens[lpTi].kind === "lparen"
              ? nextCodeIndex(rawTokens, lpTi + 1)
              : -1;
          if (constIdentTi >= 0 && rawTokens[constIdentTi]?.kind === "ident") {
            const nameTok = rawTokens[constIdentTi];
            consts.add(nameTok.text);
            constDeclTokIndices.add(constIdentTi);
            const endTok = rawTokens[endMacroTi] ?? nameTok;
            outline.push({
              name: nameTok.text,
              detail: "const",
              kind: "constant",
              startLine: tok.line,
              startChar: tok.char,
              endLine: endTok.line,
              endChar: endTok.char + endTok.length,
              selStartLine: nameTok.line,
              selStartChar: nameTok.char,
              selEndLine: nameTok.line,
              selEndChar: nameTok.char + nameTok.length,
              children: [],
            });
          }
        }
      }
      while (ci < codeIndices.length && codeIndices[ci] < endMacroTi) {
        ci++;
      }
      continue;
    }

    if (tok.kind === "keyword" && tok.text === "let") {
      pendingDeprecated = false;
      const nameTi = nextCodeIndex(rawTokens, ti + 1);
      if (nameTi < rawTokens.length && rawTokens[nameTi].kind === "ident") {
        const nameTok = rawTokens[nameTi];
        globals.add(nameTok.text);
        let semiTi = nameTi;
        while (semiTi < rawTokens.length && rawTokens[semiTi].kind !== "semi") {
          semiTi++;
        }
        const endTok = rawTokens[Math.min(semiTi, rawTokens.length - 1)];
        outline.push({
          name: nameTok.text,
          detail: "global",
          kind: "variable",
          startLine: tok.line,
          startChar: tok.char,
          endLine: endTok.line,
          endChar: endTok.char + endTok.length,
          selStartLine: nameTok.line,
          selStartChar: nameTok.char,
          selEndLine: nameTok.line,
          selEndChar: nameTok.char + nameTok.length,
          children: [],
        });
      }
      continue;
    }

    if (tok.kind === "keyword" && tok.text === "fn") {
      const nameTi = nextCodeIndex(rawTokens, ti + 1);
      if (nameTi < rawTokens.length && rawTokens[nameTi].kind === "ident") {
        const nameTok = rawTokens[nameTi];
        const params: string[] = [];
        const lpTi = nextCodeIndex(rawTokens, nameTi + 1);
        let afterParamsTi = nameTi + 1;
        if (lpTi < rawTokens.length && rawTokens[lpTi].kind === "lparen") {
          const rpTi = findMatchingDelim(rawTokens, lpTi, "lparen", "rparen");
          for (let p = lpTi + 1; p < rpTi; p++) {
            if (rawTokens[p].kind === "ident") {
              params.push(rawTokens[p].text);
            }
          }
          afterParamsTi = rpTi + 1;
        }
        const bodyOpenTi = nextCodeIndex(rawTokens, afterParamsTi);
        const bodyCloseTi =
          bodyOpenTi < rawTokens.length && rawTokens[bodyOpenTi].kind === "lbrace"
            ? findMatchingDelim(rawTokens, bodyOpenTi, "lbrace", "rbrace")
            : Math.min(afterParamsTi, rawTokens.length - 1);
        const endTok = rawTokens[bodyCloseTi] ?? nameTok;

        const info: FnDeclInfo = {
          name: nameTok.text,
          nameTokIdx: nameTi,
          params,
          deprecated: pendingDeprecated,
          startLine: tok.line,
          startChar: tok.char,
          endLine: endTok.line,
          endChar: endTok.char + endTok.length,
          selEndLine: nameTok.line,
          selEndChar: nameTok.char + nameTok.length,
        };
        functions.set(nameTok.text, info);
        outline.push({
          name: nameTok.text,
          detail: `(${params.join(", ")})`,
          kind: "function",
          startLine: tok.line,
          startChar: tok.char,
          endLine: endTok.line,
          endChar: endTok.char + endTok.length,
          selStartLine: nameTok.line,
          selStartChar: nameTok.char,
          selEndLine: nameTok.line,
          selEndChar: nameTok.char + nameTok.length,
          children: [],
        });
      }
      pendingDeprecated = false;
    }
  }

  // Pass 2: emit semantic tokens with lexical scope tracking.
  const semantic: SemanticTokenItem[] = [];
  const scopes: Set<string>[] = [];
  let currentFn: FnDeclInfo | null = null;
  let inFnSignature = false;
  let expectingFnName = false;
  let expectingLocalDecl = false;
  let inMacroName = false;
  let macroDepth = 0;

  for (let i = 0; i < rawTokens.length; i++) {
    const tok = rawTokens[i];

    switch (tok.kind) {
      case "comment":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "comment",
          modifiers: [],
        });
        continue;
      case "string":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "string",
          modifiers: [],
        });
        continue;
      case "int":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "number",
          modifiers: [],
        });
        continue;
      case "keyword":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "keyword",
          modifiers: [],
        });
        if (tok.text === "fn" && scopes.length === 0) {
          expectingFnName = true;
        } else if (tok.text === "let") {
          expectingLocalDecl = true;
        }
        continue;
      case "op":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "operator",
          modifiers: [],
        });
        continue;
      case "eq":
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "operator",
          modifiers: [],
        });
        continue;
      case "macroStart":
        macroDepth++;
        inMacroName = true;
        continue;
      case "rbracket":
        macroDepth = Math.max(0, macroDepth - 1);
        inMacroName = false;
        continue;
      case "lparen":
        if (currentFn && inFnSignature) {
          scopes.push(new Set(currentFn.params));
        }
        continue;
      case "rparen":
        if (inFnSignature) {
          inFnSignature = false;
        }
        continue;
      case "lbrace":
        if (currentFn && scopes.length > 0) {
          scopes.push(new Set());
        }
        continue;
      case "rbrace":
        if (scopes.length > 0) {
          scopes.pop();
          if (scopes.length <= 1 && currentFn) {
            if (scopes.length === 1) {
              scopes.pop();
            }
            currentFn = null;
          }
        }
        continue;
      case "comma":
      case "dot":
      case "semi":
        continue;
      case "ident":
        break;
    }

    const prevIdx = (() => {
      let p = i - 1;
      while (p >= 0 && rawTokens[p].kind === "comment") {
        p--;
      }
      return p;
    })();
    const nextIdx = nextCodeIndex(rawTokens, i + 1);
    const prevTok = prevIdx >= 0 ? rawTokens[prevIdx] : undefined;
    const nextTok = nextIdx < rawTokens.length ? rawTokens[nextIdx] : undefined;

    if (inMacroName) {
      inMacroName = false;
      const modifiers: TokenModifier[] = BUILTIN_MACROS.has(tok.text)
        ? ["defaultLibrary"]
        : [];
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "macro",
        modifiers,
      });
      continue;
    }

    if (macroDepth > 0 && constDeclTokIndices.has(i)) {
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "variable",
        modifiers: ["declaration", "readonly", "static"],
      });
      continue;
    }

    if (expectingFnName) {
      expectingFnName = false;
      const fnInfo = functions.get(tok.text) ?? null;
      currentFn = fnInfo;
      inFnSignature = true;
      const modifiers: TokenModifier[] = ["declaration"];
      if (fnInfo?.deprecated) {
        modifiers.push("deprecated");
      }
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "function",
        modifiers,
      });
      continue;
    }

    if (inFnSignature) {
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "parameter",
        modifiers: ["declaration"],
      });
      continue;
    }

    if (expectingLocalDecl) {
      expectingLocalDecl = false;
      if (scopes.length > 0) {
        scopes[scopes.length - 1].add(tok.text);
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "variable",
          modifiers: ["declaration"],
        });
      } else {
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "variable",
          modifiers: ["declaration", "static"],
        });
      }
      continue;
    }

    // Namespaced built-ins (`gc.alloc`, `fs.read`, `thread.spawn`, `mutex.lock`).
    if (nextTok?.kind === "dot" && NS_BUILTINS[tok.text]) {
      const afterDotIdx = nextCodeIndex(rawTokens, nextIdx + 1);
      const memberTok = afterDotIdx < rawTokens.length ? rawTokens[afterDotIdx] : undefined;
      if (memberTok?.kind === "ident" && NS_BUILTINS[tok.text].has(memberTok.text)) {
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "namespace",
          modifiers: ["defaultLibrary"],
        });
        continue;
      }
    }
    if (prevTok?.kind === "dot") {
      let nsIdx = prevIdx - 1;
      while (nsIdx >= 0 && rawTokens[nsIdx].kind === "comment") {
        nsIdx--;
      }
      const nsTok = nsIdx >= 0 ? rawTokens[nsIdx] : undefined;
      if (nsTok?.kind === "ident" && NS_BUILTINS[nsTok.text]?.has(tok.text)) {
        semantic.push({
          line: tok.line,
          char: tok.char,
          length: tok.length,
          type: "function",
          modifiers: ["defaultLibrary"],
        });
        continue;
      }
    }

    // Standalone built-in calls.
    if (STANDALONE_BUILTINS.has(tok.text) && nextTok?.kind === "lparen") {
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "function",
        modifiers: ["defaultLibrary"],
      });
      continue;
    }

    // Lexically shadowed locals & parameters take precedence over functions/globals/consts.
    if (isLocalScopeActive(scopes, tok.text)) {
      const isParam = currentFn?.params.includes(tok.text) ?? false;
      const modifiers: TokenModifier[] = nextTok?.kind === "eq" ? ["modification"] : [];
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: isParam ? "parameter" : "variable",
        modifiers,
      });
      continue;
    }

    // User-defined function references & calls (including inside #[entry(...)]).
    const fnRef = functions.get(tok.text);
    if (fnRef) {
      const modifiers: TokenModifier[] = fnRef.deprecated ? ["deprecated"] : [];
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "function",
        modifiers,
      });
      continue;
    }

    // Compile-time constants.
    if (consts.has(tok.text)) {
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "variable",
        modifiers: ["readonly", "static"],
      });
      continue;
    }

    // Global variables.
    if (globals.has(tok.text)) {
      const modifiers: TokenModifier[] = ["static"];
      if (nextTok?.kind === "eq") {
        modifiers.push("modification");
      }
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "variable",
        modifiers,
      });
      continue;
    }

    // Fallback: call to an unknown/external function still gets function styling.
    if (nextTok?.kind === "lparen") {
      semantic.push({
        line: tok.line,
        char: tok.char,
        length: tok.length,
        type: "function",
        modifiers: [],
      });
    }
  }

  return {
    tokens: sortSemanticTokens(semantic),
    outline,
  };
}
