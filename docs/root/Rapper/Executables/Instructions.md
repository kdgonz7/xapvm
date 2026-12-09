# Instruction Set

The Xap VM (`xap-vm`) instruction set (`Instr`) implements **50** instructions (opcodes `0..=49`) over a 64-bit signed integer (`i64`) operand stack, per-frame locals, shared global slots, a linear byte memory, a mark-and-sweep garbage-collected heap, file I/O, and OS threads with mutexes.

All binary operands in `.xvm` files are encoded **little-endian**. Binary arithmetic and comparison operators pop `b` (top of stack) first, then `a` (below top), and push `a <op> b`.

## Stack & Arithmetic

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `0` (`0x00`) | [Halt](./InstructionSet/Halt.md) | `halt` | — | `->` |
| `1` (`0x01`) | [Push](./InstructionSet/Push.md) | `push <i64 \| label>` | `i64` | `-> v` |
| `2` (`0x02`) | [Pop](./InstructionSet/Pop.md) | `pop` | — | `v ->` |
| `3` (`0x03`) | [Dup](./InstructionSet/Dup.md) | `dup` | — | `v -> v v` |
| `4` (`0x04`) | [Swap](./InstructionSet/Swap.md) | `swap` | — | `a b -> b a` |
| `5` (`0x05`) | [Add](./InstructionSet/Add.md) | `add` | — | `a b -> a+b` |
| `6` (`0x06`) | [Sub](./InstructionSet/Sub.md) | `sub` | — | `a b -> a-b` |
| `7` (`0x07`) | [Mul](./InstructionSet/Mul.md) | `mul` | — | `a b -> a*b` |
| `8` (`0x08`) | [Div](./InstructionSet/Div.md) | `div` | — | `a b -> a/b` |
| `9` (`0x09`) | [Mod](./InstructionSet/Mod.md) | `mod` | — | `a b -> a%b` |

## Comparisons & Logic

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `10` (`0x0a`) | [Eq](./InstructionSet/Eq.md) | `eq` | — | `a b -> 0\|1` |
| `11` (`0x0b`) | [Lt](./InstructionSet/Lt.md) | `lt` | — | `a b -> 0\|1` |
| `12` (`0x0c`) | [Gt](./InstructionSet/Gt.md) | `gt` | — | `a b -> 0\|1` |
| `13` (`0x0d`) | [Not](./InstructionSet/Not.md) | `not` | — | `a -> 0\|1` |

## Control Flow & Functions

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `14` (`0x0e`) | [Jmp](./InstructionSet/Jmp.md) | `jmp <label>` | `u32 addr` | `->` |
| `15` (`0x0f`) | [Jz](./InstructionSet/Jz.md) | `jz <label>` | `u32 addr` | `cond ->` |
| `16` (`0x10`) | [Jnz](./InstructionSet/Jnz.md) | `jnz <label>` | `u32 addr` | `cond ->` |
| `17` (`0x11`) | [Call](./InstructionSet/Call.md) | `call <label> <argc>` | `u32 addr, u8 argc` | `a0..an -> ret` |
| `18` (`0x12`) | [Ret](./InstructionSet/Ret.md) | `ret` | — | `ret -> ret` |

## Locals, Linear Memory & Output

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `19` (`0x13`) | [Load](./InstructionSet/Load.md) | `load <slot>` | `u16 slot` | `-> v` |
| `20` (`0x14`) | [Store](./InstructionSet/Store.md) | `store <slot>` | `u16 slot` | `v ->` |
| `21` (`0x15`) | [Ld8](./InstructionSet/Ld8.md) | `ld8` | — | `addr -> byte` |
| `22` (`0x16`) | [St8](./InstructionSet/St8.md) | `st8` | — | `addr val ->` |
| `23` (`0x17`) | [Print](./InstructionSet/Print.md) | `print` | — | `v ->` |
| `24` (`0x18`) | [PrintS](./InstructionSet/PrintS.md) | `prints` | — | `addr len ->` |

## Globals & References

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `25` (`0x19`) | [LoadG](./InstructionSet/LoadG.md) | `loadg <slot>` | `u16 slot` | `-> v` |
| `26` (`0x1a`) | [StoreG](./InstructionSet/StoreG.md) | `storeg <slot>` | `u16 slot` | `v ->` |
| `27` (`0x1b`) | [RefLocal](./InstructionSet/RefLocal.md) | `refl <slot>` | `u16 slot` | `-> ref` |
| `28` (`0x1c`) | [RefGlobal](./InstructionSet/RefGlobal.md) | `refg <slot>` | `u16 slot` | `-> ref` |
| `29` (`0x1d`) | [LoadRef](./InstructionSet/LoadRef.md) | `loadr` | — | `ref -> v` |
| `30` (`0x1e`) | [StoreRef](./InstructionSet/StoreRef.md) | `storer` | — | `ref v ->` |

## Garbage-Collected Heap

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `31` (`0x1f`) | [Alloc](./InstructionSet/Alloc.md) | `alloc` | — | `size -> handle` |
| `32` (`0x20`) | [Free](./InstructionSet/Free.md) | `free` | — | `handle ->` |
| `33` (`0x21`) | [HLoad8](./InstructionSet/HLoad8.md) | `hload8` | — | `handle offset -> byte` |
| `34` (`0x22`) | [HStore8](./InstructionSet/HStore8.md) | `hstore8` | — | `handle offset val ->` |
| `35` (`0x23`) | [HLoad64](./InstructionSet/HLoad64.md) | `hload64` | — | `handle offset -> val` |
| `36` (`0x24`) | [HStore64](./InstructionSet/HStore64.md) | `hstore64` | — | `handle offset val ->` |
| `37` (`0x25`) | [HLen](./InstructionSet/HLen.md) | `hlen` | — | `handle -> len` |
| `38` (`0x26`) | [GcCollect](./InstructionSet/GcCollect.md) | `gccollect` | — | `-> freed` |
| `39` (`0x27`) | [GcLive](./InstructionSet/GcLive.md) | `gclive` | — | `-> count` |
| `46` (`0x2e`) | [HPrintS](./InstructionSet/HPrintS.md) | `hprints` | — | `handle offset len ->` |
| `47` (`0x2f`) | [HFromData](./InstructionSet/HFromData.md) | `hfromdata` | — | `addr len -> handle` |

## File I/O

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `48` (`0x30`) | [FileRead](./InstructionSet/FileRead.md) | `fileread` | — | `path_handle -> data_handle \| 0` |
| `49` (`0x31`) | [FileWrite](./InstructionSet/FileWrite.md) | `filewrite` | — | `path_handle data_handle -> ok` |

## Threading & Synchronization

| Opcode | Instruction | Mnemonic | Operands | Stack Effect |
|---:|---|---|---|---|
| `40` (`0x28`) | [Spawn](./InstructionSet/Spawn.md) | `spawn <label> <argc>` | `u32 addr, u8 argc` | `a0..an -> tid` |
| `41` (`0x29`) | [Join](./InstructionSet/Join.md) | `join` | — | `tid -> ret` |
| `42` (`0x2a`) | [Yield](./InstructionSet/Yield.md) | `yield` | — | `->` |
| `43` (`0x2b`) | [MutexNew](./InstructionSet/MutexNew.md) | `mutexnew` | — | `-> mid` |
| `44` (`0x2c`) | [MutexLock](./InstructionSet/MutexLock.md) | `mutexlock` | — | `mid ->` |
| `45` (`0x2d`) | [MutexUnlock](./InstructionSet/MutexUnlock.md) | `mutexunlock` | — | `mid ->` |

---

## Value Encodings & Runtime Traps

- **Local vs. Global References (`RefLocal` / `RefGlobal`)**:
  - Local references are non-negative `i64` values encoded as `((frame_idx as i64) << 16) | (slot as i64)`.
  - Global references are negative `i64` values encoded as `-(slot as i64) - 1`.
- **GC Heap Handles (`Alloc`)**:
  - Heap handles carry `HEAP_TAG = 0x5841_5000_0000_0000` (`"XAP\0"`) in the upper 32 bits and a non-zero block ID in the lower 32 bits. Any 8-byte aligned `i64` word inside a marked heap block that decodes with `HEAP_TAG` is traced transitively during `GcCollect`.
- **Safepoints**:
  - Every thread polls `gc_sync.safepoint` every 64 instructions (`steps & 63 == 0`), on `Alloc`, and on `Yield`, and parks cleanly before blocking in `Join` or `MutexLock`.
- **Runtime Traps (`VmError`)**:
  `StackUnderflow`, `DivByZero`, `BadJump`, `BadLocal`, `BadGlobal`, `BadRef`, `MemOutOfBounds`, `CallStackOverflow`, `ReturnOutsideCall`, `BadHeapHandle`, `HeapOutOfBounds`, `BadAllocSize`, `BadThread`, `ThreadPanicked`, `BadMutex`, and `Io`.
