//! Bounded ordinary-string decoding; never executes source or replaces invalid Unicode.
use std::iter::Peekable;
use std::str::Chars;

type Decoded = Result<String, &'static str>;

pub(crate) fn decode(kind: &str, lexeme: &str) -> Option<Decoded> {
    match kind {
        "string" => Some(typescript(lexeme)),
        "interpreted_string_literal" => Some(go(lexeme)),
        "raw_string_literal" => Some(
            if lexeme.starts_with('`') && lexeme.ends_with('`') && lexeme.len() >= 2 {
                Ok(lexeme[1..lexeme.len() - 1].replace('\r', ""))
            } else {
                Err("invalid raw string delimiters")
            },
        ),
        _ => None,
    }
}

fn digits(chars: &mut Peekable<Chars<'_>>, n: usize, radix: u32) -> Result<u32, &'static str> {
    let mut value = 0;
    for _ in 0..n {
        let digit = chars
            .next()
            .and_then(|c| c.to_digit(radix))
            .ok_or("invalid escape digits")?;
        value = value * radix + digit;
    }
    Ok(value)
}

fn body(lexeme: &str, go: bool) -> Result<&str, &'static str> {
    let quote = lexeme.chars().next().ok_or("empty source literal")?;
    if lexeme.len() < 2 || !(quote == '"' || (!go && quote == '\'')) || !lexeme.ends_with(quote) {
        return Err("invalid string delimiters");
    }
    Ok(&lexeme[1..lexeme.len() - 1])
}

fn typescript(lexeme: &str) -> Decoded {
    let mut chars = body(lexeme, false)?.chars().peekable();
    let mut units = Vec::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            if c == '\r' || c == '\n' {
                return Err("unescaped line terminator");
            }
            units.extend(c.encode_utf16(&mut [0; 2]).iter().copied());
            continue;
        }
        let c = chars.next().ok_or("trailing backslash")?;
        let value = match c {
            '\n' | '\u{2028}' | '\u{2029}' => continue,
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                continue;
            }
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'v' => 11,
            '0' if !chars.peek().is_some_and(|c| c.is_ascii_digit()) => 0,
            '0'..='9' => return Err("legacy numeric escape unsupported"),
            'x' => digits(&mut chars, 2, 16)?,
            'u' if chars.peek() == Some(&'{') => {
                chars.next();
                let mut value = 0_u32;
                let mut seen_digit = false;
                loop {
                    match chars.next() {
                        Some('}') if seen_digit => break,
                        Some(c) if c.is_ascii_hexdigit() => {
                            seen_digit = true;
                            value = value * 16 + c.to_digit(16).expect("hex digit");
                            if value > 0x10ffff {
                                return Err("Unicode escape out of range");
                            }
                        }
                        _ => return Err("invalid braced Unicode escape"),
                    }
                }
                // ECMAScript strings are UTF-16; scalar conversion below also accepts paired fixed escapes.
                if value <= 0xffff {
                    units.push(value as u16);
                } else {
                    let c = char::from_u32(value).ok_or("Unicode escape out of range")?;
                    units.extend(c.encode_utf16(&mut [0; 2]).iter().copied());
                }
                continue;
            }
            'u' => digits(&mut chars, 4, 16)?,
            _ => {
                units.extend(c.encode_utf16(&mut [0; 2]).iter().copied());
                continue;
            }
        };
        units.push(value as u16);
    }
    String::from_utf16(&units).map_err(|_| "unpaired UTF-16 surrogate unsupported")
}

fn go(lexeme: &str) -> Decoded {
    let mut chars = body(lexeme, true)?.chars().peekable();
    let mut bytes = Vec::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            if c == '\n' {
                return Err("unescaped line terminator");
            }
            bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            continue;
        }
        let c = chars.next().ok_or("trailing backslash")?;
        let value = match c {
            'a' => 7,
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'v' => 11,
            '\\' => 92,
            '"' => 34,
            'x' => digits(&mut chars, 2, 16)?,
            '0'..='7' => c.to_digit(8).expect("octal") * 64 + digits(&mut chars, 2, 8)?,
            'u' | 'U' => {
                let value = digits(&mut chars, if c == 'u' { 4 } else { 8 }, 16)?;
                let c = char::from_u32(value).ok_or("non-scalar Go Unicode escape")?;
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                continue;
            }
            _ => return Err("invalid Go string escape"),
        };
        bytes.push(u8::try_from(value).map_err(|_| "Go byte escape out of range")?);
    }
    String::from_utf8(bytes).map_err(|_| "non-UTF-8 Go string unsupported")
}
