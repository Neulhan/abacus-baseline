// Dates and times (naive, UTC-like).
use crate::util::*;

pub type Date = i32; // days since 1970-01-01
pub type DateTime = i64; // seconds since 1970-01-01T00:00:00

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as i64;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era as i64 * 146097 + doe - 719468) as i32
}
pub fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}
pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
    }
}
pub fn valid_ymd(y: i32, m: u32, d: u32) -> bool {
    (1400..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m)
}
pub fn ymd(d: Date) -> (i32, u32, u32) {
    civil_from_days(d)
}
pub fn mk(y: i32, m: u32, d: u32) -> Date {
    days_from_civil(y, m, d)
}
/// 0 = Sunday
pub fn weekday(d: Date) -> u32 {
    ((d as i64 + 4).rem_euclid(7)) as u32
}
pub fn add_months(d: Date, n: i32) -> Date {
    let (y, m, day) = ymd(d);
    let total = y * 12 + (m as i32 - 1) + n;
    let ny = total.div_euclid(12);
    let nm = (total.rem_euclid(12) + 1) as u32;
    let dim = days_in_month(ny, nm);
    if day == days_in_month(y, m) {
        return mk(ny, nm, dim);
    }
    mk(ny, nm, day.min(dim))
}
pub fn add_years(d: Date, n: i32) -> Date {
    add_months(d, n * 12)
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

pub fn strftime(fmt: &str, d: Date, secs: i64) -> String {
    let (y, m, day) = ymd(d);
    let wd = weekday(d);
    let h = secs / 3600;
    let mi = (secs / 60) % 60;
    let s = secs % 60;
    let mut out = String::new();
    let cs: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c != '%' || i + 1 >= cs.len() {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        let mut f = cs[i];
        let mut pad: Option<char> = None;
        if f == '-' || f == '_' || f == '0' || f == '^' || f == '#' {
            pad = Some(f);
            i += 1;
            if i >= cs.len() {
                break;
            }
            f = cs[i];
        }
        let num = |v: i64, w: usize, zero: bool| -> String {
            match pad {
                Some('-') => v.to_string(),
                Some('_') => format!("{:>w$}", v, w = w),
                _ => {
                    if zero {
                        format!("{:0>w$}", v, w = w)
                    } else {
                        format!("{:>w$}", v, w = w)
                    }
                }
            }
        };
        match f {
            'Y' => out.push_str(&y.to_string()),
            'y' => out.push_str(&num((y % 100) as i64, 2, true)),
            'C' => out.push_str(&num((y / 100) as i64, 2, true)),
            'm' => out.push_str(&num(m as i64, 2, true)),
            'd' => out.push_str(&num(day as i64, 2, true)),
            'e' => out.push_str(&num(day as i64, 2, false)),
            'H' => out.push_str(&num(h, 2, true)),
            'I' => out.push_str(&num(if h % 12 == 0 { 12 } else { h % 12 }, 2, true)),
            'M' => out.push_str(&num(mi, 2, true)),
            'S' => out.push_str(&num(s, 2, true)),
            'p' => out.push_str(if h < 12 { "AM" } else { "PM" }),
            'b' | 'h' => out.push_str(&MONTHS[(m - 1) as usize][..3]),
            'B' => out.push_str(MONTHS[(m - 1) as usize]),
            'a' => out.push_str(&DAYS[wd as usize][..3]),
            'A' => out.push_str(DAYS[wd as usize]),
            'u' => out.push_str(&(if wd == 0 { 7 } else { wd }).to_string()),
            'w' => out.push_str(&wd.to_string()),
            'j' => {
                let doy = d - mk(y, 1, 1) + 1;
                out.push_str(&num(doy as i64, 3, true));
            }
            'F' => out.push_str(&format!("{}-{:02}-{:02}", y, m, day)),
            'D' => out.push_str(&format!("{:02}/{:02}/{:02}", m, day, y % 100)),
            'T' => out.push_str(&format!("{:02}:{:02}:{:02}", h, mi, s)),
            'R' => out.push_str(&format!("{:02}:{:02}", h, mi)),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'Z' => out.push_str("UTC"),
            'z' => out.push_str("+0000"),
            's' => out.push_str(&(d as i64 * 86400 + secs).to_string()),
            '%' => out.push('%'),
            other => {
                out.push('%');
                out.push(other);
            }
        }
        i += 1;
    }
    out
}

pub fn format_date_written(d: Date) -> String {
    strftime("%Y/%m/%d", d, 0)
}
pub fn format_date_printed(d: Date) -> String {
    strftime("%y-%b-%d", d, 0)
}
pub fn format_datetime_written(t: DateTime) -> String {
    let d = t.div_euclid(86400) as i32;
    strftime("%Y/%m/%d %H:%M:%S", d, t.rem_euclid(86400))
}
pub fn format_datetime_printed(t: DateTime) -> String {
    let d = t.div_euclid(86400) as i32;
    strftime("%y-%b-%d %H:%M:%S", d, t.rem_euclid(86400))
}

// ---------- parsing ----------

fn parse_num(b: &[u8], i: &mut usize, maxd: usize) -> Option<u32> {
    let st = *i;
    let mut v: u32 = 0;
    while *i < b.len() && *i - st < maxd && b[*i].is_ascii_digit() {
        v = v * 10 + (b[*i] - b'0') as u32;
        *i += 1;
    }
    if *i == st {
        None
    } else {
        Some(v)
    }
}

thread_local! {
    pub static EPOCH: std::cell::Cell<Option<DateTime>> = std::cell::Cell::new(None);
    pub static YEAR_DIRECTIVE: std::cell::Cell<Option<i32>> = std::cell::Cell::new(None);
}
pub fn epoch() -> Option<DateTime> {
    EPOCH.with(|e| e.get())
}
pub fn set_epoch(v: Option<DateTime>) {
    EPOCH.with(|e| e.set(v))
}
pub fn year_directive() -> Option<i32> {
    YEAR_DIRECTIVE.with(|e| e.get())
}
pub fn set_year_directive(v: Option<i32>) {
    YEAR_DIRECTIVE.with(|e| e.set(v))
}

pub fn current_time() -> DateTime {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
pub fn current_date() -> Date {
    current_time().div_euclid(86400) as i32
}
pub fn today() -> Date {
    match epoch() {
        Some(e) => e.div_euclid(86400) as i32,
        None => current_date(),
    }
}

/// Emulates the sequence of strptime readers: "%m/%d", "%Y/%m/%d", "%Y/%m", "%y/%m/%d",
/// "%Y-%m-%d", "%m-%d" after '.' and '-' were converted to '/'.
pub fn parse_date(s: &str) -> R<Date> {
    if s.len() >= 128 {
        return err(format!("Invalid date: {}", s));
    }
    let buf: String = s.chars().map(|c| if c == '.' || c == '-' { '/' } else { c }).collect();
    let b = buf.as_bytes();
    // reader candidates: (has_year, fmt kind)
    // strptime semantics: parse as much as the format wants; trailing characters are then
    // rejected by the formatted-compare check.
    for kind in 0..4 {
        if let Some(d) = try_reader(b, kind) {
            return Ok(d);
        }
    }
    err(format!("Invalid date: {}", s))
}

/// Returns (date, has_year, has_month, has_day).
pub fn parse_date_traits(s: &str) -> R<(Date, bool, bool, bool)> {
    if s.len() >= 128 {
        return err(format!("Invalid date: {}", s));
    }
    let buf: String = s.chars().map(|c| if c == '.' || c == '-' { '/' } else { c }).collect();
    let b = buf.as_bytes();
    for kind in 0..4 {
        if let Some(d) = try_reader(b, kind) {
            return Ok(match kind {
                0 => (d, false, true, true),
                2 => (d, true, true, false),
                _ => (d, true, true, true),
            });
        }
    }
    err(format!("Invalid date: {}", s))
}

fn try_reader(b: &[u8], kind: usize) -> Option<Date> {
    let mut i = 0;
    let (y, m, d, has_year): (Option<i32>, u32, u32, bool);
    match kind {
        0 => {
            // %m/%d
            let m_ = parse_num(b, &mut i, 2)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let d_ = parse_num(b, &mut i, 2)?;
            y = None;
            m = m_;
            d = d_;
            has_year = false;
        }
        1 => {
            // %Y/%m/%d
            let y_ = parse_num(b, &mut i, 4)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let m_ = parse_num(b, &mut i, 2)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let d_ = parse_num(b, &mut i, 2)?;
            y = Some(y_ as i32);
            m = m_;
            d = d_;
            has_year = true;
        }
        2 => {
            // %Y/%m
            let y_ = parse_num(b, &mut i, 4)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let m_ = parse_num(b, &mut i, 2)?;
            y = Some(y_ as i32);
            m = m_;
            d = 1;
            has_year = true;
        }
        _ => {
            // %y/%m/%d
            let y_ = parse_num(b, &mut i, 2)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let m_ = parse_num(b, &mut i, 2)?;
            if i >= b.len() || b[i] != b'/' {
                return None;
            }
            i += 1;
            let d_ = parse_num(b, &mut i, 2)?;
            // POSIX: 69-99 -> 19xx, 00-68 -> 20xx
            let yy = if y_ >= 69 { 1900 + y_ } else { 2000 + y_ };
            y = Some(yy as i32);
            m = m_;
            d = d_;
            has_year = true;
        }
    }
    if i != b.len() {
        return None;
    }
    let year = match y {
        Some(v) => v,
        None => match year_directive() {
            Some(v) => v,
            None => match epoch() {
                Some(e) => ymd(e.div_euclid(86400) as i32).0,
                None => ymd(current_date()).0,
            },
        },
    };
    if !valid_ymd(year, m, d) {
        return None;
    }
    let mut date = mk(year, m, d);
    if !has_year && year_directive().is_none() {
        let refd = match epoch() {
            Some(e) => e.div_euclid(86400) as i32,
            None => current_date(),
        };
        let (_, rm, _) = ymd(refd);
        if m > rm {
            date = add_years(date, -1);
        }
    }
    Some(date)
}

pub fn parse_datetime(s: &str) -> R<DateTime> {
    if s.len() > 127 {
        return err(format!("Invalid date: {}", s));
    }
    let buf: String = s.chars().map(|c| if c == '.' || c == '-' { '/' } else { c }).collect();
    let b = buf.as_bytes();
    let mut i = 0;
    let try1 = (|| {
        let y = parse_num(b, &mut i, 4)?;
        if i >= b.len() || b[i] != b'/' {
            return None;
        }
        i += 1;
        let m = parse_num(b, &mut i, 2)?;
        if i >= b.len() || b[i] != b'/' {
            return None;
        }
        i += 1;
        let d = parse_num(b, &mut i, 2)?;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        let h = parse_num(b, &mut i, 2)?;
        if i >= b.len() || b[i] != b':' {
            return None;
        }
        i += 1;
        let mi = parse_num(b, &mut i, 2)?;
        if i >= b.len() || b[i] != b':' {
            return None;
        }
        i += 1;
        let sec = parse_num(b, &mut i, 2)?;
        if !valid_ymd(y as i32, m, d) || h > 23 || mi > 59 || sec > 60 {
            return None;
        }
        Some(mk(y as i32, m, d) as i64 * 86400 + (h * 3600 + mi * 60 + sec) as i64)
    })();
    match try1 {
        Some(v) => Ok(v),
        None => err(format!("Invalid date/time: {}", s)),
    }
}
