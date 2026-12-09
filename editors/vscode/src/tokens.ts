export const TOKEN_TYPES = [
  "namespace",
  "function",
  "parameter",
  "variable",
  "property",
  "macro",
  "keyword",
  "comment",
  "string",
  "number",
  "operator",
] as const;

export type TokenType = (typeof TOKEN_TYPES)[number];

export const TOKEN_MODIFIERS = [
  "declaration",
  "definition",
  "readonly",
  "static",
  "deprecated",
  "defaultLibrary",
  "modification",
] as const;

export type TokenModifier = (typeof TOKEN_MODIFIERS)[number];

export interface SemanticTokenItem {
  line: number;
  char: number;
  length: number;
  type: TokenType;
  modifiers: TokenModifier[];
}

export type OutlineKind =
  | "section"
  | "directive"
  | "data"
  | "function"
  | "label"
  | "constant"
  | "variable";

export interface OutlineNode {
  name: string;
  detail: string;
  kind: OutlineKind;
  startLine: number;
  startChar: number;
  endLine: number;
  endChar: number;
  selStartLine: number;
  selStartChar: number;
  selEndLine: number;
  selEndChar: number;
  children: OutlineNode[];
}

export interface FoldRange {
  start: number;
  end: number;
}

export function sortSemanticTokens(items: SemanticTokenItem[]): SemanticTokenItem[] {
  return items
    .filter((t) => t.length > 0 && t.line >= 0 && t.char >= 0)
    .sort((a, b) => (a.line !== b.line ? a.line - b.line : a.char - b.char));
}
