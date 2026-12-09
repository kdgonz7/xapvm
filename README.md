# xapvm

A self-contained, zero-dependency Rust workspace implementing a stack virtual machine, two-pass assembler, target-independent IR, context-independent backend trait, and the **Xap** programming language with top-of-file and function `#[name(args)]` macros.

## Workspace Crates

| Crate | Purpose | Internal Deps | Docs |
|---|---|---|---|
| `xap-ir` | Target-independent IR (`Module`, `Function`, `Op`) and structural validator | — | [crates/xap-ir/README.md](crates/xap-ir/README.md) |
| `xap-vm` | Stack VM (31 instructions), `.xvm` v1/v2 bytecode codec, `.xasm` disassembler | — | [crates/xap-vm/README.md](crates/xap-vm/README.md) |
| `xap-asm` | Two-pass `.xasm` assembler | `xap-vm` | [crates/xap-asm/README.md](crates/xap-asm/README.md) |
| `xap-backend` | Context-independent `Backend` trait, `XvmBackend`, `XasmBackend` | `xap-ir`, `xap-vm` | [crates/xap-backend/README.md](crates/xap-backend/README.md) |
| `xap-lang` | Xap lexer, parser, AST, file/function macros, built-ins, IR lowering | `xap-ir` | [crates/xap-lang/README.md](crates/xap-lang/README.md) |
| `xap-cli` (`xapvm`) | CLI binary, `xapvm` facade library, examples, integration tests | all 5 crates | [crates/xap-cli/README.md](crates/xap-cli/README.md) |

```mermaid
flowchart TD
    CLI["xap-cli (xapvm)"] --> LANG["xap-lang"]
    CLI --> BACKEND["xap-backend"]
    CLI --> ASM["xap-asm"]
    CLI --> VM["xap-vm"]
    CLI --> IR["xap-ir"]
    LANG --> IR
    BACKEND --> IR
    BACKEND --> VM
    ASM --> VM
```

## Features

- **Small & mighty stack VM** (`crates/xap-vm`): 46 instructions over 64-bit signed integers (`i64`) and configurable linear byte memory (default 65,536 bytes) and call stack depth (default 1,024 frames), supporting labeled jumps, comparisons, recursive call frames, global variables, local/global references, mark-and-sweep GC heap blocks, OS threads (`std::thread`) with stop-the-world GC safepoints, mutexes, byte load/store, and string/integer output.
- **Two-pass assembler & disassembler** (`crates/xap-asm`, `crates/xap-vm/src/disasm.rs`): `.xasm` assembly with `.data` string literals, `.code`, `.entry`, `.memory`, `.stack`, symbolic labels, and `pushs` pseudo-op.
- **Binary bytecode** (`crates/xap-vm/src/bytecode.rs`): `.xvm` v2 format with `XVM` magic header, memory/stack limits, data segment, and little-endian instruction encoding (with backward-compatible v1 decoding).
- **Xap language with built-ins & AST macros** (`crates/xap-lang`): top-level `let` globals, functions with pass-by-reference parameters, recursion, locals, `if`/`else`, `while`, short-circuit `&&`/`||`, built-in functions (`print`, `println`, `assert`, `max`, `min`, `gc.*`, `thread.*`, `mutex.*`), top-of-file macros (`include`, `const`, `entry`, `target`, `memory`, `stack`, `feature`), and function macros (`trace`, `deprecated`).
- **Context-independent backend interface** (`crates/xap-ir`, `crates/xap-backend`): frontends compile to a portable `ir::Module`; backends implement `Backend::generate(&self, &ir::Module)` without access to lexer, parser, AST, or macro state—making it straightforward to target older or custom bytecode formats.

## Architecture Pipeline

```mermaid
flowchart LR
    S["Xap Source (.xap)"] --> L["Lexer"]
    L --> P["Parser (SourceFile)"]
    P --> D["Macro Driver (file & fn macros, includes)"]
    D --> LO["Lowering (builtins & IR)"]
    LO --> IR["Target-Independent IR (ir::Module)"]
    IR --> B["Backend::generate(&self, &ir::Module)"]
    B --> XVM["XvmBackend -> vm::Program / .xvm"]
    B --> XASM["XasmBackend -> .xasm text"]
    B --> LEG["Custom / Legacy Backend -> your format"]
```

## Quick Start

```sh
cargo build --workspace
cargo test --workspace

# Run Xap or assembly programs directly
cargo run -- run programs/xap/globals_and_refs.xap
cargo run -- run programs/xap/macros.xap
cargo run -- run programs/xap/fib.xap
cargo run -- run programs/xasm/factorial.xasm

# Compile Xap to .xvm bytecode or .xasm assembly
cargo run -- build programs/xap/fizzbuzz.xap -o target/fb.xvm
cargo run -- run target/fb.xvm
cargo run -- disasm target/fb.xvm

cargo run -- build programs/xap/macros.xap -o target/m.xasm --target xasm
cargo run -- run target/m.xasm

# Assemble standalone .xasm to .xvm
cargo run -- asm programs/xasm/hello.xasm -o target/hello.xvm

# Run Cargo examples for custom macros & legacy bytecode backends
cargo run --example custom_macro
cargo run --example legacy_backend
```

## VM Instruction Set (ISA)

Values on the operand stack are `i64`. Binary operations pop `b` (top) then `a` (below top) and push `a <op> b`. Jump targets are 0-based instruction indices.

| Opcode | Mnemonic | Operands | Stack Effect | Description |
|---:|---|---|---|---|
| `0` | `halt` | — | `->` | Stop execution |
| `1` | `push` | `i64` | `-> v` | Push immediate `i64` |
| `2` | `pop` | — | `v ->` | Discard top of stack |
| `3` | `dup` | — | `v -> v v` | Duplicate top of stack |
| `4` | `swap` | — | `a b -> b a` | Swap top two values |
| `5` | `add` | — | `a b -> a+b` | Wrapping integer addition |
| `6` | `sub` | — | `a b -> a-b` | Wrapping integer subtraction |
| `7` | `mul` | — | `a b -> a*b` | Wrapping integer multiplication |
| `8` | `div` | — | `a b -> a/b` | Signed division (`b == 0` traps) |
| `9` | `mod` | — | `a b -> a%b` | Signed remainder (`b == 0` traps) |
| `10` | `eq` | — | `a b -> 0\|1` | Push `1` if `a == b`, else `0` |
| `11` | `lt` | — | `a b -> 0\|1` | Push `1` if `a < b`, else `0` |
| `12` | `gt` | — | `a b -> 0\|1` | Push `1` if `a > b`, else `0` |
| `13` | `not` | — | `a -> 0\|1` | Push `1` if `a == 0`, else `0` |
| `14` | `jmp` | `u32 addr` | `->` | Unconditional jump to `addr` |
| `15` | `jz` | `u32 addr` | `c ->` | Pop `c`; jump to `addr` if `c == 0` |
| `16` | `jnz` | `u32 addr` | `c ->` | Pop `c`; jump to `addr` if `c != 0` |
| `17` | `call` | `u32 addr, u8 argc` | `a0..an -> ret` | Pop `argc` args into new frame `locals[0..argc]`, jump to `addr` |
| `18` | `ret` | — | `ret -> ret` | Pop `ret`, restore caller stack/pc, push `ret` |
| `19` | `load` | `u16 slot` | `-> v` | Push `frame.locals[slot]` |
| `20` | `store` | `u16 slot` | `v ->` | Pop `v` into `frame.locals[slot]` (grows locals if needed) |
| `21` | `ld8` | — | `addr -> byte` | Pop `addr`, push zero-extended `memory[addr]` |
| `22` | `st8` | — | `addr val ->` | Pop `val`, pop `addr`, write `val as u8` to `memory[addr]` |
| `23` | `print` | — | `v ->` | Pop `i64` and print in decimal |
| `24` | `prints` | — | `addr len ->` | Pop `len`, pop `addr`, print `memory[addr..addr+len]` as UTF-8 |
| `25` | `loadg` | `u16 slot` | `-> v` | Push `globals[slot]` |
| `26` | `storeg` | `u16 slot` | `v ->` | Pop `v` into `globals[slot]` (grows globals if needed) |
| `27` | `refl` | `u16 slot` | `-> ref` | Push reference to current frame's `locals[slot]` |
| `28` | `refg` | `u16 slot` | `-> ref` | Push reference to `globals[slot]` |
| `29` | `loadr` | — | `ref -> v` | Pop `ref` and push the referenced `i64` value |
| `30` | `storer` | — | `ref v ->` | Pop `v`, pop `ref`, and write `v` to the referenced slot |
| `31` | `alloc` | — | `size -> handle` | Allocate GC-managed heap block of `size` bytes |
| `32` | `free` | — | `handle ->` | Explicitly free heap block |
| `33` | `hload8` | — | `handle off -> byte` | Read zero-extended byte at `block[off]` |
| `34` | `hstore8` | — | `handle off val ->` | Write `val as u8` to `block[off]` |
| `35` | `hload64` | — | `handle off -> i64` | Read little-endian `i64` at `block[off..off+8]` |
| `36` | `hstore64` | — | `handle off val ->` | Write little-endian `i64` at `block[off..off+8]` |
| `37` | `hlen` | — | `handle -> len` | Push byte length of heap block |
| `38` | `gccollect` | — | `-> freed` | Run stop-the-world mark-and-sweep GC, push freed count |
| `39` | `gclive` | — | `-> count` | Push current count of live heap blocks |
| `40` | `spawn` | `u32 addr, u8 argc` | `a0..an -> tid` | Spawn OS thread at `addr` with `argc` args, push thread id |
| `41` | `join` | — | `tid -> ret` | Wait for thread `tid` to exit and push its return value |
| `42` | `yield` | — | `->` | Yield thread and check GC safepoint |
| `43` | `mutexnew` | — | `-> mid` | Allocate a new mutex and push its id |
| `44` | `mutexlock` | — | `mid ->` | Acquire mutex `mid` (parking safely for GC) |
| `45` | `mutexunlock` | — | `mid ->` | Release mutex `mid` |

## Binary Format (`.xvm`)

All multi-byte integers are **little-endian**:

1. `3 bytes`: magic `b"XVM"`
2. `u8`: version (`2`; version `1` omits the next two fields and decodes with defaults)
3. `u32`: `memory` size in bytes (v2+)
4. `u32`: `max_call_depth` in frames (v2+)
5. `u32`: `data_len`
6. `data_len bytes`: initial linear memory copied to address `0`
7. `u32`: `entry` instruction index
8. `u32`: `code_count`
9. `code_count` instructions: `u8 opcode` followed by fixed-width LE operands (`i64` for `Push`; `u32` for `Jmp`/`Jz`/`Jnz`; `u32` + `u8` for `Call`; `u16` for `Load`/`Store`).

## Assembly Syntax (`.xasm`)

Line-based syntax with `;` comments:

```asm
.data
hello: "Hello, world!\n"      ; escapes: \n \t \r \\ \" \0 \xHH

.code
.memory 4096                  ; optional linear memory size in bytes
.stack 256                    ; optional max call stack depth in frames
.entry main                   ; optional, defaults to instruction 0
main:
    pushs hello               ; pseudo-op -> push <addr>, push <len>
    prints
    halt
```

## Documentation

- [Language Reference](docs/LANGUAGE.md) — Xap grammar, built-in functions, constants, and semantics.
- [Macro Authoring Guide](docs/MACROS.md) — File vs. function `#[name(args)]` macros and how to extend them.
- [Backend & Legacy Format Guide](docs/BACKENDS.md) — How the IR contract works and how to target older or custom bytecode formats.
