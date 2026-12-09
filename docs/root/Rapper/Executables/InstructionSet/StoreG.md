# StoreG (`Instr::StoreG`)

Pops the top `i64` value from the stack and writes it into global variable `slot`. If `slot >= globals.len()`, `globals` is automatically resized and zero-filled up to `slot + 1`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `26` (`0x1a`) | `storeg <slot>` | `u16` (LE) | `val ->` | `StackUnderflow` |

## Example

```asm
.code
.entry main
main:
    push 10
    storeg 0
    loadg 0
    print
    halt
```
