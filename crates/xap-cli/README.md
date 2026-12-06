# `xap-cli` (`xapvm`)

Command-line interface (`xapvm` binary) and umbrella facade library (`xapvm` lib) uniting all workspace crates.

## Purpose

`xap-cli` provides:
- The `xapvm` CLI (`run`, `build`, `asm`, `disasm`).
- The `xapvm` facade library (`src/lib.rs`) re-exporting `xap_ir as ir`, `xap_vm as vm`, `xap_asm as asm`, `xap_backend as backend`, and `xap_lang as lang`, plus convenience helpers `compile`, `compile_file`, `run_source`, and `run_file`.
- Runnable Cargo examples ([`examples/custom_macro.rs`](examples/custom_macro.rs), [`examples/legacy_backend.rs`](examples/legacy_backend.rs)) and end-to-end integration tests ([`tests/programs.rs`](tests/programs.rs)).

## Dependencies

Depends on all five core crates: `xap-ir`, `xap-vm`, `xap-asm`, `xap-backend`, and `xap-lang`.

## CLI Commands

```sh
cargo run -- run programs/xap/globals_and_refs.xap
cargo run -- build programs/xap/macros.xap -o target/m.xasm --target xasm
cargo run -- asm programs/xasm/hello.xasm -o target/hello.xvm
cargo run -- disasm target/hello.xvm
```
