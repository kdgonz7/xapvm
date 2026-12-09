# Call (`Instr::Call`)

Initiates a new call frame and jumps to instruction index `addr` with `argc` arguments.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `17` (`0x11`) | `call <label> <argc>` | `u32 addr` (LE), `u8 argc` | `a0..an -> ret` | `CallStackOverflow`, `BadJump`, `StackUnderflow` |

## Semantics

- Traps with `VmError::CallStackOverflow` if `frames.len() >= program.max_call_depth` (default `1024`).
- Pops `argc` values from the stack into the new frame's `locals[0..argc]` in push order (`a0` at slot `0`, `an` at slot `argc - 1`), records `ret_pc` and `stack_base`, pushes the frame, and jumps to `addr`.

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
