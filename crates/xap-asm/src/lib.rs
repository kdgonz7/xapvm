//! Two-pass assembler for `.xasm` text into [`xap_vm::Program`].

use std::collections::HashMap;
use std::fmt;

use xap_vm::{Instr, Program, DEFAULT_CALL_DEPTH, DEFAULT_MEM_SIZE};

/// Error returned by [`assemble`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsmError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for AsmError {}

fn err(line: usize, msg: impl Into<String>) -> AsmError {
    AsmError {
        line,
        message: msg.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Code,
    Data,
}

#[derive(Debug, Clone, Copy)]
struct DataSlice {
    addr: u32,
    len: u32,
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '.' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

/// Strip `;` comments outside double-quoted string literals.
fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;

    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == ';' {
            return &line[..idx];
        }
    }
    line
}

/// Parses a string literal in XAssembly. Handles standard escape sequences.
fn parse_string_literal(s: &str, line: usize) -> Result<Vec<u8>, AsmError> {
    let s = s.trim();
    if !s.starts_with('"') || !s.ends_with('"') || s.len() < 2 {
        return Err(err(line, "expected double-quoted string literal"));
    }
    let inner = &s[1..s.len() - 1];
    let bytes = inner.as_bytes();

    let mut out = Vec::new();
    let mut i = 0;


    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 1;
            if i >= bytes.len() {
                return Err(err(line, "unterminated escape sequence in string literal"));
            }
            match bytes[i] {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'\\' => out.push(b'\\'),
                b'"' => out.push(b'"'),
                b'0' => out.push(0),
                b'x' => {
                    if i + 2 >= bytes.len() {
                        return Err(err(line, "incomplete \\xHH escape in string literal"));
                    }
                    let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                        .map_err(|_| err(line, "invalid hex escape"))?;
                    let val = u8::from_str_radix(hex, 16)
                        .map_err(|_| err(line, format!("invalid hex escape \\x{hex}")))?;
                    out.push(val);
                    i += 2;
                }
                other => {
                    return Err(err(
                        line,
                        format!("unknown escape sequence \\{}", other as char),
                    ));
                }
            }
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// Split a potential label string from "A: B" into a Result containing a `label` and `rest` (of file content)
fn split_label(s: &str, line: usize) -> Result<(Option<&str>, &str), AsmError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok((None, ""));
    }
    let mut in_str = false;
    let mut escaped = false;
    let mut colon_pos = None;
    for (idx, ch) in trimmed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_str {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == ':' {
            colon_pos = Some(idx);
            break;
        } else if ch.is_whitespace() {
            break;
        }
    }

    // if we have a colon position
    if let Some(pos) = colon_pos {
        let label = trimmed[..pos].trim();
        if !is_valid_ident(label) {
            return Err(err(line, format!("invalid label name `{label}`")));
        }
        let rest = trimmed[pos + 1..].trim();
        Ok((Some(label), rest))
    } else {
        Ok((None, trimmed))
    }
}

fn parse_directive_u32(rest: &str, directive: &str, line: usize) -> Result<u32, AsmError> {
    let val_str = rest.trim();
    if val_str.is_empty() {
        return Err(err(
            line,
            format!("{directive} requires an integer operand"),
        ));
    }
    val_str.parse::<u32>().map_err(|_| {
        err(
            line,
            format!("invalid u32 value `{val_str}` for {directive}"),
        )
    })
}

/// Assemble `.xasm` assembly source into a [`Program`].
pub fn assemble(src: &str) -> Result<Program, AsmError> {
    let mut data = Vec::new();
    let mut data_labels: HashMap<String, DataSlice> = HashMap::new();
    let mut code_labels: HashMap<String, u32> = HashMap::new();
    let mut code_lines: Vec<(usize, String)> = Vec::new();
    let mut entry_label: Option<(usize, String)> = None;
    let mut memory: Option<u32> = None;
    let mut stack: Option<u32> = None;

    // Pass 1: collect directives, data, labels, and instruction offsets
    let mut section = Section::Code;
    let mut pc: u32 = 0;

    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let clean = strip_comment(raw_line).trim();
        if clean.is_empty() {
            continue;
        }

        if clean == ".data" {
            section = Section::Data;
            continue;
        }
        if clean == ".code" {
            section = Section::Code;
            continue;
        }
        if let Some(rest) = clean.strip_prefix(".entry") {
            let rest = rest.trim();
            if rest.is_empty() {
                return Err(err(line_no, ".entry requires a label name"));
            }
            if entry_label.is_some() {
                return Err(err(line_no, "duplicate .entry directive"));
            }
            entry_label = Some((line_no, rest.to_string()));
            continue;
        }
        if let Some(rest) = clean.strip_prefix(".memory") {
            if memory.is_some() {
                return Err(err(line_no, "duplicate .memory directive"));
            }
            memory = Some(parse_directive_u32(rest, ".memory", line_no)?);
            continue;
        }
        if let Some(rest) = clean.strip_prefix(".stack") {
            if stack.is_some() {
                return Err(err(line_no, "duplicate .stack directive"));
            }
            let val = parse_directive_u32(rest, ".stack", line_no)?;
            if val == 0 {
                return Err(err(line_no, ".stack must be at least 1"));
            }
            stack = Some(val);
            continue;
        }

        match section {
            Section::Data => {
                let (lbl, rest) = split_label(clean, line_no)?;
                let lbl = lbl.ok_or_else(|| {
                    err(line_no, "data entries must have the form `label: \"...\"`")
                })?;
                if data_labels.contains_key(lbl) {
                    return Err(err(line_no, format!("duplicate data label `{lbl}`")));
                }
                let bytes = parse_string_literal(rest, line_no)?;
                let addr = u32::try_from(data.len())
                    .map_err(|_| err(line_no, "data segment exceeds u32::MAX"))?;
                let len = u32::try_from(bytes.len())
                    .map_err(|_| err(line_no, "string exceeds u32::MAX"))?;
                data.extend_from_slice(&bytes);
                data_labels.insert(lbl.to_string(), DataSlice { addr, len });
            }
            Section::Code => {
                let (lbl, rest) = split_label(clean, line_no)?;
                if let Some(lbl) = lbl {
                    if code_labels.contains_key(lbl) {
                        return Err(err(line_no, format!("duplicate code label `{lbl}`")));
                    }
                    code_labels.insert(lbl.to_string(), pc);
                }
                if !rest.is_empty() {
                    let tokens: Vec<&str> = rest.split_whitespace().collect();
                    let op = tokens[0].to_ascii_lowercase();
                    let count = if op == "pushs" { 2 } else { 1 };
                    pc = pc
                        .checked_add(count)
                        .ok_or_else(|| err(line_no, "code size overflow"))?;
                    code_lines.push((line_no, rest.to_string()));
                }
            }
        }
    }

    let entry = match entry_label {
        None => 0,
        Some((line_no, name)) => *code_labels
            .get(&name)
            .ok_or_else(|| err(line_no, format!("unknown entry label `{name}`")))?,
    };

    // Pass 2: emit instructions
    let mut code = Vec::with_capacity(pc as usize);
    for (line_no, stmt) in code_lines {
        let parts: Vec<&str> = stmt.split_whitespace().collect();
        let mnemonic = parts[0].to_ascii_lowercase();
        let args = &parts[1..];

        let expect_argc = |expected: usize| -> Result<(), AsmError> {
            if args.len() != expected {
                Err(err(
                    line_no,
                    format!(
                        "instruction `{mnemonic}` expects {expected} argument(s), got {}",
                        args.len()
                    ),
                ))
            } else {
                Ok(())
            }
        };

        let resolve_code_label = |name: &str| -> Result<u32, AsmError> {
            code_labels
                .get(name)
                .copied()
                .ok_or_else(|| err(line_no, format!("unknown code label `{name}`")))
        };

        match mnemonic.as_str() {
            "halt" => {
                expect_argc(0)?;
                code.push(Instr::Halt);
            }
            "push" => {
                expect_argc(1)?;
                
                if let Ok(val) = args[0].parse::<i64>() {
                    code.push(Instr::Push(val));
                } else if let Some(slice) = data_labels.get(args[0]) {
                    code.push(Instr::Push(i64::from(slice.addr)));
                } else {
                    return Err(err(
                        line_no,
                        format!("invalid integer or unknown data label `{}`", args[0]),
                    ));
                }
            }
            "pushs" => {
                expect_argc(1)?;
                let slice = data_labels
                    .get(args[0])
                    .ok_or_else(|| err(line_no, format!("unknown data label `{}`", args[0])))?;
                code.push(Instr::Push(i64::from(slice.addr)));
                code.push(Instr::Push(i64::from(slice.len)));
            }
            "pop" => {
                expect_argc(0)?;
                code.push(Instr::Pop);
            }
            "dup" => {
                expect_argc(0)?;
                code.push(Instr::Dup);
            }
            "swap" => {
                expect_argc(0)?;
                code.push(Instr::Swap);
            }
            "add" => {
                expect_argc(0)?;
                code.push(Instr::Add);
            }
            "sub" => {
                expect_argc(0)?;
                code.push(Instr::Sub);
            }
            "mul" => {
                expect_argc(0)?;
                code.push(Instr::Mul);
            }
            "div" => {
                expect_argc(0)?;
                code.push(Instr::Div);
            }
            "mod" => {
                expect_argc(0)?;
                code.push(Instr::Mod);
            }
            "eq" => {
                expect_argc(0)?;
                code.push(Instr::Eq);
            }
            "lt" => {
                expect_argc(0)?;
                code.push(Instr::Lt);
            }
            "gt" => {
                expect_argc(0)?;
                code.push(Instr::Gt);
            }
            "not" => {
                expect_argc(0)?;
                code.push(Instr::Not);
            }
            "jmp" => {
                expect_argc(1)?;
                code.push(Instr::Jmp(resolve_code_label(args[0])?));
            }
            "jz" => {
                expect_argc(1)?;
                code.push(Instr::Jz(resolve_code_label(args[0])?));
            }
            "jnz" => {
                expect_argc(1)?;
                code.push(Instr::Jnz(resolve_code_label(args[0])?));
            }
            "call" => {
                expect_argc(2)?;
                let target = resolve_code_label(args[0])?;
                let argc: u8 = args[1]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid argc `{}`", args[1])))?;
                code.push(Instr::Call(target, argc));
            }
            "ret" => {
                expect_argc(0)?;
                code.push(Instr::Ret);
            }
            "load" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid local slot `{}`", args[0])))?;
                code.push(Instr::Load(slot));
            }
            "store" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid local slot `{}`", args[0])))?;
                code.push(Instr::Store(slot));
            }
            "ld8" => {
                expect_argc(0)?;
                code.push(Instr::Ld8);
            }
            "st8" => {
                expect_argc(0)?;
                code.push(Instr::St8);
            }
            "print" => {
                expect_argc(0)?;
                code.push(Instr::Print);
            }
            "prints" => {
                expect_argc(0)?;
                code.push(Instr::PrintS);
            }
            "loadg" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid global slot `{}`", args[0])))?;
                code.push(Instr::LoadG(slot));
            }
            "storeg" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid global slot `{}`", args[0])))?;
                code.push(Instr::StoreG(slot));
            }
            "refl" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid local slot `{}`", args[0])))?;
                code.push(Instr::RefLocal(slot));
            }
            "refg" => {
                expect_argc(1)?;
                let slot: u16 = args[0]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid global slot `{}`", args[0])))?;
                code.push(Instr::RefGlobal(slot));
            }
            "loadr" => {
                expect_argc(0)?;
                code.push(Instr::LoadRef);
            }
            "storer" => {
                expect_argc(0)?;
                code.push(Instr::StoreRef);
            }
            "alloc" => {
                expect_argc(0)?;
                code.push(Instr::Alloc);
            }
            "free" => {
                expect_argc(0)?;
                code.push(Instr::Free);
            }
            "hload8" => {
                expect_argc(0)?;
                code.push(Instr::HLoad8);
            }
            "hstore8" => {
                expect_argc(0)?;
                code.push(Instr::HStore8);
            }
            "hload64" => {
                expect_argc(0)?;
                code.push(Instr::HLoad64);
            }
            "hstore64" => {
                expect_argc(0)?;
                code.push(Instr::HStore64);
            }
            "hlen" => {
                expect_argc(0)?;
                code.push(Instr::HLen);
            }
            "gccollect" => {
                expect_argc(0)?;
                code.push(Instr::GcCollect);
            }
            "gclive" => {
                expect_argc(0)?;
                code.push(Instr::GcLive);
            }
            "spawn" => {
                expect_argc(2)?;
                let target = resolve_code_label(args[0])?;
                let argc: u8 = args[1]
                    .parse()
                    .map_err(|_| err(line_no, format!("invalid argc `{}`", args[1])))?;
                code.push(Instr::Spawn(target, argc));
            }
            "join" => {
                expect_argc(0)?;
                code.push(Instr::Join);
            }
            "yield" => {
                expect_argc(0)?;
                code.push(Instr::Yield);
            }
            "mutexnew" => {
                expect_argc(0)?;
                code.push(Instr::MutexNew);
            }
            "mutexlock" => {
                expect_argc(0)?;
                code.push(Instr::MutexLock);
            }
            "mutexunlock" => {
                expect_argc(0)?;
                code.push(Instr::MutexUnlock);
            }
            "hprints" => {
                expect_argc(0)?;
                code.push(Instr::HPrintS);
            }
            "hfromdata" => {
                expect_argc(0)?;
                code.push(Instr::HFromData);
            }
            "fileread" => {
                expect_argc(0)?;
                code.push(Instr::FileRead);
            }
            "filewrite" => {
                expect_argc(0)?;
                code.push(Instr::FileWrite);
            }
            other => {
                return Err(err(line_no, format!("unknown instruction `{other}`")));
            }
        }
    }

    Ok(Program {
        data,
        code,
        entry,
        memory: memory.unwrap_or(DEFAULT_MEM_SIZE),
        max_call_depth: stack.unwrap_or(DEFAULT_CALL_DEPTH),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use xap_vm::{disasm::disassemble, Vm};

    #[test]
    fn assemble_labels_and_crlf() {
        let src = ".data\r\nmsg: \"hi\\n\"\r\n.code\r\n.entry start\r\nstart:\r\n  pushs msg\r\n  prints\r\n  push 2\r\n  call dbl 1\r\n  print\r\n  halt\r\ndbl:\r\n  load 0\r\n  dup\r\n  add\r\n  ret\r\n";
        let prog = assemble(src).unwrap();
        let mut vm = Vm::new(&prog);
        let mut out = Vec::new();
        vm.run(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "hi\n4");

        let dis = disassemble(&prog);
        let prog2 = assemble(&dis).unwrap();
        let mut vm2 = Vm::new(&prog2);
        let mut out2 = Vec::new();
        vm2.run(&mut out2).unwrap();
        assert_eq!(String::from_utf8(out2).unwrap(), "hi\n4");
    }

    #[test]
    fn memory_and_stack_directives_and_disasm_roundtrip() {
        let src = ".code\n.memory 4096\n.stack 128\n.entry main\nmain:\n push 7\n print\n halt\n";
        let prog = assemble(src).unwrap();
        assert_eq!(prog.memory, 4096);
        assert_eq!(prog.max_call_depth, 128);

        let dis = disassemble(&prog);
        assert!(dis.contains(".memory 4096"));
        assert!(dis.contains(".stack 128"));
        let prog2 = assemble(&dis).unwrap();
        assert_eq!(prog2, prog);

        assert!(assemble(".code\n.stack 0\nhalt\n").is_err());
        assert!(assemble(".code\n.memory nope\nhalt\n").is_err());
        assert!(assemble(".code\n.memory 10\n.memory 20\nhalt\n").is_err());
    }

    #[test]
    fn unknown_and_duplicate_labels() {
        let bad_jmp = ".code\n jmp nowhere\n halt\n";
        assert!(assemble(bad_jmp).is_err());

        let dup_lbl = ".code\na:\n halt\na:\n halt\n";
        assert!(assemble(dup_lbl).is_err());
    }
}
