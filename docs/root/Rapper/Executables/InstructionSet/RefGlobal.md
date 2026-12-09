# RefGlobal (`Instr::RefGlobal`)

Creates a reference to global variable `slot` and pushes it onto the stack. If `slot >= globals.len()`, `globals` grows (zero-filled) to `slot + 1`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `28` (`0x1c`) | `refg <slot>` | `u16` (LE) | `-> ref` | — |

## Semantics

- Global references are encoded as negative `i64` values: `-(slot as i64) - 1`.
- Because globals live in `SharedState`, global references remain valid across all call frames and OS threads.

## Example

```asm
.code
.entry main
main:
    push 10
    storeg 0
    refg 0
    push 25
    storer
    loadg 0
    print       ; prints 25
    halt
```
