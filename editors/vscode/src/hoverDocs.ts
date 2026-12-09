export interface HoverResult {
  markdown: string;
  start: number;
  end: number;
}

function fmtBuiltin(
  sig: string,
  kind: string,
  returns: string,
  desc: string
): string {
  return [
    "```xap",
    sig,
    "```",
    `**${kind}** · **Returns:** \`${returns}\``,
    "",
    desc,
  ].join("\n");
}

function fmtMacro(sig: string, scope: string, desc: string): string {
  return ["```xap", sig, "```", `*${scope}*`, "", desc].join("\n");
}

function fmtInstr(
  syntax: string,
  opcode: string,
  stack: string,
  category: string,
  desc: string
): string {
  return [
    "```xasm",
    syntax,
    "```",
    `**Opcode:** \`${opcode}\` · **Stack:** \`${stack}\` · *${category}*`,
    "",
    desc,
  ].join("\n");
}

function fmtDirective(syntax: string, desc: string): string {
  return ["```xasm", syntax, "```", "*XASM Directive*", "", desc].join("\n");
}

export const XAP_BUILTIN_DOCS: Record<string, string> = {
  print: fmtBuiltin(
    "print(arg1, ...)",
    "Built-in",
    "void",
    "Writes one or more **strings** or `i64` expressions sequentially to *stdout* without a trailing newline."
  ),
  println: fmtBuiltin(
    "println(...args)",
    "Built-in",
    "void",
    "Writes zero or more **strings** or `i64` expressions to *stdout*, followed by a newline (`\\n`)."
  ),
  assert: fmtBuiltin(
    'assert(cond[, "message"])',
    "Built-in",
    "void",
    "Traps execution when `cond == 0`. *Only active when* `#[feature(asserts)]` *is enabled at the top of the file; otherwise compiles to a no-op*."
  ),
  max: fmtBuiltin(
    "max(a, b)",
    "Built-in",
    "i64",
    "Evaluates `a` and `b` **once each** and returns the larger signed 64-bit integer."
  ),
  min: fmtBuiltin(
    "min(a, b)",
    "Built-in",
    "i64",
    "Evaluates `a` and `b` **once each** and returns the smaller signed 64-bit integer."
  ),
  "gc.alloc": fmtBuiltin(
    "gc.alloc(size)",
    "GC Built-in",
    "handle (i64)",
    "Allocates a zero-initialized **GC heap block** of `size` bytes (`alloc`), automatically triggering stop-the-world collection when threshold is reached."
  ),
  "gc.free": fmtBuiltin(
    "gc.free(handle)",
    "GC Built-in",
    "void",
    "Explicitly frees the heap block identified by `handle` (`free`)."
  ),
  "gc.read": fmtBuiltin(
    "gc.read(handle, offset)",
    "GC Built-in",
    "i64",
    "Reads a little-endian signed 64-bit word (`8` bytes) starting at byte `offset` in `handle` (`hload64`)."
  ),
  "gc.write": fmtBuiltin(
    "gc.write(handle, offset, val)",
    "GC Built-in",
    "void",
    "Writes a little-endian 64-bit value `val` at byte `offset` in `handle` (`hstore64`). *Stored 64-bit handles keep child blocks alive during GC.*"
  ),
  "gc.read8": fmtBuiltin(
    "gc.read8(handle, offset)",
    "GC Built-in",
    "i64 (0..255)",
    "Reads a single unsigned byte at byte `offset` in `handle` (`hload8`)."
  ),
  "gc.write8": fmtBuiltin(
    "gc.write8(handle, offset, byte)",
    "GC Built-in",
    "void",
    "Writes the low 8 bits of `byte` at byte `offset` in `handle` (`hstore8`)."
  ),
  "gc.len": fmtBuiltin(
    "gc.len(handle)",
    "GC Built-in",
    "i64",
    "Returns the byte length of the GC heap block `handle` (`hlen`)."
  ),
  "gc.collect": fmtBuiltin(
    "gc.collect()",
    "GC Built-in",
    "i64 (freed)",
    "Triggers a stop-the-world **mark-and-sweep** garbage collection across all threads (`gccollect`) and returns the number of freed blocks."
  ),
  "gc.live": fmtBuiltin(
    "gc.live()",
    "GC Built-in",
    "i64 (count)",
    "Returns the current number of **live** blocks in the GC heap (`gclive`)."
  ),
  "gc.str": fmtBuiltin(
    'gc.str("literal")',
    "GC Built-in",
    "handle (i64)",
    "Copies a string **literal** from the data segment into a newly allocated GC heap block (`hfromdata`)."
  ),
  "gc.print": fmtBuiltin(
    "gc.print(handle)",
    "GC Built-in",
    "void",
    "Prints the **entire** GC heap block `handle` as UTF-8 text to *stdout* (`hlen` + `hprints`)."
  ),
  "gc.prints": fmtBuiltin(
    "gc.prints(handle, offset, len)",
    "GC Built-in",
    "void",
    "Prints `len` bytes starting at `offset` inside GC block `handle` as UTF-8 text to *stdout* (`hprints`)."
  ),
  "fs.read": fmtBuiltin(
    "fs.read(path)",
    "File I/O Built-in",
    "handle | 0",
    "Reads the file at `path` (*string literal* or GC byte `handle`) into a new GC block (`fileread`). Returns `0` on I/O error or invalid UTF-8 path."
  ),
  "fs.write": fmtBuiltin(
    "fs.write(path, data)",
    "File I/O Built-in",
    "1 | 0",
    "Writes `data` (*string literal* or GC byte `handle`) to `path` (*string literal* or GC `handle`) via `filewrite`. Returns `1` on success, `0` on failure."
  ),
  "thread.spawn": fmtBuiltin(
    "thread.spawn(fn_name, ...args)",
    "Thread Built-in",
    "tid (i64)",
    "Spawns a new VM OS thread executing `fn_name(args...)` concurrently (`spawn`) and returns its thread ID `tid`."
  ),
  "thread.join": fmtBuiltin(
    "thread.join(tid)",
    "Thread Built-in",
    "i64",
    "Blocks the calling thread at a GC safepoint until thread `tid` finishes (`join`) and returns its return value."
  ),
  "thread.yield": fmtBuiltin(
    "thread.yield()",
    "Thread Built-in",
    "void",
    "Checks for pending stop-the-world GC safepoints and hints the OS scheduler to yield the current thread (`yield`)."
  ),
  "mutex.new": fmtBuiltin(
    "mutex.new()",
    "Sync Built-in",
    "mid (i64)",
    "Allocates a new VM mutex (`mutexnew`) and returns its mutex ID `mid`."
  ),
  "mutex.lock": fmtBuiltin(
    "mutex.lock(mid)",
    "Sync Built-in",
    "void",
    "Acquires mutex `mid` (`mutexlock`), parking the thread safely for GC while blocked."
  ),
  "mutex.unlock": fmtBuiltin(
    "mutex.unlock(mid)",
    "Sync Built-in",
    "void",
    "Releases mutex `mid` (`mutexunlock`)."
  ),
};

export const XAP_NAMESPACE_DOCS: Record<string, string> = {
  gc: [
    "**`gc`** · *Built-in Garbage Collector Namespace*",
    "",
    "Provides mark-and-sweep heap operations: `gc.alloc`, `gc.free`, `gc.read`, `gc.write`, `gc.read8`, `gc.write8`, `gc.len`, `gc.collect`, `gc.live`, `gc.str`, `gc.print`, `gc.prints`.",
  ].join("\n"),
  fs: [
    "**`fs`** · *Built-in File I/O Namespace*",
    "",
    "Provides heap-backed file operations: `fs.read` and `fs.write`.",
  ].join("\n"),
  thread: [
    "**`thread`** · *Built-in Threading Namespace*",
    "",
    "Provides OS thread concurrency: `thread.spawn`, `thread.join`, and `thread.yield`.",
  ].join("\n"),
  mutex: [
    "**`mutex`** · *Built-in Synchronization Namespace*",
    "",
    "Provides mutual exclusion primitives: `mutex.new`, `mutex.lock`, and `mutex.unlock`.",
  ].join("\n"),
};

export const XAP_MACRO_DOCS: Record<string, string> = {
  include: fmtMacro(
    '#[include("relative/path.xap")]',
    "File Macro",
    "Loads and merges another `.xap` file relative to the current file, **deduplicating** repeated includes."
  ),
  const: fmtMacro(
    "#[const(NAME, expr)]",
    "File Macro",
    "Evaluates integer constant expression `expr` at compile time and binds it to `NAME`."
  ),
  entry: fmtMacro(
    "#[entry(fn_name)]",
    "File Macro",
    "Overrides the default `main` entry point. *May only appear once per program.*"
  ),
  target: fmtMacro(
    "#[target(xvm | xasm)]",
    "File Macro",
    "Sets the default backend output target (`xvm` bytecode or `xasm` assembly) when `--target` is omitted."
  ),
  memory: fmtMacro(
    "#[memory(bytes)]",
    "File Macro",
    "Configures the VM linear byte memory size (`bytes`). Must be non-negative and within `u32` range."
  ),
  stack: fmtMacro(
    "#[stack(depth)]",
    "File Macro",
    "Configures the VM maximum call stack depth (`depth >= 1`)."
  ),
  feature: fmtMacro(
    "#[feature(asserts)]",
    "File Macro",
    "Enables optional language features such as `asserts` (making `assert(...)` trap on failure)."
  ),
  trace: fmtMacro(
    "#[trace]",
    "Function Macro",
    "Prepends a runtime `-> fn_name(args...)` trace print to *stdout* whenever this function is entered."
  ),
  deprecated: fmtMacro(
    '#[deprecated("reason")]',
    "Function Macro",
    "Marks the following `fn` as deprecated; emits compile warnings at every call site."
  ),
};

export const XASM_INSTRUCTION_DOCS: Record<string, string> = {
  halt: fmtInstr("halt", "0 (0x00)", "->", "Stack & Control", "Terminates execution of the current thread with exit code `0`."),
  push: fmtInstr("push <i64 | data_label>", "1 (0x01)", "-> v", "Stack", "Pushes an `i64` immediate or the data-segment base `addr` of `data_label` onto the operand stack."),
  pushs: fmtInstr("pushs <data_label>", "Pseudo -> push addr; push len", "-> addr len", "Pseudo-instruction", "Expands to **two** `push` instructions pushing `addr` followed by byte `len` of `data_label`."),
  pop: fmtInstr("pop", "2 (0x02)", "v ->", "Stack", "Discards the top value on the operand stack."),
  dup: fmtInstr("dup", "3 (0x03)", "v -> v v", "Stack", "Duplicates the top stack value."),
  swap: fmtInstr("swap", "4 (0x04)", "a b -> b a", "Stack", "Exchanges the top two stack values."),
  add: fmtInstr("add", "5 (0x05)", "a b -> a+b", "Arithmetic", "Pops `b` then `a` and pushes wrapping sum `a + b`."),
  sub: fmtInstr("sub", "6 (0x06)", "a b -> a-b", "Arithmetic", "Pops `b` then `a` and pushes wrapping difference `a - b`."),
  mul: fmtInstr("mul", "7 (0x07)", "a b -> a*b", "Arithmetic", "Pops `b` then `a` and pushes wrapping product `a * b`."),
  div: fmtInstr("div", "8 (0x08)", "a b -> a/b", "Arithmetic", "Pops `b` then `a` and pushes signed quotient `a / b`. *Traps on division by zero.*"),
  mod: fmtInstr("mod", "9 (0x09)", "a b -> a%b", "Arithmetic", "Pops `b` then `a` and pushes signed remainder `a % b`. *Traps on division by zero.*"),
  eq: fmtInstr("eq", "10 (0x0a)", "a b -> 0|1", "Comparison", "Pops `b` then `a`; pushes `1` if `a == b`, else `0`."),
  lt: fmtInstr("lt", "11 (0x0b)", "a b -> 0|1", "Comparison", "Pops `b` then `a`; pushes `1` if `a < b`, else `0`."),
  gt: fmtInstr("gt", "12 (0x0c)", "a b -> 0|1", "Comparison", "Pops `b` then `a`; pushes `1` if `a > b`, else `0`."),
  not: fmtInstr("not", "13 (0x0d)", "a -> 0|1", "Logic", "Pops `a`; pushes `1` if `a == 0`, else `0`."),
  jmp: fmtInstr("jmp <label>", "14 (0x0e)", "->", "Control Flow", "Unconditionally jumps to code `label`."),
  jz: fmtInstr("jz <label>", "15 (0x0f)", "cond ->", "Control Flow", "Pops `cond`; jumps to code `label` if `cond == 0`."),
  jnz: fmtInstr("jnz <label>", "16 (0x10)", "cond ->", "Control Flow", "Pops `cond`; jumps to code `label` if `cond != 0`."),
  call: fmtInstr("call <label> <argc>", "17 (0x11)", "a0..an -> ret", "Control Flow", "Pops `argc` arguments into a new call frame's locals `0..argc-1` and jumps to `label`."),
  ret: fmtInstr("ret", "18 (0x12)", "ret -> ret", "Control Flow", "Pops the current call frame and returns the top stack value to the caller (*or exits a spawned thread*)."),
  load: fmtInstr("load <slot>", "19 (0x13)", "-> v", "Locals", "Pushes the `i64` value stored in local slot `slot` of the current frame."),
  store: fmtInstr("store <slot>", "20 (0x14)", "v ->", "Locals", "Pops `v` and stores it into local slot `slot` (*auto-grows frame locals if needed*)."),
  ld8: fmtInstr("ld8", "21 (0x15)", "addr -> byte", "Linear Memory", "Pops `addr` and pushes the unsigned byte `memory[addr]` (`0..255`)."),
  st8: fmtInstr("st8", "22 (0x16)", "addr val ->", "Linear Memory", "Pops `val` then `addr` and writes `val as u8` to `memory[addr]`."),
  print: fmtInstr("print", "23 (0x17)", "v ->", "Output", "Pops `v` and prints it as a decimal signed integer to output."),
  prints: fmtInstr("prints", "24 (0x18)", "addr len ->", "Output", "Pops `len` then `addr` and prints `memory[addr..addr+len]` as UTF-8 text."),
  loadg: fmtInstr("loadg <slot>", "25 (0x19)", "-> v", "Globals", "Pushes the `i64` value in shared global slot `slot`."),
  storeg: fmtInstr("storeg <slot>", "26 (0x1a)", "v ->", "Globals", "Pops `v` and stores it into shared global slot `slot`."),
  refl: fmtInstr("refl <slot>", "27 (0x1b)", "-> ref", "References", "Pushes an encoded reference pointing to local slot `slot` in the current frame (*pass-by-reference*)."),
  refg: fmtInstr("refg <slot>", "28 (0x1c)", "-> ref", "References", "Pushes an encoded reference pointing to shared global slot `slot`."),
  loadr: fmtInstr("loadr", "29 (0x1d)", "ref -> v", "References", "Pops `ref` and pushes the dereferenced `i64` value (*traps on dangling local frames*)."),
  storer: fmtInstr("storer", "30 (0x1e)", "ref v ->", "References", "Pops `v` then `ref` and writes `v` through `ref`."),
  alloc: fmtInstr("alloc", "31 (0x1f)", "size -> handle", "GC Heap", "Pops `size` bytes, allocates a zeroed GC block, pushes its rooted `handle`, and runs auto-GC if threshold reached."),
  free: fmtInstr("free", "32 (0x20)", "handle ->", "GC Heap", "Pops `handle` and explicitly frees the heap block."),
  hload8: fmtInstr("hload8", "33 (0x21)", "handle offset -> byte", "GC Heap", "Pops `offset` then `handle` and pushes unsigned byte `block[offset]`."),
  hstore8: fmtInstr("hstore8", "34 (0x22)", "handle offset val ->", "GC Heap", "Pops `val`, `offset`, `handle` and writes `val as u8` to `block[offset]`."),
  hload64: fmtInstr("hload64", "35 (0x23)", "handle offset -> val", "GC Heap", "Pops `offset` then `handle` and pushes little-endian `i64` from `block[offset..offset+8]`."),
  hstore64: fmtInstr("hstore64", "36 (0x24)", "handle offset val ->", "GC Heap", "Pops `val`, `offset`, `handle` and writes little-endian `val` to `block[offset..offset+8]`."),
  hlen: fmtInstr("hlen", "37 (0x25)", "handle -> len", "GC Heap", "Pops `handle` and pushes the block's byte length."),
  gccollect: fmtInstr("gccollect", "38 (0x26)", "-> freed", "GC Heap", "Runs a stop-the-world **mark-and-sweep** collection across all active threads and pushes the freed block count."),
  gclive: fmtInstr("gclive", "39 (0x27)", "-> count", "GC Heap", "Pushes the count of currently live GC heap blocks."),
  spawn: fmtInstr("spawn <label> <argc>", "40 (0x28)", "a0..an -> tid", "Threading", "Pops `argc` arguments into a new OS thread starting at `label` and pushes its `tid`."),
  join: fmtInstr("join", "41 (0x29)", "tid -> ret", "Threading", "Pops `tid`, parks for GC while waiting for thread completion, and pushes the child's return value."),
  yield: fmtInstr("yield", "42 (0x2a)", "->", "Threading", "Polls the GC safepoint and calls `thread::yield_now()`."),
  mutexnew: fmtInstr("mutexnew", "43 (0x2b)", "-> mid", "Synchronization", "Creates a new VM mutex and pushes its mutex ID `mid`."),
  mutexlock: fmtInstr("mutexlock", "44 (0x2c)", "mid ->", "Synchronization", "Pops `mid` and locks the mutex (*parking safely for GC while blocked*)."),
  mutexunlock: fmtInstr("mutexunlock", "45 (0x2d)", "mid ->", "Synchronization", "Pops `mid` and unlocks the mutex."),
  hprints: fmtInstr("hprints", "46 (0x2e)", "handle offset len ->", "GC Heap & Output", "Pops `len`, `offset`, `handle` and prints `block[offset..offset+len]` as UTF-8 lossy text."),
  hfromdata: fmtInstr("hfromdata", "47 (0x2f)", "addr len -> handle", "GC Heap", "Pops `len`, `addr` and allocates a GC block initialized with `memory[addr..addr+len]`."),
  fileread: fmtInstr("fileread", "48 (0x30)", "path_handle -> data_handle | 0", "File I/O", "Pops UTF-8 path `path_handle`, reads file bytes (parked for GC) into a new GC block, or pushes `0` on error."),
  filewrite: fmtInstr("filewrite", "49 (0x31)", "path_handle data_handle -> ok", "File I/O", "Pops `data_handle`, `path_handle`, writes bytes to disk (parked for GC), and pushes `1` on success or `0` on failure."),
};

export const XASM_DIRECTIVE_DOCS: Record<string, string> = {
  ".data": fmtDirective(
    '.data\nlabel: "text"',
    "Switches the assembler into the **data segment**, where `label: \"...\"` entries pack bytes sequentially."
  ),
  ".code": fmtDirective(
    ".code",
    "Switches the assembler into the **code segment** (*default segment at start of file*)."
  ),
  ".entry": fmtDirective(
    ".entry <label>",
    "Sets the VM starting instruction pointer (`pc`) to code `label` (*defaults to instruction `0` if omitted*)."
  ),
  ".memory": fmtDirective(
    ".memory <u32_bytes>",
    "Sets the minimum linear byte memory size allocated by the VM on startup (*defaults to `4096`*)."
  ),
  ".stack": fmtDirective(
    ".stack <u32_depth>",
    "Sets the maximum call-frame depth enforced by the VM (`>= 1`, *defaults to `1024`*)."
  ),
};

function isIdentChar(ch: string): boolean {
  return (
    (ch >= "a" && ch <= "z") ||
    (ch >= "A" && ch <= "Z") ||
    (ch >= "0" && ch <= "9") ||
    ch === "_"
  );
}

/**
 * Returns `true` if `charPos` sits inside a double-quoted string or line comment.
 */
export function isInsideStringOrComment(
  lineText: string,
  charPos: number,
  commentMode: "slash" | "semicolon"
): boolean {
  let inStr = false;
  let escaped = false;

  for (let i = 0; i < lineText.length; i++) {
    const ch = lineText[i];
    if (escaped) {
      escaped = false;
      if (i === charPos) {
        return true;
      }
      continue;
    }
    if (inStr) {
      if (i === charPos) {
        return true;
      }
      if (ch === "\\") {
        escaped = true;
      } else if (ch === '"') {
        inStr = false;
      }
      continue;
    }
    if (ch === '"') {
      if (i === charPos) {
        return true;
      }
      inStr = true;
      continue;
    }
    if (commentMode === "semicolon" && ch === ";") {
      return charPos >= i;
    }
    if (
      commentMode === "slash" &&
      ch === "/" &&
      lineText[i + 1] === "/"
    ) {
      return charPos >= i;
    }
  }
  return inStr;
}

function identAt(lineText: string, pos: number): { word: string; start: number; end: number } | undefined {
  let idx = pos;
  if (idx >= lineText.length || !isIdentChar(lineText[idx])) {
    if (idx > 0 && isIdentChar(lineText[idx - 1])) {
      idx--;
    } else {
      return undefined;
    }
  }
  let start = idx;
  while (start > 0 && isIdentChar(lineText[start - 1])) {
    start--;
  }
  let end = idx + 1;
  while (end < lineText.length && isIdentChar(lineText[end])) {
    end++;
  }
  return { word: lineText.slice(start, end), start, end };
}

export function getXapHover(lineText: string, charPos: number): HoverResult | undefined {
  if (isInsideStringOrComment(lineText, charPos, "slash")) {
    return undefined;
  }

  // Allow hovering right on `.` inside `gc.alloc`
  let lookupPos = charPos;
  if (
    lineText[charPos] === "." &&
    charPos + 1 < lineText.length &&
    isIdentChar(lineText[charPos + 1])
  ) {
    lookupPos = charPos + 1;
  }

  const tok = identAt(lineText, lookupPos);
  if (!tok) {
    return undefined;
  }

  // Macro `#[name(...)]`
  let before = tok.start - 1;
  while (before >= 0 && (lineText[before] === " " || lineText[before] === "\t")) {
    before--;
  }
  if (before >= 1 && lineText[before] === "[" && lineText[before - 1] === "#") {
    const doc = XAP_MACRO_DOCS[tok.word];
    return doc ? { markdown: doc, start: tok.start, end: tok.end } : undefined;
  }

  // Namespaced member (`ns.member`, hovered on `member`)
  if (tok.start >= 2 && lineText[tok.start - 1] === ".") {
    const nsTok = identAt(lineText, tok.start - 2);
    if (nsTok && nsTok.end === tok.start - 1) {
      const full = `${nsTok.word}.${tok.word}`;
      const doc = XAP_BUILTIN_DOCS[full];
      if (doc) {
        return { markdown: doc, start: nsTok.start, end: tok.end };
      }
    }
  }

  // Namespaced prefix (`ns.member`, hovered on `ns`)
  if (tok.end + 1 < lineText.length && lineText[tok.end] === ".") {
    const memTok = identAt(lineText, tok.end + 1);
    if (memTok && memTok.start === tok.end + 1) {
      const full = `${tok.word}.${memTok.word}`;
      const doc = XAP_BUILTIN_DOCS[full];
      if (doc) {
        return { markdown: doc, start: tok.start, end: memTok.end };
      }
    }
  }

  // Standalone built-in or namespace
  const doc = XAP_BUILTIN_DOCS[tok.word] ?? XAP_NAMESPACE_DOCS[tok.word];
  return doc ? { markdown: doc, start: tok.start, end: tok.end } : undefined;
}

export function getXasmHover(lineText: string, charPos: number): HoverResult | undefined {
  if (isInsideStringOrComment(lineText, charPos, "semicolon")) {
    return undefined;
  }

  // Find comment cutoff outside quotes
  let codeEnd = lineText.length;
  {
    let inStr = false;
    let esc = false;
    for (let i = 0; i < lineText.length; i++) {
      const ch = lineText[i];
      if (esc) {
        esc = false;
      } else if (inStr) {
        if (ch === "\\") esc = true;
        else if (ch === '"') inStr = false;
      } else if (ch === '"') {
        inStr = true;
      } else if (ch === ";") {
        codeEnd = i;
        break;
      }
    }
  }

  let i = 0;
  while (i < codeEnd && (lineText[i] === " " || lineText[i] === "\t")) {
    i++;
  }
  if (i >= codeEnd) {
    return undefined;
  }

  // Directive check (`.data`, `.code`, `.entry`, `.memory`, `.stack`)
  if (lineText[i] === ".") {
    let dirEnd = i + 1;
    while (dirEnd < codeEnd && lineText[dirEnd] !== " " && lineText[dirEnd] !== "\t") {
      dirEnd++;
    }
    const word = lineText.slice(i, dirEnd);
    const doc = XASM_DIRECTIVE_DOCS[word];
    if (doc && charPos >= i && charPos <= dirEnd) {
      return { markdown: doc, start: i, end: dirEnd };
    }
    return undefined;
  }

  // Skip optional leading `label:`
  let stmtStart = i;
  for (let scan = i; scan < codeEnd; scan++) {
    const ch = lineText[scan];
    if (ch === ":") {
      stmtStart = scan + 1;
      break;
    }
    if (ch === " " || ch === "\t" || ch === '"') {
      break;
    }
  }

  while (stmtStart < codeEnd && (lineText[stmtStart] === " " || lineText[stmtStart] === "\t")) {
    stmtStart++;
  }
  if (stmtStart >= codeEnd) {
    return undefined;
  }

  let mnEnd = stmtStart;
  while (mnEnd < codeEnd && lineText[mnEnd] !== " " && lineText[mnEnd] !== "\t") {
    mnEnd++;
  }

  if (charPos < stmtStart || charPos > mnEnd) {
    return undefined;
  }

  const mnemonic = lineText.slice(stmtStart, mnEnd).toLowerCase();
  const doc = XASM_INSTRUCTION_DOCS[mnemonic];
  return doc ? { markdown: doc, start: stmtStart, end: mnEnd } : undefined;
}
