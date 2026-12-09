# GcCollect (`Instr::GcCollect`)

Triggers a stop-the-world (STW) mark-and-sweep garbage collection across all active threads and globals, pushing the number of freed heap blocks onto the stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `38` (`0x26`) | `gccollect` | — | `-> freed` | — |

## Semantics

- Acquires the STW coordinator (`GcSync::run_gc`), signals `gc_requested`, and waits for all other active OS threads to pause at a safepoint or blocking park (`Join` / `MutexLock`).
- Collects root values from:
  1. The caller thread's operand stack and all call-frame `locals`,
  2. All parked threads' operand stacks and call-frame `locals`,
  3. All `shared.globals` slots.
- Marks any live heap block matching a root handle (`HEAP_TAG`), then transitively scans 8-byte aligned `i64` words inside marked blocks (`chunks_exact(8)`) for nested handles.
- Sweeps all unmarked blocks, resets `allocs_since_gc`, resumes all threads, and pushes the number of swept blocks.

## Example

```asm
.code
.entry main
main:
    push 32
    alloc
    pop         ; unrooted block
    gccollect
    print       ; prints 1
    halt
```
