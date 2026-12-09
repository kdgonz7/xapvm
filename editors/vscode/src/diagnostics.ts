import { execFile } from "node:child_process";
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import { ParsedDiagnostic, parseDiagnostics } from "./diagnosticParser";

interface CompilerInvocation {
  command: string;
  argsPrefix: string[];
  cwd?: string;
}

function findXapvmWorkspaceRoot(): string | undefined {
  for (const folder of vscode.workspace.workspaceFolders ?? []) {
    const cargoToml = path.join(folder.uri.fsPath, "Cargo.toml");
    if (fs.existsSync(cargoToml)) {
      try {
        const text = fs.readFileSync(cargoToml, "utf8");
        if (text.includes("xap-cli") || text.includes("xapvm")) {
          return folder.uri.fsPath;
        }
      } catch {
        // Ignore unreadable Cargo.toml
      }
    }
  }
  return undefined;
}

function resolveCompilerInvocation(doc: vscode.TextDocument): CompilerInvocation {
  const cfg = vscode.workspace.getConfiguration("xap");
  const configured = (cfg.get<string>("compilerPath") ?? "").trim();
  if (configured.length > 0) {
    return {
      command: configured,
      argsPrefix: [],
      cwd: path.dirname(doc.uri.fsPath),
    };
  }

  const exeName = process.platform === "win32" ? "xapvm.exe" : "xapvm";
  for (const folder of vscode.workspace.workspaceFolders ?? []) {
    const root = folder.uri.fsPath;
    for (const profile of ["debug", "release"]) {
      const candidate = path.join(root, "target", profile, exeName);
      if (fs.existsSync(candidate)) {
        return {
          command: candidate,
          argsPrefix: [],
          cwd: root,
        };
      }
    }
  }

  const cargoRoot = findXapvmWorkspaceRoot();
  if (cargoRoot) {
    return {
      command: "cargo",
      argsPrefix: ["run", "-q", "-p", "xap-cli", "--"],
      cwd: cargoRoot,
    };
  }

  return {
    command: exeName,
    argsPrefix: [],
    cwd: path.dirname(doc.uri.fsPath),
  };
}

function toVscodeRange(
  lineOneBased: number,
  colOneBased: number | undefined,
  targetDoc: vscode.TextDocument | undefined
): vscode.Range {
  const lineIdx = Math.max(0, lineOneBased - 1);
  if (targetDoc && lineIdx < targetDoc.lineCount) {
    const lineText = targetDoc.lineAt(lineIdx).text;
    if (colOneBased && colOneBased >= 1) {
      const startCol = Math.min(lineText.length, colOneBased - 1);
      let endCol = startCol;
      while (endCol < lineText.length && /[A-Za-z0-9_.]/.test(lineText[endCol])) {
        endCol++;
      }
      if (endCol === startCol) {
        endCol = Math.min(lineText.length, startCol + 1);
      }
      return new vscode.Range(lineIdx, startCol, lineIdx, endCol);
    }
    const firstNonSpace = lineText.search(/\S/);
    const start = firstNonSpace >= 0 ? firstNonSpace : 0;
    const end = Math.max(start + 1, lineText.length);
    return new vscode.Range(lineIdx, start, lineIdx, end);
  }

  const colIdx = Math.max(0, (colOneBased ?? 1) - 1);
  return new vscode.Range(lineIdx, colIdx, lineIdx, colIdx + 1);
}

function resolveDiagUri(
  diag: ParsedDiagnostic,
  sourceDoc: vscode.TextDocument
): vscode.Uri {
  if (!diag.file) {
    return sourceDoc.uri;
  }
  const resolved = path.isAbsolute(diag.file)
    ? path.normalize(diag.file)
    : path.resolve(path.dirname(sourceDoc.uri.fsPath), diag.file);
  if (fs.existsSync(resolved)) {
    return vscode.Uri.file(resolved);
  }
  return sourceDoc.uri;
}

export class CompilerDiagnostics implements vscode.Disposable {
  private readonly collection = vscode.languages.createDiagnosticCollection("xap");
  private readonly runSeq = new Map<string, number>();
  private readonly ownedTargets = new Map<string, string[]>();

  dispose(): void {
    this.collection.dispose();
  }

  clearDocument(uri: vscode.Uri): void {
    const key = uri.toString();
    this.collection.delete(uri);
    for (const target of this.ownedTargets.get(key) ?? []) {
      this.collection.delete(vscode.Uri.parse(target));
    }
    this.ownedTargets.delete(key);
  }

  async checkDocument(document: vscode.TextDocument): Promise<void> {
    if (
      document.uri.scheme !== "file" ||
      (document.languageId !== "xap" && document.languageId !== "xasm")
    ) {
      return;
    }

    const key = document.uri.toString();
    const seq = (this.runSeq.get(key) ?? 0) + 1;
    this.runSeq.set(key, seq);

    const inv = resolveCompilerInvocation(document);
    const args = [...inv.argsPrefix, "check", document.uri.fsPath];

    const stderr = await new Promise<string | null>((resolve) => {
      execFile(
        inv.command,
        args,
        { cwd: inv.cwd, timeout: 15000, maxBuffer: 1024 * 1024 },
        (err, _stdout, errOut) => {
          if (err && (err as NodeJS.ErrnoException).code === "ENOENT") {
            resolve(null);
            return;
          }
          resolve(errOut ?? "");
        }
      );
    });

    if (this.runSeq.get(key) !== seq) {
      return;
    }

    this.clearDocument(document.uri);

    if (stderr === null) {
      return;
    }

    const parsed = parseDiagnostics(stderr);
    const grouped = new Map<string, { uri: vscode.Uri; diags: vscode.Diagnostic[] }>();
    const openDocs = new Map<string, vscode.TextDocument>();
    for (const d of vscode.workspace.textDocuments) {
      openDocs.set(d.uri.toString(), d);
    }

    for (const item of parsed) {
      const targetUri = resolveDiagUri(item, document);
      const targetKey = targetUri.toString();
      const targetDoc =
        targetKey === key ? document : openDocs.get(targetKey);
      const range = toVscodeRange(item.line, item.col, targetDoc);
      const severity =
        item.severity === "warning"
          ? vscode.DiagnosticSeverity.Warning
          : vscode.DiagnosticSeverity.Error;
      const diag = new vscode.Diagnostic(range, item.message, severity);
      diag.source = document.languageId === "xap" ? "xap" : "xasm";

      const bucket = grouped.get(targetKey) ?? { uri: targetUri, diags: [] };
      bucket.diags.push(diag);
      grouped.set(targetKey, bucket);
    }

    const owned: string[] = [];
    for (const [targetKey, bucket] of grouped) {
      this.collection.set(bucket.uri, bucket.diags);
      if (targetKey !== key) {
        owned.push(targetKey);
      }
    }
    this.ownedTargets.set(key, owned);
  }
}
