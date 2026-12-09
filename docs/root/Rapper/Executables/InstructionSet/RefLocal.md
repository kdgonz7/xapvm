# RefLocal (`Instr::RefLocal`)

Creates a reference to local `slot` in the current call frame and pushes it onto the stack. If `slot >= frame.locals.len()`, the frame's locals vector grows (zero-filled) to `slot + 1`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `27` (`0x1b`) | `refl <slot>` | `u16` (LE) | `-> ref` | — |

## Semantics

- Local references are encoded as non-negative `i64` values: `((frame_idx as i64) << 16) | (slot as i64)`.
- Used to implement Xap pass-by-reference function arguments. Dereferencing a local reference after its owning call frame has returned traps with `VmError::BadRef`.

## Example

```asm
.code
.entry main
main:
    push 5
    store 0
    refl 0
    call inc 1
    pop
    load 0
    print       ; prints 6
    halt

inc:
    load 0
    load 0
    loadr
    push 1
    add
    storer
    push 0
    ret
```
