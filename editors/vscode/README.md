# Xap & XASM VS Code Extension

Language support for **Xap** (`.xap`) and **XASM** (`.xasm`) in VS Code.

## Features

- **Syntax & Semantic Highlighting**
  - **Xap (`.xap`)**: Top-level/function `#[macros]`, keywords, string escapes, numbers, constants (`#[const]`), globals, lexical locals/parameters (including shadowing & write modification modifiers), user functions (`#[deprecated]` tracking), and built-ins (`print`, `println`, `assert`, `max`, `min`, `gc.*`, `fs.*`, `thread.*`, `mutex.*`).
  - **XASM (`.xasm`)**: `.data`/`.code` section directives, `.entry`/`.memory`/`.stack` header directives, data strings/labels, callable vs. branch code labels (resolved across two passes), case-insensitive opcodes, and `;` comments.
- **Document Outline & Folding**
  - **XASM**: Hierarchical outline grouped by `.data` and `.code` sections, header directives, data entries, and callable procedures vs. branch labels, plus section and label folding ranges.
  - **Xap**: Constants, global variables, and functions with parameter lists.
- **Hover Documentation & Autocomplete**
  - **Xap**: Rich Markdown tooltips and snippet-aware completions for all 25 built-ins (`print`, `println`, `assert`, `max`, `min`, `gc.*`, `fs.*`, `thread.*`, `mutex.*`), built-in namespaces, `#[macro(...)]` directives, and user functions/constants/globals (including `#[include]` files).
  - **XASM**: Markdown tooltips and completions for all 5 section/config headers (`.data`, `.code`, `.entry`, `.memory`, `.stack`), all 51 instructions (`0..=49` + `pushs`), and context-aware code/data label suggestions.
- **Compile Diagnostics (No LSP Required)**
  - Runs `xapvm check <file>` on open, on save, or via **Xap: Check Current File** (`xap.checkFile`), mapping compiler/assembler errors and warnings (including cross-file `#[include]` diagnostics) directly to editor squiggles.

## Settings

- `xap.compilerPath`: Path to the `xapvm` executable. When blank, auto-detects `target/debug/xapvm(.exe)`, `target/release/xapvm(.exe)`, `cargo run -q -p xap-cli --` inside a `xapvm` workspace, or `xapvm` on `PATH`.
- `xap.checkOnSave`: Run `xapvm check` on file save (default `true`).
- `xap.checkOnOpen`: Run `xapvm check` on file open (default `true`).

## Development & Testing

```sh
cd editors/vscode
npm install
npm run compile
npm test
```

Launch an Extension Development Host:

```sh
code --extensionDevelopmentPath=C:\Users\speed\.gemini\antigravity\scratch\xapvm\editors\vscode
```
