# `xap-vm`

Stack-based virtual machine, `.xvm` binary bytecode encoder/decoder, and `.xasm` disassembler.

## Purpose

`xap-vm` provides the runtime execution engine and binary format for Xap programs. It has **zero internal or external dependencies** and can be embedded standalone to run precompiled `.xvm` bytecode.

## Modules

- [`src/lib.rs`](src/lib.rs) — `Instr` (46 opcodes `0..=45`), `Program`, `Vm`, `VmError`, `DEFAULT_MEM_SIZE` (65,536 bytes), `DEFAULT_CALL_DEPTH` (1,024 frames).
  - Supports 64-bit signed integer stack operations, linear byte memory (`ld8`/`st8`), global variable slots (`loadg`/`storeg`), local/global references (`refl`/`refg`/`loadr`/`storer`), mark-and-sweep GC heap (`alloc`/`free`/`hload8`/`hstore8`/`hload64`/`hstore64`/`hlen`/`gccollect`/`gclive`), OS threads (`spawn`/`join`/`yield`) with stop-the-world GC safepoints, mutexes (`mutexnew`/`mutexlock`/`mutexunlock`), recursive call frames, and UTF-8/integer output.
- [`src/gc.rs`](src/gc.rs) — `Heap`, `GcConfig`, `GcStats`, tagged handle encoding (`HEAP_TAG`), and transitive mark-and-sweep collector.
- [`src/bytecode.rs`](src/bytecode.rs) — `encode(&Program) -> Vec<u8>` and `decode(&[u8]) -> Result<Program, DecodeError>` for the `.xvm` format (`MAGIC = b"XVM"`, `VERSION = 2`, plus backward-compatible `decode_v1` for version `1`).
- [`src/disasm.rs`](src/disasm.rs) — `disassemble(&Program) -> String` converting a `Program` back into re-assemblable `.xasm` text.

## Usage

```rust
use xap_vm::{Instr, Program, Vm};

let prog = Program::new(vec![], vec![Instr::Push(42), Instr::Print, Instr::Halt], 0);
let mut out = Vec::new();
Vm::new(&prog).run(&mut out).unwrap();
assert_eq!(out, b"42");
```
