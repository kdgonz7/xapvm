# `xap-lang`

Frontend compiler for the **Xap** programming language: lexer, parser, AST, file/function macros, built-in functions, and IR lowering.

## Purpose

`xap-lang` compiles `.xap` source files (and transitive `#[include("...")]` dependencies) into target-independent [`xap_ir::Module`](../xap-ir/README.md)s.

## Dependencies

- `xap-ir` (emits `xap_ir::Module`)
- Dev-dependencies: `xap-vm`, `xap-backend` (for end-to-end unit tests)

## Modules

- [`src/lib.rs`](src/lib.rs) — `Compiler`, `CompileConfig`, `CompileOutput`, `CompileError`, `Span`.
- [`src/lexer.rs`](src/lexer.rs) — tokenizer supporting `//` comments, `#[` macro tokens, string escapes, and `\r\n` line endings.
- [`src/ast.rs`](src/ast.rs) — public AST types (`Expr`, `Stmt`, `GlobalDecl`, `FnDecl`, `MacroInvocation`, `Program`).
- [`src/parser.rs`](src/parser.rs) — recursive-descent parser enforcing top-of-file / above-`fn` macro placement.
- [`src/loader.rs`](src/loader.rs) — `SourceLoader` trait, `FsLoader` (relative filesystem includes), and `MemoryLoader` (in-memory includes for tests).
- [`src/macros.rs`](src/macros.rs) — `Macro` trait, `MacroTarget` (`File` | `Function`), `MacroRegistry`, and `MacroContext`.
- [`src/builtin_macros.rs`](src/builtin_macros.rs) — built-in macros: `include`, `const`, `entry`, `target`, `memory`, `stack`, `feature`, `trace`, and `deprecated`.
- [`src/driver.rs`](src/driver.rs) — multi-file include deduplication, macro target splitting, and error/warning file attribution.
- [`src/builtins.rs`](src/builtins.rs) — built-in functions: `print`, `println`, `assert`, `max`, `min`, `gc.*` (`alloc`, `free`, `read`, `write`, `read8`, `write8`, `len`, `collect`, `live`), `thread.*` (`spawn`, `join`, `yield`), and `mutex.*` (`new`, `lock`, `unlock`).
- [`src/lower.rs`](src/lower.rs) — lowers globals (with `__xap_init`), pass-by-reference parameters, locals, constants, and control flow to `xap_ir::Module`.

## Extending

- Add macros via `compiler.macros_mut().register(...)` or `register_fn(...)` (see [docs/MACROS.md](../../docs/MACROS.md)).
- Add built-in functions in `src/builtins.rs` (see [docs/LANGUAGE.md](../../docs/LANGUAGE.md)).
