# `xap-asm`

Two-pass assembler for `.xasm` assembly text into [`xap-vm`](../xap-vm/README.md) `Program`s.

## Purpose

`xap-asm` parses human-readable `.xasm` assembly files with `;` comments, `.data` string literals, `.code`, `.memory`, `.stack`, `.entry`, symbolic labels, and the `pushs` pseudo-instruction, resolving all label and data addresses in two passes.

## Dependencies

- `xap-vm` (produces `xap_vm::Program` / `xap_vm::Instr`)

## Key API ([`src/lib.rs`](src/lib.rs))

- `assemble(src: &str) -> Result<Program, AsmError>` — assembles `.xasm` source into a `Program`, reporting line-numbered `AsmError`s for duplicate labels, unknown labels/instructions, or invalid directives.

## Example Syntax

```asm
.data
msg: "Hello, world!\n"

.code
.memory 4096
.stack 256
.entry main
main:
    pushs msg
    prints
    halt
```
