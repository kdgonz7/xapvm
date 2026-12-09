# Ret (`Instr::Ret`)

Returns the top-of-stack value from the current call frame back to its caller.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `18` (`0x12`) | `ret` | — | `ret -> ret` (in caller) | `StackUnderflow`, `ReturnOutsideCall` |

## Semantics

- Traps with `VmError::ReturnOutsideCall` if executed in the root frame (`is_root == true`).
- Pops `ret_val` and pops the current `Frame`.
- If this frame is the entry function of a [`Spawn`](./Spawn.md)ed OS thread returning to its root frame, the thread exits and yields `ret_val` to [`Join`](./Join.md).
- Otherwise, truncates the operand stack to `frame.stack_base`, pushes `ret_val`, and resumes at `frame.ret_pc`.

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
