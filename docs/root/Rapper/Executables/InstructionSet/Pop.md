# Pop (`Instr::Pop`)

Pop the top of the stack and discard it. This instruction is destructive in that the Xap VM will no longer have ready access to the top stack value once removed.

## Example (*In practice*)

```asm
.data
equality_true_string: "15 == 15!\n"
.code
.entry main
main:
    push 3  ; push 3 onto stack (TOP)
    push 15 ; push 15 onto stack
    pop     ; remove 3 from stack (DISCARD, NEW TOP 15)
    push 15 ; push 15 onto stack (second operand)
    eq      ; check equality of first and second (both now 15)
    jz equality_true
    halt
equality_true:
    pushs equality_true_string
    prints
    halt
```
