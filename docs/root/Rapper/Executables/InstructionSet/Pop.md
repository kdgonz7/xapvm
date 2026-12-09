# Pop (`Instr::Pop`)

Pop the top of the stack and discard it. This instruction is destructive in that the Xap VM will no longer have ready access to the top stack value once removed.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `2` (`0x02`) | `pop` | — | `v ->` | `StackUnderflow` |

## Example (*In practice*)

```asm
.data
equality_true_string: "15 == 15!\n"
.code
.entry main
main:
    push 15 ; push 15 onto stack
    push 3  ; push 3 onto stack (TOP)
    pop     ; remove 3 from stack (DISCARD, NEW TOP 15)
    push 15 ; push 15 onto stack (second operand)
    eq      ; check equality of first and second (both now 15)
    jnz equality_true
    halt
equality_true:
    pushs equality_true_string
    prints
    halt
```
