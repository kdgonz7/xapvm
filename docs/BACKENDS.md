# Backends & Supporting Legacy Bytecode Formats

Xap compiles source code into a **target-independent Intermediate Representation** (`ir::Module` in `crates/xap-ir/src/lib.rs`). Code generators implement the `Backend` trait in `crates/xap-backend/src/lib.rs`:

```rust
pub trait Backend {
    type Output;
    fn name(&self) -> &'static str;
    fn generate(&self, module: &ir::Module) -> Result<Self::Output, GenError>;
}
```

## Context-Independence Rule

`Backend::generate` takes only `&self` and `&ir::Module`:

- It has **no access** to the lexer, parser, AST, `MacroRegistry`, or compiler state.
- All per-compilation state (label address tables, fixup lists, string offsets) lives in local variables inside `generate`.
- Every backend should call `module.validate().map_err(GenError)?` first so it can rely on structural invariants (unique labels, valid jump targets, valid function arities, valid `StrId`s, and a 0-arg entry function).

Because the backend depends solely on `ir::Module`, you can plug in new targets or older bytecode formats without touching the language frontend.

## The IR Contract (`crates/xap-ir/src/lib.rs`)

An `ir::Module` contains:

- `strings: Vec<String>` — deduplicated UTF-8 string table indexed by `StrId` (`u32`).
- `functions: Vec<ir::Function>` — each with `name`, `params`, `locals` (total slots including `0..params`), and `body: Vec<ir::Op>`.
- `entry: String` — name of the 0-parameter entry function (typically `"main"`, or overridden by `#[entry(...)]`).
- `globals: u32` — number of global variable slots (`LoadGlobal`, `StoreGlobal`, `AddrOfGlobal`).
- `init: Option<String>` — optional 0-parameter global initializer function run once before `entry`.
- `memory: Option<u32>` — optional linear memory size hint from `#[memory(bytes)]` (backends like `XvmBackend` fall back to `DEFAULT_MEM_SIZE`, while legacy formats without header limits may ignore it).
- `max_call_depth: Option<u32>` — optional call stack depth hint from `#[stack(frames)]` (`XvmBackend` falls back to `DEFAULT_CALL_DEPTH`).

IR instructions (`ir::Op`) use abstract `LabelId`s for branches, function names for calls, `StrId`s for printing strings, and `LoadGlobal`/`StoreGlobal`/`AddrOfLocal`/`AddrOfGlobal`/`LoadRef`/`StoreRef` for globals and pass-by-reference parameters.

## Targeting an Older or Custom Bytecode Format

To support an older bytecode format you've previously built:

1. **Create a struct implementing `Backend`** with `type Output = Vec<u8>` (or your own `LegacyProgram` struct).
2. **Validate the IR**: call `module.validate().map_err(GenError)?;`.
3. **Adapt the string strategy**:
   - If your format has a `.data` segment (like `XvmBackend`), concatenate `module.strings`, record `(addr, len)` per `StrId`, and emit address/length pushes.
   - If your format embeds strings inline in instructions, emit the string bytes directly when lowering `Op::PrintStr(id)` (see `crates/xap-cli/examples/legacy_backend.rs`).
4. **Lower missing IR operations** to sequences your old VM understands. Common decompositions:
   - `BinOp::Gt` $\rightarrow$ `Swap`, `Lt`
   - `UnOp::Not` $\rightarrow$ `Push(0)`, `Eq`
   - `BinOp::Ne` $\rightarrow$ `Eq`, `Not`
   - `BinOp::Le` $\rightarrow$ `Gt`, `Not` (or `Swap`, `Lt`, `Not`)
   - `BinOp::Ge` $\rightarrow$ `Lt`, `Not`
   - `UnOp::Neg` $\rightarrow$ `Push(-1)`, `Mul`
   - `Op::JumpIfNotZero(L)` $\rightarrow$ `Push(0)`, `Eq`, `JumpIfZero(L)`
5. **Resolve labels and calls with fixups**:
   - Emit placeholder target addresses (`0u32`) while recording `(patch_location, LabelId)` or `(patch_location, func_name)` in a local fixup list.
   - Track either **instruction indices** (like `XvmBackend`) or **byte offsets** (`code.len() as u32`, like `LegacyV0Backend`) at each `Op::Label(id)` and function start.
   - Patch all fixups after emitting all functions.

### Complete Runnable Example

See [crates/xap-cli/examples/legacy_backend.rs](../crates/xap-cli/examples/legacy_backend.rs), which implements `LegacyV0Backend` (a byte-addressed format with inline strings and no `Gt`, `Not`, or `Jnz` opcodes) alongside a small V0 interpreter and asserts identical output against `XvmBackend` + `Vm`:

```sh
cargo run --example legacy_backend
```

## Wiring a New Target into the CLI or `.xvm` Decoder

- **CLI `--target` (`crates/xap-cli/src/main.rs`)**: add a match arm under `validate_target` and the `"build"` subcommand (e.g. `"v0" => fs::write(out_path, LegacyV0Backend.generate(&compiled.module)?)?`).
- **Decoding older `.xvm` versions (`crates/xap-vm/src/bytecode.rs`)**: `decode` reads the 4th byte (`version`) and matches on it. `1 => decode_v1(&mut r)` is already implemented as a working legacy decoder branch alongside `VERSION => decode_v2(&mut r)`—filling in `DEFAULT_MEM_SIZE` and `DEFAULT_CALL_DEPTH` for v1 files that lack those header fields.
