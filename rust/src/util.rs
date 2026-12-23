use std::cell::RefCell;
use std::fmt;

#[derive(Debug, Clone)]
pub struct Error {
    pub msg: String,
}
pub type R<T> = Result<T, Error>;

pub fn err<T>(m: impl Into<String>) -> R<T> {
    Err(Error { msg: m.into() })
}
pub fn mkerr(m: impl Into<String>) -> Error {
    Error { msg: m.into() }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.msg)
    }
}

thread_local! {
    static CTX: RefCell<String> = RefCell::new(String::new());
}

pub fn add_error_context(msg: &str) {
    CTX.with(|c| {
        let mut c = c.borrow_mut();
        if !c.is_empty() {
            c.push('\n');
        }
        c.push_str(msg);
    });
}
pub fn error_context() -> String {
    CTX.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

pub fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(|c: char| c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\x0b' || c == '\x0c')
}

/// Display width of a string (very simple: counts chars, wide CJK as 2).
pub fn str_width(s: &str) -> usize {
    let mut w = 0;
    for c in s.chars() {
        w += char_width(c);
    }
    w
}
pub fn char_width(c: char) -> usize {
    let u = c as u32;
    if u == 0 {
        return 0;
    }
    if u < 32 || (0x7f..0xa0).contains(&u) {
        return 0;
    }
    // combining marks
    if (0x0300..=0x036F).contains(&u) || (0x200B..=0x200F).contains(&u) || (0xFE00..=0xFE0F).contains(&u) {
        return 0;
    }
    if (0x1100..=0x115F).contains(&u)
        || (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE30..=0xFE6F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x1F300..=0x1F64F).contains(&u)
        || (0x1F900..=0x1F9FF).contains(&u)
        || (0x20000..=0x3FFFD).contains(&u)
    {
        return 2;
    }
    1
}
