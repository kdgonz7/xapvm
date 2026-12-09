import * as vscode from "vscode";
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
