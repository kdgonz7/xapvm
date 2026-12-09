import * as vscode from "vscode";
import { CompilerDiagnostics } from "./diagnostics";
import {
  XAP_SEMANTIC_LEGEND,
  XapCompletionProvider,
  XapDocumentSymbolProvider,
  XapHoverProvider,
  XapSemanticTokensProvider,
  XasmCompletionProvider,
  XasmDocumentSymbolProvider,
  XasmFoldingRangeProvider,
  XasmHoverProvider,
  XasmSemanticTokensProvider,
} from "./providers";

function isSupportedLanguage(languageId: string): boolean {
  return languageId === "xap" || languageId === "xasm";
}

export function activate(context: vscode.ExtensionContext): void {
  const diagnostics = new CompilerDiagnostics();

  context.subscriptions.push(
    diagnostics,
    vscode.languages.registerDocumentSemanticTokensProvider(
      { language: "xap" },
      new XapSemanticTokensProvider(),
      XAP_SEMANTIC_LEGEND
    ),
    vscode.languages.registerDocumentSemanticTokensProvider(
      { language: "xasm" },
      new XasmSemanticTokensProvider(),
      XAP_SEMANTIC_LEGEND
    ),
    vscode.languages.registerDocumentSymbolProvider(
      { language: "xap" },
      new XapDocumentSymbolProvider()
    ),
    vscode.languages.registerDocumentSymbolProvider(
      { language: "xasm" },
      new XasmDocumentSymbolProvider()
    ),
    vscode.languages.registerFoldingRangeProvider(
      { language: "xasm" },
      new XasmFoldingRangeProvider()
    ),
    vscode.languages.registerHoverProvider(
      { language: "xap" },
      new XapHoverProvider()
    ),
    vscode.languages.registerHoverProvider(
      { language: "xasm" },
      new XasmHoverProvider()
    ),
    vscode.languages.registerCompletionItemProvider(
      { language: "xap" },
      new XapCompletionProvider(),
      ".",
      "["
    ),
    vscode.languages.registerCompletionItemProvider(
      { language: "xasm" },
      new XasmCompletionProvider(),
      ".",
      " "
    ),
    vscode.commands.registerCommand("xap.checkFile", async () => {
      const doc = vscode.window.activeTextEditor?.document;
      if (!doc || !isSupportedLanguage(doc.languageId)) {
        return;
      }
      if (doc.isDirty) {
        await doc.save();
      }
      await diagnostics.checkDocument(doc);
    }),
    vscode.workspace.onDidOpenTextDocument((doc) => {
      if (!isSupportedLanguage(doc.languageId)) {
        return;
      }
      const cfg = vscode.workspace.getConfiguration("xap");
      if (cfg.get<boolean>("checkOnOpen", true)) {
        void diagnostics.checkDocument(doc);
      }
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (!isSupportedLanguage(doc.languageId)) {
        return;
      }
      const cfg = vscode.workspace.getConfiguration("xap");
      if (cfg.get<boolean>("checkOnSave", true)) {
        void diagnostics.checkDocument(doc);
      }
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      diagnostics.clearDocument(doc.uri);
    })
  );

  const cfg = vscode.workspace.getConfiguration("xap");
  if (cfg.get<boolean>("checkOnOpen", true)) {
    for (const doc of vscode.workspace.textDocuments) {
      if (isSupportedLanguage(doc.languageId)) {
        void diagnostics.checkDocument(doc);
      }
    }
  }
}

export function deactivate(): void {}
