# Jmp (`Instr::Jmp`)

Unconditional jump to the supplied instruction index `target`. Traps with `VmError::BadJump` if `target >= code.len()`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `14` (`0x0e`) | `jmp <label>` | `u32` (LE) | `->` | `BadJump` |

## Example

```asm
.code
.entry main
main:
    jmp xyz
    halt

xyz:
    push 7
    push 7
    add
    print
    halt
```
