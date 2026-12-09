import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import {
  CompletionKind,
  CompletionSpec,
  getXapCompletions,
  getXasmCompletions,
} from "./completions";
import { getXapHover, getXasmHover } from "./hoverDocs";
import {
  OutlineKind,
  OutlineNode,
  SemanticTokenItem,
  TOKEN_MODIFIERS,
  TOKEN_TYPES,
} from "./tokens";
import { analyzeXap } from "./xapAnalyzer";
import { analyzeXasm } from "./xasmAnalyzer";

export const XAP_SEMANTIC_LEGEND = new vscode.SemanticTokensLegend(
  [...TOKEN_TYPES],
  [...TOKEN_MODIFIERS]
);

function buildSemanticTokens(items: SemanticTokenItem[]): vscode.SemanticTokens {
  const builder = new vscode.SemanticTokensBuilder(XAP_SEMANTIC_LEGEND);
  for (const item of items) {
    builder.push(
      new vscode.Range(item.line, item.char, item.line, item.char + item.length),
      item.type,
      item.modifiers
    );
  }
  return builder.build();
}

function mapSymbolKind(kind: OutlineKind): vscode.SymbolKind {
  switch (kind) {
    case "section":
      return vscode.SymbolKind.Namespace;
    case "directive":
      return vscode.SymbolKind.Property;
    case "data":
      return vscode.SymbolKind.String;
    case "function":
      return vscode.SymbolKind.Function;
    case "label":
      return vscode.SymbolKind.Key;
    case "constant":
      return vscode.SymbolKind.Constant;
    case "variable":
      return vscode.SymbolKind.Variable;
  }
}

function toDocumentSymbol(node: OutlineNode): vscode.DocumentSymbol {
  const range = new vscode.Range(
    node.startLine,
    node.startChar,
    node.endLine,
    node.endChar
  );
  const selStartLine = node.selStartLine;
  const selStartChar = node.selStartChar;
  const selEndLine = node.selEndLine;
  const selEndChar = Math.max(
    selStartChar,
    node.selEndChar
  );
  let selectionRange = new vscode.Range(
    selStartLine,
    selStartChar,
    selEndLine,
    selEndChar
  );
  if (!range.contains(selectionRange)) {
    selectionRange = range;
  }
  const sym = new vscode.DocumentSymbol(
    node.name,
    node.detail,
    mapSymbolKind(node.kind),
    range,
    selectionRange
  );
  sym.children = node.children.map(toDocumentSymbol);
  return sym;
}

export class XapSemanticTokensProvider
  implements vscode.DocumentSemanticTokensProvider
{
  provideDocumentSemanticTokens(
    document: vscode.TextDocument
  ): vscode.SemanticTokens {
    const { tokens } = analyzeXap(document.getText());
    return buildSemanticTokens(tokens);
  }
}

export class XasmSemanticTokensProvider
  implements vscode.DocumentSemanticTokensProvider
{
  provideDocumentSemanticTokens(
    document: vscode.TextDocument
  ): vscode.SemanticTokens {
    const { tokens } = analyzeXasm(document.getText());
    return buildSemanticTokens(tokens);
  }
}

export class XapDocumentSymbolProvider implements vscode.DocumentSymbolProvider {
  provideDocumentSymbols(
    document: vscode.TextDocument
  ): vscode.DocumentSymbol[] {
    const { outline } = analyzeXap(document.getText());
    return outline.map(toDocumentSymbol);
  }
}

export class XasmDocumentSymbolProvider
  implements vscode.DocumentSymbolProvider
{
  provideDocumentSymbols(
    document: vscode.TextDocument
  ): vscode.DocumentSymbol[] {
    const { outline } = analyzeXasm(document.getText());
    return outline.map(toDocumentSymbol);
  }
}

export class XasmFoldingRangeProvider implements vscode.FoldingRangeProvider {
  provideFoldingRanges(document: vscode.TextDocument): vscode.FoldingRange[] {
    const { foldRanges } = analyzeXasm(document.getText());
    return foldRanges.map(
      (r) =>
        new vscode.FoldingRange(r.start, r.end, vscode.FoldingRangeKind.Region)
    );
  }
}

export class XapHoverProvider implements vscode.HoverProvider {
  provideHover(
    document: vscode.TextDocument,
    position: vscode.Position
  ): vscode.Hover | undefined {
    const lineText = document.lineAt(position.line).text;
    const hit = getXapHover(lineText, position.character);
    if (!hit) {
      return undefined;
    }
    return new vscode.Hover(
      new vscode.MarkdownString(hit.markdown),
      new vscode.Range(position.line, hit.start, position.line, hit.end)
    );
  }
}

export class XasmHoverProvider implements vscode.HoverProvider {
  provideHover(
    document: vscode.TextDocument,
    position: vscode.Position
  ): vscode.Hover | undefined {
    const lineText = document.lineAt(position.line).text;
    const hit = getXasmHover(lineText, position.character);
    if (!hit) {
      return undefined;
    }
    return new vscode.Hover(
      new vscode.MarkdownString(hit.markdown),
      new vscode.Range(position.line, hit.start, position.line, hit.end)
    );
  }
}

function mapCompletionKind(kind: CompletionKind): vscode.CompletionItemKind {
  switch (kind) {
    case "function":
      return vscode.CompletionItemKind.Function;
    case "module":
      return vscode.CompletionItemKind.Module;
    case "keyword":
      return vscode.CompletionItemKind.Keyword;
    case "constant":
      return vscode.CompletionItemKind.Constant;
    case "variable":
      return vscode.CompletionItemKind.Variable;
    case "property":
      return vscode.CompletionItemKind.Property;
    case "reference":
      return vscode.CompletionItemKind.Reference;
  }
}

function toVscodeCompletionItem(
  spec: CompletionSpec,
  line: number
): vscode.CompletionItem {
  const item = new vscode.CompletionItem(
    spec.label,
    mapCompletionKind(spec.kind)
  );
  if (spec.detail) {
    item.detail = spec.detail;
  }
  if (spec.documentation) {
    item.documentation = new vscode.MarkdownString(spec.documentation);
  }
  if (spec.insertText !== undefined) {
    item.insertText = spec.isSnippet
      ? new vscode.SnippetString(spec.insertText)
      : spec.insertText;
  }
  if (spec.replaceStart !== undefined && spec.replaceEnd !== undefined) {
    item.range = new vscode.Range(line, spec.replaceStart, line, spec.replaceEnd);
  }
  return item;
}

const INCLUDE_RE = /^\s*#\[include\("([^"]+)"\)\]/gm;

export function collectIncludedXapOutline(
  docPath: string,
  docText: string,
  visited = new Set<string>(),
  depth = 0
): OutlineNode[] {
  if (depth >= 4) {
    return [];
  }
  const absDoc = path.normalize(docPath);
  visited.add(absDoc);

  const dir = path.dirname(absDoc);
  const collected: OutlineNode[] = [];
  INCLUDE_RE.lastIndex = 0;

  let m: RegExpExecArray | null;
  while ((m = INCLUDE_RE.exec(docText)) !== null) {
    const incPath = path.resolve(dir, m[1]);
    if (visited.has(incPath) || !fs.existsSync(incPath)) {
      continue;
    }
    try {
      const incText = fs.readFileSync(incPath, "utf8");
      const { outline } = analyzeXap(incText);
      collected.push(...outline);
      collected.push(
        ...collectIncludedXapOutline(incPath, incText, visited, depth + 1)
      );
    } catch {
      // Ignore unreadable include files during completion
    }
  }

  return collected;
}

export class XapCompletionProvider implements vscode.CompletionItemProvider {
  provideCompletionItems(
    document: vscode.TextDocument,
    position: vscode.Position
  ): vscode.CompletionItem[] {
    const text = document.getText();
    const extraOutline =
      document.uri.scheme === "file"
        ? collectIncludedXapOutline(document.uri.fsPath, text)
        : [];
    return getXapCompletions(
      text,
      position.line,
      position.character,
      extraOutline
    ).map((spec) => toVscodeCompletionItem(spec, position.line));
  }
}

export class XasmCompletionProvider implements vscode.CompletionItemProvider {
  provideCompletionItems(
    document: vscode.TextDocument,
    position: vscode.Position
  ): vscode.CompletionItem[] {
    return getXasmCompletions(
      document.getText(),
      position.line,
      position.character
    ).map((spec) => toVscodeCompletionItem(spec, position.line));
  }
}
