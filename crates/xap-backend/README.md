# `xap-backend`

Context-independent code generation `Backend` trait and built-in `XvmBackend` and `XasmBackend` implementations.

## Purpose

`xap-backend` translates a validated [`xap_ir::Module`](../xap-ir/README.md) into executable targets without any access to compiler frontend state (lexer, parser, AST, or macros). Any custom or legacy bytecode format can implement `Backend` cleanly in user code.

## Dependencies

- `xap-ir` (input IR `Module`)
- `xap-vm` (target `Program` and `escape_bytes`)

## Modules

- [`src/lib.rs`](src/lib.rs) — `Backend` trait (`fn name(&self) -> &'static str`, `fn generate(&self, module: &xap_ir::Module) -> Result<Self::Output, GenError>`) and `GenError`.
- [`src/xvm.rs`](src/xvm.rs) — `XvmBackend` (`Output = xap_vm::Program`, plus `to_bytes()` helper to encode `.xvm` bytes directly).
- [`src/xasm.rs`](src/xasm.rs) — `XasmBackend` (`Output = String`, emitting readable `.xasm` assembly text).

## Extending with a Custom or Legacy Backend

Implement `Backend` for your own struct—call `module.validate().map_err(GenError)?` first, lower any unsupported IR ops into your target's instructions, and patch label/call fixups locally inside `generate`. See [docs/BACKENDS.md](../../docs/BACKENDS.md) and [`examples/legacy_backend.rs`](../xap-cli/examples/legacy_backend.rs).
