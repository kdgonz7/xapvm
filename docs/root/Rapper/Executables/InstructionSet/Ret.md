# Ret (`Instr::Ret`)

Return the top-of-stack value from an instruction label (from current call frame).

## Example

```asm
.data
func_string: "Print this: "
newline: "\n"

.code
.entry main
main:
    push 7   ; push 7
    push 15  ; push 15
    call combine 2 ; combine(7, 15)
    push 22 ; push 22 
    dup ; ensure that once eq consumes the first 22, there's another to print for result.
    eq ; check equality (combine(7,15) == 22)
    jnz function_result_successful ; jump to success branch
    halt

combine:
    load 0
    load 1
    add
    ret ; return with added value

function_result_successful:
    pushs func_string
    prints
    print
    pushs newline
    prints
    halt
```
