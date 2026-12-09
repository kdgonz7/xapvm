# `xap-ir`

Target-independent Intermediate Representation (IR) and structural validator for the Xap compiler pipeline.

## Purpose

`xap-ir` defines the stable contract between language frontends (like [`xap-lang`](../xap-lang/README.md)) and code-generation backends (like [`xap-backend`](../xap-backend/README.md)). It has **zero internal or external dependencies**, ensuring that frontends and backends remain cleanly decoupled.

## Key Types ([`src/lib.rs`](src/lib.rs))

- `Module` — complete IR unit holding `strings: Vec<String>`, `functions: Vec<Function>`, `entry: String`, `globals: u32`, `init: Option<String>`, and optional runtime hints (`memory`, `max_call_depth`).
- `Module::validate(&self) -> Result<(), String>` — checks module-wide label uniqueness, jump target existence, function existence and argument arity, `StrId` bounds, local/global slot bounds, and 0-parameter `entry` / `init` invariants.
- `Function` — `name`, `params`, `locals`, and `body: Vec<Op>`.
- `Op` — stack-oriented IR instructions including constants, locals/globals, reference operations (`AddrOfLocal`, `AddrOfGlobal`, `LoadRef`, `StoreRef`), GC heap operations (`Alloc`, `Free`, `HLoad8`, `HStore8`, `HLoad64`, `HStore64`, `HLen`, `GcCollect`, `GcLive`), threading/mutexes (`Spawn`, `Join`, `Yield`, `MutexNew`, `MutexLock`, `MutexUnlock`), arithmetic/comparisons (`BinOp`, `UnOp`), structured branches (`Label`, `Jump`, `JumpIfZero`, `JumpIfNotZero`), `Call`, `Return`, `PrintInt`, `PrintStr`, and `Halt`.

## Usage

```rust
use xap_ir::{Module, Function, Op};

let module = Module {
    strings: vec!["ok\n".into()],
    functions: vec![Function {
        name: "main".into(),
        params: 0,
        locals: 0,
        body: vec![Op::PrintStr(0), Op::Const(0), Op::Return],
    }],
    entry: "main".into(),
    globals: 0,
    init: None,
    memory: None,
    max_call_depth: None,
};
module.validate().expect("valid IR");
```
