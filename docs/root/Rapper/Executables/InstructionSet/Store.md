# Store (`Instr::Store`)

Pops the top `i64` value from the stack and writes it into local variable `slot` of the current call frame. If `slot >= frame.locals.len()`, the frame's local vector is automatically resized and zero-filled up to `slot + 1`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `20` (`0x14`) | `store <slot>` | `u16` (LE) | `val ->` | `StackUnderflow` |

## Example

```asm
.code
.entry main
main:
    push 42
    store 0
    load 0
    print
    halt
```
