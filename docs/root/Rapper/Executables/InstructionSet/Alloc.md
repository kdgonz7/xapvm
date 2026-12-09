# Alloc (`Instr::Alloc`)

Pops `size` (in bytes), allocates a zero-initialized general-purpose block in the garbage-collected heap, and pushes its tagged handle (`i64`).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `31` (`0x1f`) | `alloc` | — | `size -> handle` | `StackUnderflow`, `BadAllocSize` |

## Semantics

- Traps with `VmError::BadAllocSize` if `size < 0` or cannot be converted to `usize`.
- Checks the GC safepoint before allocating, pushes `handle` onto the operand stack so it is immediately rooted, and triggers an automatic stop-the-world mark-and-sweep collection if `allocs_since_gc >= GcConfig::auto_collect_threshold` (default `256`).
- Handles carry `HEAP_TAG = 0x5841_5000_0000_0000` in the upper 32 bits and a non-zero block ID in the lower 32 bits.

## Example

```asm
.code
.entry main
main:
    push 16
    alloc
    dup
    hlen
    print       ; prints 16
    free
    halt
```
