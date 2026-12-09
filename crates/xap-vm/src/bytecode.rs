//! Binary encoding and decoding for `.xvm` bytecode files.
//!
//! Version 2 layout (all multi-byte integers are little-endian):
//! - Magic: `b"XVM"` (3 bytes)
//! - Version: `u8` (`VERSION = 2`)
//! - Memory size: `u32` (v2+)
//! - Max call depth: `u32` (v2+)
//! - Data length: `u32` followed by `data_len` raw bytes
//! - Entry index: `u32`
//! - Instruction count: `u32` followed by encoded instructions
//!
//! Version 1 files omit the memory size and max call depth fields and are decoded
//! with [`DEFAULT_MEM_SIZE`] and [`DEFAULT_CALL_DEPTH`].

use std::fmt;

use super::{Instr, Program, DEFAULT_CALL_DEPTH, DEFAULT_MEM_SIZE};

/// 3-byte magic header for `.xvm` files.
pub const MAGIC: &[u8; 3] = b"XVM";

/// Current bytecode format version.
pub const VERSION: u8 = 2;

/// Errors returned while decoding `.xvm` bytecode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    BadMagic,
    UnsupportedVersion(u8),
    UnexpectedEof,
    UnknownOpcode(u8),
    TrailingBytes,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::BadMagic => write!(f, "invalid magic bytes (expected XVM)"),
            DecodeError::UnsupportedVersion(v) => write!(f, "unsupported bytecode version {v}"),
            DecodeError::UnexpectedEof => write!(f, "unexpected end of bytecode"),
            DecodeError::UnknownOpcode(op) => write!(f, "unknown opcode 0x{op:02x}"),
            DecodeError::TrailingBytes => write!(f, "unexpected trailing bytes after code"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Encode a [`Program`] into the `.xvm` v2 binary bytecode format.
pub fn encode(program: &Program) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);

    out.extend_from_slice(&program.memory.to_le_bytes());
    out.extend_from_slice(&program.max_call_depth.to_le_bytes());

    let data_len = u32::try_from(program.data.len()).expect("data segment exceeds u32::MAX");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&program.data);

    out.extend_from_slice(&program.entry.to_le_bytes());
    let code_len = u32::try_from(program.code.len()).expect("code length exceeds u32::MAX");
    out.extend_from_slice(&code_len.to_le_bytes());

    for instr in &program.code {
        match *instr {
            Instr::Halt => out.push(0),
            Instr::Push(v) => {
                out.push(1);
                out.extend_from_slice(&v.to_le_bytes());
            }
            Instr::Pop => out.push(2),
            Instr::Dup => out.push(3),
            Instr::Swap => out.push(4),
            Instr::Add => out.push(5),
            Instr::Sub => out.push(6),
            Instr::Mul => out.push(7),
            Instr::Div => out.push(8),
            Instr::Mod => out.push(9),
            Instr::Eq => out.push(10),
            Instr::Lt => out.push(11),
            Instr::Gt => out.push(12),
            Instr::Not => out.push(13),
            Instr::Jmp(addr) => {
                out.push(14);
                out.extend_from_slice(&addr.to_le_bytes());
            }
            Instr::Jz(addr) => {
                out.push(15);
                out.extend_from_slice(&addr.to_le_bytes());
            }
            Instr::Jnz(addr) => {
                out.push(16);
                out.extend_from_slice(&addr.to_le_bytes());
            }
            Instr::Call(addr, argc) => {
                out.push(17);
                out.extend_from_slice(&addr.to_le_bytes());
                out.push(argc);
            }
            Instr::Ret => out.push(18),
            Instr::Load(slot) => {
                out.push(19);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::Store(slot) => {
                out.push(20);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::Ld8 => out.push(21),
            Instr::St8 => out.push(22),
            Instr::Print => out.push(23),
            Instr::PrintS => out.push(24),
            Instr::LoadG(slot) => {
                out.push(25);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::StoreG(slot) => {
                out.push(26);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::RefLocal(slot) => {
                out.push(27);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::RefGlobal(slot) => {
                out.push(28);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Instr::LoadRef => out.push(29),
            Instr::StoreRef => out.push(30),
            Instr::Alloc => out.push(31),
            Instr::Free => out.push(32),
            Instr::HLoad8 => out.push(33),
            Instr::HStore8 => out.push(34),
            Instr::HLoad64 => out.push(35),
            Instr::HStore64 => out.push(36),
            Instr::HLen => out.push(37),
            Instr::GcCollect => out.push(38),
            Instr::GcLive => out.push(39),
            Instr::Spawn(addr, argc) => {
                out.push(40);
                out.extend_from_slice(&addr.to_le_bytes());
                out.push(argc);
            }
            Instr::Join => out.push(41),
            Instr::Yield => out.push(42),
            Instr::MutexNew => out.push(43),
            Instr::MutexLock => out.push(44),
            Instr::MutexUnlock => out.push(45),
            Instr::HPrintS => out.push(46),
            Instr::HFromData => out.push(47),
            Instr::FileRead => out.push(48),
            Instr::FileWrite => out.push(49),
        }
    }

    out
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(n).ok_or(DecodeError::UnexpectedEof)?;
        if end > self.bytes.len() {
            return Err(DecodeError::UnexpectedEof);
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i64(&mut self) -> Result<i64, DecodeError> {
        let b = self.read_bytes(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

/// Decode a `.xvm` binary byte slice (v1 or v2) into a [`Program`].
pub fn decode(bytes: &[u8]) -> Result<Program, DecodeError> {
    let mut r = Reader::new(bytes);
    let magic = r.read_bytes(3)?;
    if magic != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    let version = r.read_u8()?;
    match version {
        1 => decode_v1(&mut r),
        VERSION => decode_v2(&mut r),
        other => Err(DecodeError::UnsupportedVersion(other)),
    }
}

fn decode_v1(r: &mut Reader<'_>) -> Result<Program, DecodeError> {
    decode_body(r, DEFAULT_MEM_SIZE, DEFAULT_CALL_DEPTH)
}

fn decode_v2(r: &mut Reader<'_>) -> Result<Program, DecodeError> {
    let memory = r.read_u32()?;
    let max_call_depth = r.read_u32()?;
    decode_body(r, memory, max_call_depth)
}

fn decode_body(
    r: &mut Reader<'_>,
    memory: u32,
    max_call_depth: u32,
) -> Result<Program, DecodeError> {
    let data_len = r.read_u32()? as usize;
    let data = r.read_bytes(data_len)?.to_vec();
    let entry = r.read_u32()?;
    let code_count = r.read_u32()? as usize;

    let mut code = Vec::with_capacity(code_count);
    for _ in 0..code_count {
        let op = r.read_u8()?;
        let instr = match op {
            0 => Instr::Halt,
            1 => Instr::Push(r.read_i64()?),
            2 => Instr::Pop,
            3 => Instr::Dup,
            4 => Instr::Swap,
            5 => Instr::Add,
            6 => Instr::Sub,
            7 => Instr::Mul,
            8 => Instr::Div,
            9 => Instr::Mod,
            10 => Instr::Eq,
            11 => Instr::Lt,
            12 => Instr::Gt,
            13 => Instr::Not,
            14 => Instr::Jmp(r.read_u32()?),
            15 => Instr::Jz(r.read_u32()?),
            16 => Instr::Jnz(r.read_u32()?),
            17 => {
                let addr = r.read_u32()?;
                let argc = r.read_u8()?;
                Instr::Call(addr, argc)
            }
            18 => Instr::Ret,
            19 => Instr::Load(r.read_u16()?),
            20 => Instr::Store(r.read_u16()?),
            21 => Instr::Ld8,
            22 => Instr::St8,
            23 => Instr::Print,
            24 => Instr::PrintS,
            25 => Instr::LoadG(r.read_u16()?),
            26 => Instr::StoreG(r.read_u16()?),
            27 => Instr::RefLocal(r.read_u16()?),
            28 => Instr::RefGlobal(r.read_u16()?),
            29 => Instr::LoadRef,
            30 => Instr::StoreRef,
            31 => Instr::Alloc,
            32 => Instr::Free,
            33 => Instr::HLoad8,
            34 => Instr::HStore8,
            35 => Instr::HLoad64,
            36 => Instr::HStore64,
            37 => Instr::HLen,
            38 => Instr::GcCollect,
            39 => Instr::GcLive,
            40 => {
                let addr = r.read_u32()?;
                let argc = r.read_u8()?;
                Instr::Spawn(addr, argc)
            }
            41 => Instr::Join,
            42 => Instr::Yield,
            43 => Instr::MutexNew,
            44 => Instr::MutexLock,
            45 => Instr::MutexUnlock,
            46 => Instr::HPrintS,
            47 => Instr::HFromData,
            48 => Instr::FileRead,
            49 => Instr::FileWrite,
            other => return Err(DecodeError::UnknownOpcode(other)),
        };
        code.push(instr);
    }

    if r.pos != r.bytes.len() {
        return Err(DecodeError::TrailingBytes);
    }

    Ok(Program {
        data,
        code,
        entry,
        memory,
        max_call_depth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_v2_with_custom_limits() {
        let prog = Program {
            data: b"hello\n\0".to_vec(),
            entry: 1,
            memory: 4096,
            max_call_depth: 128,
            code: vec![
                Instr::Halt,
                Instr::Push(-42),
                Instr::Pop,
                Instr::Dup,
                Instr::Swap,
                Instr::Add,
                Instr::Sub,
                Instr::Mul,
                Instr::Div,
                Instr::Mod,
                Instr::Eq,
                Instr::Lt,
                Instr::Gt,
                Instr::Not,
                Instr::Jmp(0),
                Instr::Jz(1),
                Instr::Jnz(2),
                Instr::Call(3, 2),
                Instr::Ret,
                Instr::Load(7),
                Instr::Store(8),
                Instr::Ld8,
                Instr::St8,
                Instr::Print,
                Instr::PrintS,
                Instr::LoadG(0),
                Instr::StoreG(1),
                Instr::RefLocal(2),
                Instr::RefGlobal(3),
                Instr::LoadRef,
                Instr::StoreRef,
                Instr::Alloc,
                Instr::Free,
                Instr::HLoad8,
                Instr::HStore8,
                Instr::HLoad64,
                Instr::HStore64,
                Instr::HLen,
                Instr::GcCollect,
                Instr::GcLive,
                Instr::Spawn(5, 1),
                Instr::Join,
                Instr::Yield,
                Instr::MutexNew,
                Instr::MutexLock,
                Instr::MutexUnlock,
                Instr::HPrintS,
                Instr::HFromData,
                Instr::FileRead,
                Instr::FileWrite,
            ],
        };
        let bytes = encode(&prog);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded, prog);
    }

    #[test]
    fn decode_legacy_v1_uses_defaults() {
        let mut v1 = Vec::new();
        v1.extend_from_slice(b"XVM\x01");
        v1.extend_from_slice(&0u32.to_le_bytes()); // data_len = 0
        v1.extend_from_slice(&0u32.to_le_bytes()); // entry = 0
        v1.extend_from_slice(&1u32.to_le_bytes()); // code_count = 1
        v1.push(0x00); // Halt

        let decoded = decode(&v1).unwrap();
        assert_eq!(decoded, Program::new(vec![], vec![Instr::Halt], 0));
    }

    #[test]
    fn decode_error_cases() {
        assert_eq!(decode(b"BAD\x02"), Err(DecodeError::BadMagic));
        assert_eq!(decode(b"XVM\x09"), Err(DecodeError::UnsupportedVersion(9)));
        assert_eq!(decode(b"XVM\x02\x01"), Err(DecodeError::UnexpectedEof));

        let mut bad_op = encode(&Program::new(vec![], vec![Instr::Halt], 0));
        *bad_op.last_mut().unwrap() = 250;
        assert_eq!(decode(&bad_op), Err(DecodeError::UnknownOpcode(250)));

        let mut trailing = encode(&Program::new(vec![], vec![Instr::Halt], 0));
        trailing.push(0);
        assert_eq!(decode(&trailing), Err(DecodeError::TrailingBytes));
    }
}
