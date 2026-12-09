# Load (`Instr::Load`)

Reads local variable `slot` from the current call frame (`frame.locals[slot]`) and pushes its `i64` value onto the stack without removing it from `locals`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `19` (`0x13`) | `load <slot>` | `u16` (LE) | `-> val` | `BadLocal` |

## Semantics

- Traps with `VmError::BadLocal` if `slot as usize >= frame.locals.len()`.

## Example

```asm
.code
.entry main
main:
    push 10
    store 0
    load 0
    print       ; prints 10
    halt
```
