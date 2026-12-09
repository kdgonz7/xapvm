# Yield (`Instr::Yield`)

Polls the stop-the-world GC safepoint and cooperatively yields the current OS thread via `std::thread::yield_now()`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `42` (`0x2a`) | `yield` | — | `->` | — |

## Semantics

- Useful inside tight worker loops to ensure timely GC safepoint participation and fair OS thread scheduling alongside the automatic 64-instruction safepoint check.

## Example

```asm
.code
.entry main
main:
    yield
    halt
```
