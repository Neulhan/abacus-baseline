// Minimal format-string interpreter (%X letters and %(expr)).
use crate::expr::*;
use crate::journal::*;
use crate::rep::*;
use crate::util::*;
use crate::value::*;

pub fn unescape_char(c: char) -> Option<char> {
    Some(match c {
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'v' => '\u{b}',
        _ => return None,
    })
}

fn val_text(v: &Value, min: usize) -> String {
    match v {
        Value::Amount(_) | Value::Balance(_) | Value::Int(0) => {
            let s = v.print(min as i32, -1, 0x01 | 0x08);
            s
        }
        _ => v.to_string_val(),
    }
}

/// Split a format at `%/`, returning the first section.
pub fn first_section(f: &str) -> &str {
    let b = f.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'%' && b[i + 1] == b'/' {
            return &f[..i];
        }
        if b[i] == b'%' && b[i + 1] == b'%' {
            i += 2;
            continue;
        }
        i += 1;
    }
    f
}

pub fn expand(f: &str, env: &dyn Env, letter: &dyn Fn(char) -> R<Option<Value>>) -> R<String> {
    let cs: Vec<char> = f.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\\' && i + 1 < cs.len() {
            i += 1;
            match unescape_char(cs[i]) {
                Some(u) => out.push(u),
                None => out.push(cs[i]),
            }
            i += 1;
            continue;
        }
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if i >= cs.len() {
            break;
        }
        if cs[i] == '%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut left = false;
        if cs[i] == '-' {
            left = true;
            i += 1;
        }
        let mut min = 0usize;
        let mut max = 0usize;
        let mut have = false;
        while i < cs.len() && cs[i].is_ascii_digit() {
            min = min * 10 + cs[i].to_digit(10).unwrap() as usize;
            have = true;
            i += 1;
        }
        let _ = have;
        if i < cs.len() && cs[i] == '.' {
            i += 1;
            while i < cs.len() && cs[i].is_ascii_digit() {
                max = max * 10 + cs[i].to_digit(10).unwrap() as usize;
                i += 1;
            }
        }
        if i >= cs.len() {
            break;
        }
        let v: Value;
        if cs[i] == '(' || cs[i] == '{' {
            let (open, close) = if cs[i] == '(' { ('(', ')') } else { ('{', '}') };
            let mut depth = 1;
            let mut j = i + 1;
            while j < cs.len() {
                if cs[j] == open {
                    depth += 1;
                } else if cs[j] == close {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            let text: String = cs[i + 1..j.min(cs.len())].iter().collect();
            i = j + 1;
            let r = match Expr::parse(&text).and_then(|e| eval_expr(&e, env)) {
                Ok(r) => r,
                Err(e) => {
                    let cur = error_context();
                    add_error_context("While calculating format expression:");
                    add_error_context(&format!("  {}", text));
                    if !cur.is_empty() {
                        add_error_context(&cur);
                    }
                    return Err(e);
                }
            };
            v = r;
        } else {
            let l = cs[i];
            i += 1;
            v = match letter(l)? {
                Some(v) => v,
                None => Value::Str(format!("%{}", l)),
            };
        }
        let mut s = val_text(&v, min);
        if max > 0 && chars_len(&s) > max {
            s = truncate(&s, max, 0);
        }
        if min > 0 && !matches!(v, Value::Amount(_) | Value::Balance(_)) {
            s = just(&s, min, !left);
        } else if min > 0 && chars_len(&s) < min {
            s = just(&s, min, !left);
        }
        out.push_str(&s);
    }
    Ok(out)
}

pub fn format_account_line(f: &str, env: &dyn Env, _j: &Journal, _id: usize, total: &Value, names: &(String, String)) -> R<String> {
    let sec = first_section(f);
    let letter = |c: char| -> R<Option<Value>> {
        Ok(match c {
            'A' => Some(Value::Str(names.0.clone())),
            'T' | 't' => Some(total.clone()),
            'a' => Some(Value::Str(names.1.clone())),
            _ => None,
        })
    };
    expand(sec, env, &letter)
}
