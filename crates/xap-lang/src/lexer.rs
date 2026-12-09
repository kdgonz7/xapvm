//! Lexer for the Xap language.

use super::{CompileError, Span};

/// Lexical token kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Int(i64),
    Str(String),
    Ident(String),
    // Keywords
    Fn,
    Let,
    If,
    Else,
    While,
    Return,
    True,
    False,
    // Punctuation & operators
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Dot,
    Semi,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    AndAnd,
    OrOr,
    MacroStart, // #[
    RBracket,   // ]
    Eof,
}

/// A token paired with its source [`Span`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Tokenize Xap source code.
pub fn lex(src: &str) -> Result<Vec<Token>, CompileError> {
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        // Handle whitespace including CRLF
        if b == b'\r' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            line += 1;
            col = 1;
            continue;
        }
        if b == b'\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if b == b' ' || b == b'\t' {
            i += 1;
            col += 1;
            continue;
        }

        // Line comment //
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            col += 2;
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
                col += 1;
            }
            continue;
        }

        let span = Span::new(line, col);

        // String literal
        if b == b'"' {
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'"' {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if c == b'\n' || c == b'\r' {
                    return Err(CompileError::new(span, "unterminated string literal"));
                }
                if c == b'\\' {
                    i += 1;
                    col += 1;
                    if i >= bytes.len() {
                        return Err(CompileError::new(span, "unterminated escape sequence"));
                    }
                    let esc = bytes[i];
                    i += 1;
                    col += 1;
                    match esc {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'r' => s.push('\r'),
                        b'\\' => s.push('\\'),
                        b'"' => s.push('"'),
                        b'0' => s.push('\0'),
                        b'x' => {
                            if i + 1 >= bytes.len() {
                                return Err(CompileError::new(
                                    span,
                                    "incomplete \\xHH escape sequence",
                                ));
                            }
                            let hex = std::str::from_utf8(&bytes[i..i + 2]).map_err(|_| {
                                CompileError::new(span, "invalid UTF-8 in \\xHH escape")
                            })?;
                            let val = u8::from_str_radix(hex, 16).map_err(|_| {
                                CompileError::new(span, format!("invalid hex escape \\x{hex}"))
                            })?;
                            s.push(val as char);
                            i += 2;
                            col += 2;
                        }
                        other => {
                            return Err(CompileError::new(
                                span,
                                format!("unknown escape sequence \\{}", other as char),
                            ));
                        }
                    }
                } else {
                    // Decode full UTF-8 char from src[i..]
                    let rest = &src[i..];
                    let ch = rest.chars().next().unwrap();
                    s.push(ch);
                    i += ch.len_utf8();
                    col += 1;
                }
            }
            if !closed {
                return Err(CompileError::new(span, "unterminated string literal"));
            }
            tokens.push(Token {
                kind: TokenKind::Str(s),
                span,
            });
            continue;
        }

        // Integer literal
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
                col += 1;
            }
            let raw: String = src[start..i].chars().filter(|&c| c != '_').collect();
            let val: i64 = raw.parse().map_err(|_| {
                CompileError::new(span, format!("integer literal out of range: `{raw}`"))
            })?;
            tokens.push(Token {
                kind: TokenKind::Int(val),
                span,
            });
            continue;
        }

        // Identifier or keyword
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
                col += 1;
            }
            let ident = &src[start..i];
            let kind = match ident {
                "fn" => TokenKind::Fn,
                "let" => TokenKind::Let,
                "if" => TokenKind::If,
                "else" => TokenKind::Else,
                "while" => TokenKind::While,
                "return" => TokenKind::Return,
                "true" => TokenKind::True,
                "false" => TokenKind::False,
                _ => TokenKind::Ident(ident.to_string()),
            };
            tokens.push(Token { kind, span });
            continue;
        }

        // Two-character tokens
        let next = bytes.get(i + 1).copied();
        let two = match (b, next) {
            (b'#', Some(b'[')) => Some(TokenKind::MacroStart),
            (b'=', Some(b'=')) => Some(TokenKind::EqEq),
            (b'!', Some(b'=')) => Some(TokenKind::BangEq),
            (b'<', Some(b'=')) => Some(TokenKind::LtEq),
            (b'>', Some(b'=')) => Some(TokenKind::GtEq),
            (b'&', Some(b'&')) => Some(TokenKind::AndAnd),
            (b'|', Some(b'|')) => Some(TokenKind::OrOr),
            _ => None,
        };
        if let Some(kind) = two {
            i += 2;
            col += 2;
            tokens.push(Token { kind, span });
            continue;
        }

        // Single-character tokens
        let one = match b {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b',' => TokenKind::Comma,
            b'.' => TokenKind::Dot,
            b';' => TokenKind::Semi,
            b'=' => TokenKind::Eq,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'%' => TokenKind::Percent,
            b'!' => TokenKind::Bang,
            b']' => TokenKind::RBracket,
            other => {
                return Err(CompileError::new(
                    span,
                    format!("unexpected character `{}`", other as char),
                ));
            }
        };
        i += 1;
        col += 1;
        tokens.push(Token { kind: one, span });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(line, col),
    });
    Ok(tokens)
}
