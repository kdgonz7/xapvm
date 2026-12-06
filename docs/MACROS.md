# Macro Authoring Guide (`#[name(args)]`)

In Xap, **macros are compile-time directives** (`#[name]` or `#[name(args...)]`) restricted to two positions:

1. **File macros (`MacroTarget::File`)** — allowed only at the **top of a file**, before the first `fn`.
2. **Function macros (`MacroTarget::Function`)** — allowed only **directly above a `fn`** declaration.

Placing `#[...]` inside a function body or expression is a compile error. Functions like `print`, `println`, `assert`, `max`, and `min` are ordinary built-in function calls, not macros.

## Placement & Splitting Rule

When attributes appear directly above the first `fn` in a file, the driver splits the attribute run from the bottom up:

- Any contiguous trailing run of `Function` macros attaches to that `fn`.
- All preceding attributes in that run are `File` macros.

For example:

```xap
#[const(LIMIT, 5)]   // File macro
#[feature(asserts)]  // File macro
#[trace]             // Function macro -> attaches to `add`
fn add(a, b) {
    return a + b;
}
```

Putting a `Function` macro before a `File` macro (e.g., `#[trace]` above `#[const(...)]`) or putting a `File` macro after any `fn` produces a `CompileError`.

## Built-in Macros

| Macro | Target | Arguments | Behavior |
|---|---|---|---|
| `#[include("path")]` | File | 1 string literal | Resolves and loads another `.xap` file relative to the current file (included once per resolved path) |
| `#[const(NAME, expr)]` | File | ident, const expr | Evaluates `expr` at compile time (can reference earlier `const`s) and defines `NAME` |
| `#[entry(fname)]` | File | ident or string | Sets the entry function name (default `"main"`; error if set twice) |
| `#[target(name)]` | File | ident or string | Sets the preferred build target (`xvm` or `xasm`; error if set twice) |
| `#[memory(bytes)]` | File | const expr (`1..=u32::MAX`) | Sets VM linear memory size in bytes |
| `#[stack(frames)]` | File | const expr (`1..=u32::MAX`) | Sets maximum VM call stack depth in frames |
| `#[feature(a, ...)]` | File | 1+ idents/strings | Enables compiler feature flags (such as `asserts`) |
| `#[trace]` | Function | none | Prepends `print`/`println` calls to log `-> fn_name(args...)` on entry |
| `#[deprecated]` / `#[deprecated("msg")]` | Function | optional string | Emits a compiler warning at every call site targeting the function |

## The `Macro` Trait & `MacroContext` API

Macros implement `Macro` (or use `MacroFn`) in `crates/xap-lang/src/macros.rs`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MacroTarget {
    File,
    Function,
}

pub trait Macro {
    fn name(&self) -> &str;
    fn target(&self) -> MacroTarget;
    fn apply(&self, inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError>;
}
```

Macros run **before lowering to IR**, so backends never see `MacroInvocation` nodes—they only receive the resulting `ir::Module`.

Inside `apply`, `MacroContext` provides:

- `cx.program()` / `cx.program_mut()` — inspect or edit `functions: Vec<FnDecl>` and `consts: BTreeMap<String, i64>` across the assembled program.
- `cx.config()` / `cx.config_mut()` — read or update `CompileConfig` (`entry`, `target`, `memory`, `stack`, `features`).
- `cx.function_index()` / `cx.function_mut()` — access the annotated `FnDecl` (`Some` only for `MacroTarget::Function` macros).
- `cx.warn(span, msg)` — emit a non-fatal compiler warning tagged with the current file.
- `cx.include(request, span)` — load and process another `.xap` file via the configured `SourceLoader`.
- `cx.eval_const(expr)` — evaluate constant integer expressions using already-defined `consts`.
- `cx.current_file()` — resolved key of the file containing the macro invocation.

---

## Step-by-Step: Adding a Built-in Macro

1. Open [crates/xap-lang/src/builtin_macros.rs](../crates/xap-lang/src/builtin_macros.rs).
2. Write a function matching `MacroFn`:
   ```rust
   /// Built-in `#[warn_if_empty]` function macro: warns if a function body is empty.
   pub fn macro_warn_if_empty(
       inv: &MacroInvocation,
       cx: &mut MacroContext,
   ) -> Result<(), CompileError> {
       if !inv.args.is_empty() {
           return Err(CompileError::new(inv.span, "`warn_if_empty` takes no arguments"));
       }
       let is_empty = cx.function_mut().map(|f| f.body.is_empty()).unwrap_or(false);
       if is_empty {
           cx.warn(inv.span, "function has an empty body");
       }
       Ok(())
   }
   ```
3. Register it in `register_builtins` inside [crates/xap-lang/src/builtin_macros.rs](../crates/xap-lang/src/builtin_macros.rs):
   ```rust
   reg.register_fn("warn_if_empty", MacroTarget::Function, macro_warn_if_empty);
   ```

## Registering Custom Macros from User Code

You can extend a `Compiler` instance externally via `compiler.macros_mut()`:

- `compiler.macros_mut().register(Box::new(MyMacro))` for struct-based macros implementing `Macro`.
- `compiler.macros_mut().register_fn("banner", MacroTarget::Function, my_fn)` for function-pointer macros.

See [crates/xap-cli/examples/custom_macro.rs](../crates/xap-cli/examples/custom_macro.rs) for a complete runnable example defining both a `File` macro (`#[version(3)]`) and a `Function` macro (`#[banner("...")]`). Run it with:

```sh
cargo run --example custom_macro
```
