// Period expressions (date_parser_t / date_interval_t).
use crate::times::*;
use crate::util::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Q {
    Days,
    Weeks,
    Months,
    Quarters,
    Years,
}

#[derive(Clone, Copy, Debug)]
pub struct Duration {
    pub q: Q,
    pub len: i32,
}

impl Duration {
    pub fn add(&self, d: Date) -> Date {
        match self.q {
            Q::Days => d + self.len,
            Q::Weeks => d + self.len * 7,
            Q::Months => add_months(d, self.len),
            Q::Quarters => add_months(d, self.len * 3),
            Q::Years => add_years(d, self.len),
        }
    }
    pub fn subtract(&self, d: Date) -> Date {
        match self.q {
            Q::Days => d - self.len,
            Q::Weeks => d - self.len * 7,
            Q::Months => add_months(d, -self.len),
            Q::Quarters => add_months(d, -self.len * 3),
            Q::Years => add_years(d, -self.len),
        }
    }
}

pub fn find_nearest(date: Date, q: Q) -> Date {
    let (y, m, _) = ymd(date);
    match q {
        Q::Years => mk(y, 1, 1),
        Q::Quarters => {
            let mm = ((m - 1) / 3) * 3 + 1;
            mk(y, mm, 1)
        }
        Q::Months => mk(y, m, 1),
        Q::Weeks => {
            let mut r = date;
            while weekday(r) != 0 {
                r -= 1;
            }
            r
        }
        Q::Days => date,
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Spec {
    pub year: Option<i32>,
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub wday: Option<u32>,
}

impl Spec {
    pub fn from_date(d: Date) -> Spec {
        let (y, m, dd) = ymd(d);
        Spec { year: Some(y), month: Some(m), day: Some(dd), wday: None }
    }
    pub fn from_ym(y: i32, m: u32) -> Spec {
        Spec { year: Some(y), month: Some(m), day: None, wday: None }
    }
    pub fn from_y(y: i32) -> Spec {
        Spec { year: Some(y), month: None, day: None, wday: None }
    }
    pub fn begin(&self) -> R<Date> {
        let y = self.year.unwrap_or_else(|| ymd(current_date()).0);
        let m = self.month.unwrap_or(1);
        let d = self.day.unwrap_or(1);
        if !valid_ymd(y, m, d) {
            return err("day of month value is out of range 1..31");
        }
        Ok(mk(y, m, d))
    }
    pub fn end(&self) -> R<Date> {
        let b = self.begin()?;
        if self.day.is_some() || self.wday.is_some() {
            Ok(b + 1)
        } else if self.month.is_some() {
            Ok(add_months(b, 1))
        } else {
            Ok(add_years(b, 1))
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Range {
    Spec(Spec),
    Range { b: Option<Spec>, e: Option<Spec>, end_inclusive: bool },
}

impl Range {
    pub fn begin(&self) -> R<Option<Date>> {
        match self {
            Range::Spec(s) => Ok(Some(s.begin()?)),
            Range::Range { b, .. } => match b {
                Some(s) => Ok(Some(s.begin()?)),
                None => Ok(None),
            },
        }
    }
    pub fn end(&self) -> R<Option<Date>> {
        match self {
            Range::Spec(s) => Ok(Some(s.end()?)),
            Range::Range { e, end_inclusive, .. } => match e {
                Some(s) => Ok(Some(if *end_inclusive { s.end()? } else { s.begin()? })),
                None => Ok(None),
            },
        }
    }
    pub fn begin_has_year(&self) -> bool {
        match self {
            Range::Spec(s) => s.year.is_some(),
            Range::Range { b, .. } => b.map_or(false, |s| s.year.is_some()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Interval {
    pub range: Option<Range>,
    pub start: Option<Date>,
    pub finish: Option<Date>,
    pub aligned: bool,
    pub next: Option<Date>,
    pub duration: Option<Duration>,
    pub end_of_duration: Option<Date>,
    pub since_specified: bool,
}

// ---------------- lexer ----------------
#[derive(Clone, Debug, PartialEq)]
enum T {
    Unknown(String),
    Date(Spec2),
    Int(u32),
    Slash,
    Dash,
    Dot,
    Month(u32),
    Wday(u32),
    Ago,
    Hence,
    Since,
    Until,
    In,
    This,
    Next,
    Last,
    Every,
    Today,
    Tomorrow,
    Yesterday,
    Year,
    Quarter,
    Month_,
    Week,
    Day,
    Yearly,
    Quarterly,
    Bimonthly,
    Monthly,
    Biweekly,
    Weekly,
    Daily,
    Years,
    Quarters,
    Months,
    Weeks,
    Days,
    End,
}

#[derive(Clone, Copy, Debug)]
struct Spec2(Spec);
impl PartialEq for Spec2 {
    fn eq(&self, _: &Spec2) -> bool {
        true
    }
}

fn tok_str(t: &T) -> String {
    match t {
        T::Unknown(s) => s.clone(),
        T::Date(s) => {
            let s = s.0;
            let mut o = String::new();
            if let Some(y) = s.year {
                o += &format!(" year {}", y);
            }
            if let Some(m) = s.month {
                o += &format!(" month {}", m);
            }
            if let Some(d) = s.day {
                o += &format!(" day {}", d);
            }
            if let Some(w) = s.wday {
                o += &format!(" wday {}", w);
            }
            o
        }
        T::Int(i) => i.to_string(),
        T::Slash => "/".into(),
        T::Dash => "-".into(),
        T::Dot => ".".into(),
        T::Month(m) => MONTHS[*m as usize - 1].to_string(),
        T::Wday(w) => DAYS[*w as usize].to_string(),
        T::Ago => "ago".into(),
        T::Hence => "hence".into(),
        T::Since => "since".into(),
        T::Until => "until".into(),
        T::In => "in".into(),
        T::This => "this".into(),
        T::Next => "next".into(),
        T::Last => "last".into(),
        T::Every => "every".into(),
        T::Today => "today".into(),
        T::Tomorrow => "tomorrow".into(),
        T::Yesterday => "yesterday".into(),
        T::Year => "year".into(),
        T::Quarter => "quarter".into(),
        T::Month_ => "month".into(),
        T::Week => "week".into(),
        T::Day => "day".into(),
        T::Yearly => "yearly".into(),
        T::Quarterly => "quarterly".into(),
        T::Bimonthly => "bimonthly".into(),
        T::Monthly => "monthly".into(),
        T::Biweekly => "biweekly".into(),
        T::Weekly => "weekly".into(),
        T::Daily => "daily".into(),
        T::Years => "years".into(),
        T::Quarters => "quarters".into(),
        T::Months => "months".into(),
        T::Weeks => "weeks".into(),
        T::Days => "days".into(),
        T::End => String::new(),
    }
}

fn unexpected(t: &T) -> Error {
    if *t == T::End {
        mkerr("Unexpected end of expression")
    } else {
        mkerr(format!("Unexpected date period token '{}'", tok_str(t)))
    }
}

struct Lexer {
    s: Vec<u8>,
    pos: usize,
    cache: Option<T>,
}

fn month_of(t: &str) -> Option<u32> {
    let names = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    for (i, n) in names.iter().enumerate() {
        if t == *n || (t.len() == 3 && n.starts_with(t)) {
            return Some(i as u32 + 1);
        }
    }
    None
}
fn wday_of(t: &str) -> Option<u32> {
    let names = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    for (i, n) in names.iter().enumerate() {
        if t == *n || (t.len() == 3 && n.starts_with(t)) {
            return Some(i as u32);
        }
    }
    None
}

impl Lexer {
    fn peek(&mut self) -> R<T> {
        if let Some(t) = &self.cache {
            return Ok(t.clone());
        }
        let t = self.next()?;
        self.cache = Some(t.clone());
        Ok(t)
    }
    fn next(&mut self) -> R<T> {
        if let Some(t) = self.cache.take() {
            return Ok(t);
        }
        while self.pos < self.s.len() && is_space(self.s[self.pos]) {
            self.pos += 1;
        }
        if self.pos >= self.s.len() {
            return Ok(T::End);
        }
        match self.s[self.pos] {
            b'/' => {
                self.pos += 1;
                return Ok(T::Slash);
            }
            b'-' => {
                self.pos += 1;
                return Ok(T::Dash);
            }
            b'.' => {
                self.pos += 1;
                return Ok(T::Dot);
            }
            _ => {}
        }
        if self.s[self.pos].is_ascii_digit() {
            let mut i = self.pos;
            while i < self.s.len() && !is_space(self.s[i]) {
                i += 1;
            }
            let pd = String::from_utf8_lossy(&self.s[self.pos..i]).to_string();
            match parse_date_traits(&pd) {
                Ok((d, hy, hm, hd)) => {
                    self.pos = i;
                    let (y, m, dd) = ymd(d);
                    return Ok(T::Date(Spec2(Spec {
                        year: if hy { Some(y) } else { None },
                        month: if hm { Some(m) } else { None },
                        day: if hd { Some(dd) } else { None },
                        wday: None,
                    })));
                }
                Err(e) => {
                    if pd.contains('/') || pd.contains('-') || pd.contains('.') {
                        return Err(e);
                    }
                }
            }
        }
        let start = self.pos;
        let alnum = self.s[self.pos].is_ascii_alphanumeric();
        let mut term = String::new();
        while self.pos < self.s.len() && !is_space(self.s[self.pos]) && (self.s[self.pos].is_ascii_alphanumeric() == alnum) {
            term.push(self.s[self.pos] as char);
            self.pos += 1;
        }
        let _ = start;
        if term.is_empty() {
            return err(format!("Invalid char '{}'", self.s[self.pos] as char));
        }
        let c0 = term.as_bytes()[0];
        if c0.is_ascii_digit() {
            return match term.parse::<u16>() {
                Ok(v) => Ok(T::Int(v as u32)),
                Err(_) => err(format!("Bad lexical cast: source type value could not be interpreted as target")),
            };
        } else if c0.is_ascii_alphabetic() {
            let t = term.to_lowercase();
            if let Some(m) = month_of(&t) {
                return Ok(T::Month(m));
            }
            if let Some(w) = wday_of(&t) {
                return Ok(T::Wday(w));
            }
            return Ok(match t.as_str() {
                "ago" => T::Ago,
                "hence" => T::Hence,
                "from" | "since" => T::Since,
                "to" | "until" => T::Until,
                "in" => T::In,
                "this" => T::This,
                "next" => T::Next,
                "last" => T::Last,
                "every" => T::Every,
                "today" => T::Today,
                "tomorrow" => T::Tomorrow,
                "yesterday" | "yday" => T::Yesterday,
                "year" => T::Year,
                "quarter" => T::Quarter,
                "month" => T::Month_,
                "week" => T::Week,
                "day" => T::Day,
                "yearly" => T::Yearly,
                "quarterly" => T::Quarterly,
                "bimonthly" => T::Bimonthly,
                "monthly" => T::Monthly,
                "biweekly" => T::Biweekly,
                "weekly" => T::Weekly,
                "daily" => T::Daily,
                "years" => T::Years,
                "quarters" => T::Quarters,
                "months" => T::Months,
                "weeks" => T::Weeks,
                "days" => T::Days,
                _ => T::Unknown(term),
            });
        } else {
            return err(format!("Invalid char '{}'", c0 as char));
        }
    }
}

struct Parser {
    lx: Lexer,
    today: Date,
}

impl Parser {
    fn determine_when(&mut self, tok: &mut T, spec: &mut Spec) -> R<()> {
        let today = self.today;
        match tok.clone() {
            T::Date(s) => *spec = s.0,
            T::Int(amount) => {
                let mut adjust: i32 = 0;
                *tok = self.lx.peek()?;
                let kind = tok.clone();
                match kind {
                    T::Year | T::Years | T::Quarter | T::Quarters | T::Month_ | T::Months | T::Week | T::Weeks | T::Day | T::Days => {
                        self.lx.next()?;
                        *tok = self.lx.next()?;
                        match tok {
                            T::Ago => adjust = -1,
                            T::Hence => adjust = 1,
                            t => return Err(unexpected(t)),
                        }
                    }
                    _ => {}
                }
                let amt = amount as i32;
                let mut when = today;
                match kind {
                    T::Year | T::Years => when = add_years(when, amt * adjust),
                    T::Quarter | T::Quarters => when = add_months(when, amt * 3 * adjust),
                    T::Month_ | T::Months => when = add_months(when, amt * adjust),
                    T::Week | T::Weeks => when += amt * adjust * 7,
                    T::Day | T::Days => when += amt * adjust,
                    _ => {
                        if amount > 31 {
                            spec.year = Some(amount as i32);
                        } else {
                            spec.day = Some(amount);
                        }
                    }
                }
                if adjust != 0 {
                    *spec = Spec::from_date(when);
                }
            }
            T::This | T::Next | T::Last => {
                let adjust: i32 = match tok {
                    T::Next => 1,
                    T::Last => -1,
                    _ => 0,
                };
                *tok = self.lx.next()?;
                match tok.clone() {
                    T::Month(m) => {
                        let (ty, _, _) = ymd(today);
                        let t = add_years(mk(ty, m, 1), adjust);
                        let (y, mm, _) = ymd(t);
                        *spec = Spec::from_ym(y, mm);
                    }
                    T::Wday(w) => {
                        let mut t = find_nearest(today, Q::Weeks);
                        while weekday(t) != w {
                            t += 1;
                        }
                        t += 7 * adjust;
                        *spec = Spec::from_date(t);
                    }
                    T::Year => {
                        let t = add_years(today, adjust);
                        *spec = Spec::from_y(ymd(t).0);
                    }
                    T::Quarter => {
                        let mut base = find_nearest(today, Q::Quarters);
                        let temp;
                        if adjust < 0 {
                            temp = add_months(base, 3 * adjust);
                        } else if adjust == 0 {
                            temp = add_months(base, 3);
                        } else {
                            base = add_months(base, 3 * adjust);
                            temp = add_months(base, 3 * adjust);
                        }
                        *spec = Spec::from_date(if adjust < 0 { temp } else { base });
                    }
                    T::Week => {
                        let mut base = find_nearest(today, Q::Weeks);
                        let temp;
                        if adjust < 0 {
                            temp = base + 7 * adjust;
                        } else if adjust == 0 {
                            temp = base + 7;
                        } else {
                            base += 7 * adjust;
                            temp = base + 7 * adjust;
                        }
                        *spec = Spec::from_date(if adjust < 0 { temp } else { base });
                    }
                    T::Day => {
                        *spec = Spec::from_date(today + adjust);
                    }
                    _ => {
                        let t = add_months(today, adjust);
                        let (y, m, _) = ymd(t);
                        *spec = Spec::from_ym(y, m);
                    }
                }
            }
            T::Month(m) => {
                spec.month = Some(m);
                *tok = self.lx.peek()?;
                if let T::Int(y) = tok {
                    spec.year = Some(*y as i32);
                }
            }
            T::Wday(w) => spec.wday = Some(w),
            T::Today => *spec = Spec::from_date(today),
            T::Tomorrow => *spec = Spec::from_date(today + 1),
            T::Yesterday => *spec = Spec::from_date(today - 1),
            t => return Err(unexpected(&t)),
        }
        Ok(())
    }

    fn handle_relative(&mut self, tok: &mut T, since: &mut Option<Spec>, until: &mut Option<Spec>, incl: &mut Option<Spec>) -> R<()> {
        let today = self.today;
        let adjust0: i32 = match tok {
            T::Next => 1,
            T::Last => -1,
            _ => 0,
        };
        let mut adjust = adjust0;
        *tok = self.lx.next()?;
        match tok.clone() {
            T::Int(amount) => {
                let amount = amount as i32;
                let mut base = today;
                let mut end = today;
                if adjust == 0 {
                    adjust = 1;
                }
                *tok = self.lx.next()?;
                match tok {
                    T::Years => base = add_years(base, amount * adjust),
                    T::Quarters => base = add_months(base, amount * adjust * 3),
                    T::Months => base = add_months(base, amount * adjust),
                    T::Weeks => base += amount * adjust * 7,
                    T::Days => base += amount * adjust,
                    t => return Err(unexpected(t)),
                }
                if adjust >= 0 {
                    std::mem::swap(&mut base, &mut end);
                }
                *since = Some(Spec::from_date(base));
                *until = Some(Spec::from_date(end));
            }
            T::Month(m) => {
                let mut s = Spec::default();
                self.determine_when(tok, &mut s)?;
                let _ = m;
                let (ty, _, _) = ymd(today);
                let t = add_years(mk(ty, s.month.unwrap(), 1), adjust);
                let (y, mm, _) = ymd(t);
                *incl = Some(Spec::from_ym(y, mm));
            }
            T::Wday(_) => {
                let mut s = Spec::default();
                self.determine_when(tok, &mut s)?;
                let mut t = find_nearest(today, Q::Weeks);
                while Some(weekday(t)) != s.wday {
                    t += 1;
                }
                t += 7 * adjust;
                *incl = Some(Spec::from_date(t));
            }
            T::Year => {
                let t = add_years(today, adjust);
                *incl = Some(Spec::from_y(ymd(t).0));
            }
            T::Quarter => {
                let mut base = find_nearest(today, Q::Quarters);
                let temp;
                if adjust < 0 {
                    temp = add_months(base, 3 * adjust);
                } else if adjust == 0 {
                    temp = add_months(base, 3);
                } else {
                    base = add_months(base, 3 * adjust);
                    temp = add_months(base, 3 * adjust);
                }
                *since = Some(Spec::from_date(if adjust < 0 { temp } else { base }));
                *until = Some(Spec::from_date(if adjust < 0 { base } else { temp }));
            }
            T::Week => {
                let mut base = find_nearest(today, Q::Weeks);
                let temp;
                if adjust < 0 {
                    temp = base + 7 * adjust;
                } else if adjust == 0 {
                    temp = base + 7;
                } else {
                    base += 7 * adjust;
                    temp = base + 7 * adjust;
                }
                *since = Some(Spec::from_date(if adjust < 0 { temp } else { base }));
                *until = Some(Spec::from_date(if adjust < 0 { base } else { temp }));
            }
            T::Day => {
                *incl = Some(Spec::from_date(today + adjust));
            }
            _ => {
                let t = add_months(today, adjust);
                let (y, m, _) = ymd(t);
                *incl = Some(Spec::from_ym(y, m));
            }
        }
        Ok(())
    }

    fn parse(&mut self) -> R<Interval> {
        let mut since: Option<Spec> = None;
        let mut until: Option<Spec> = None;
        let mut incl: Option<Spec> = None;
        let mut duration: Option<Duration> = None;
        let mut end_inclusive = false;
        loop {
            let mut tok = self.lx.next()?;
            if tok == T::End {
                break;
            }
            match tok.clone() {
                T::Date(_) | T::Int(_) | T::Month(_) | T::Wday(_) => {
                    let mut s = incl.unwrap_or_default();
                    self.determine_when(&mut tok, &mut s)?;
                    incl = Some(s);
                }
                T::Dash => {
                    if let Some(i) = incl {
                        since = Some(i);
                        let mut u = Spec::default();
                        incl = None;
                        tok = self.lx.next()?;
                        self.determine_when(&mut tok, &mut u)?;
                        until = Some(u);
                        end_inclusive = true;
                    } else {
                        return Err(unexpected(&tok));
                    }
                }
                T::Since => {
                    if since.is_some() {
                        return Err(unexpected(&tok));
                    }
                    let mut s = Spec::default();
                    tok = self.lx.next()?;
                    self.determine_when(&mut tok, &mut s)?;
                    since = Some(s);
                }
                T::Until => {
                    if until.is_some() {
                        return Err(unexpected(&tok));
                    }
                    let mut s = Spec::default();
                    tok = self.lx.next()?;
                    self.determine_when(&mut tok, &mut s)?;
                    until = Some(s);
                }
                T::In => {
                    if incl.is_some() {
                        return Err(unexpected(&tok));
                    }
                    let mut s = Spec::default();
                    tok = self.lx.next()?;
                    self.determine_when(&mut tok, &mut s)?;
                    incl = Some(s);
                }
                T::This | T::Next | T::Last => {
                    self.handle_relative(&mut tok, &mut since, &mut until, &mut incl)?;
                }
                T::Today => incl = Some(Spec::from_date(self.today)),
                T::Tomorrow => incl = Some(Spec::from_date(self.today + 1)),
                T::Yesterday => incl = Some(Spec::from_date(self.today - 1)),
                T::Every => {
                    tok = self.lx.next()?;
                    if let T::Int(q) = tok {
                        let q = q as i32;
                        tok = self.lx.next()?;
                        duration = Some(match tok {
                            T::Years => Duration { q: Q::Years, len: q },
                            T::Quarters => Duration { q: Q::Quarters, len: q },
                            T::Months => Duration { q: Q::Months, len: q },
                            T::Weeks => Duration { q: Q::Weeks, len: q },
                            T::Days => Duration { q: Q::Days, len: q },
                            ref t => return Err(unexpected(t)),
                        });
                    } else {
                        duration = Some(match tok {
                            T::Year => Duration { q: Q::Years, len: 1 },
                            T::Quarter => Duration { q: Q::Quarters, len: 1 },
                            T::Month_ => Duration { q: Q::Months, len: 1 },
                            T::Week => Duration { q: Q::Weeks, len: 1 },
                            T::Day => Duration { q: Q::Days, len: 1 },
                            ref t => return Err(unexpected(t)),
                        });
                    }
                }
                T::Yearly => duration = Some(Duration { q: Q::Years, len: 1 }),
                T::Quarterly => duration = Some(Duration { q: Q::Quarters, len: 1 }),
                T::Bimonthly => duration = Some(Duration { q: Q::Months, len: 2 }),
                T::Monthly => duration = Some(Duration { q: Q::Months, len: 1 }),
                T::Biweekly => duration = Some(Duration { q: Q::Weeks, len: 2 }),
                T::Weekly => duration = Some(Duration { q: Q::Weeks, len: 1 }),
                T::Daily => duration = Some(Duration { q: Q::Days, len: 1 }),
                t => return Err(unexpected(&t)),
            }
        }
        let mut iv = Interval { range: None, start: None, finish: None, aligned: false, next: None, duration, end_of_duration: None, since_specified: false };
        if since.is_some() || until.is_some() {
            iv.range = Some(Range::Range { b: since, e: until, end_inclusive });
            iv.since_specified = since.is_some();
        } else if let Some(i) = incl {
            iv.range = Some(Range::Spec(i));
        }
        Ok(iv)
    }
}

impl Interval {
    pub fn parse(s: &str) -> R<Interval> {
        let today = match epoch() {
            Some(e) => e.div_euclid(86400) as i32,
            None => current_date(),
        };
        let mut p = Parser { lx: Lexer { s: s.as_bytes().to_vec(), pos: 0, cache: None }, today };
        p.parse()
    }

    pub fn begin(&self) -> R<Option<Date>> {
        if self.start.is_some() {
            return Ok(self.start);
        }
        match &self.range {
            Some(r) => r.begin(),
            None => Ok(None),
        }
    }
    pub fn end(&self) -> R<Option<Date>> {
        if self.finish.is_some() {
            return Ok(self.finish);
        }
        match &self.range {
            Some(r) => r.end(),
            None => Ok(None),
        }
    }
    pub fn begin_has_year(&self) -> bool {
        self.range.map_or(false, |r| r.begin_has_year())
    }
    pub fn is_valid(&self) -> bool {
        self.start.is_some()
    }

    pub fn resolve_end(&mut self) {
        if self.start.is_some() && self.end_of_duration.is_none() {
            self.end_of_duration = Some(self.duration.unwrap().add(self.start.unwrap()));
        }
        if let (Some(f), Some(e)) = (self.finish, self.end_of_duration) {
            if e > f {
                self.end_of_duration = Some(f);
            }
        }
        if self.start.is_some() && self.next.is_none() {
            self.next = self.end_of_duration;
        }
    }

    pub fn stabilize(&mut self, date: Option<Date>, align_intervals: bool) -> R<()> {
        if let (Some(date), false) = (date, self.aligned) {
            if let Some(dur) = self.duration {
                let initial_start = if self.start.is_some() { self.start } else { self.begin()? };
                let initial_finish = if self.finish.is_some() { self.finish } else { self.end()? };
                let when = self.start.unwrap_or(date);
                match dur.q {
                    Q::Months | Q::Quarters | Q::Years => {
                        if align_intervals && self.since_specified {
                            self.start = Some(when);
                        } else if self.since_specified && initial_start.is_some() {
                            let mut st = initial_start.unwrap();
                            let mut next = dur.add(st);
                            while next <= when {
                                st = next;
                                next = dur.add(st);
                            }
                            self.start = Some(st);
                        } else {
                            self.start = Some(find_nearest(when, dur.q));
                        }
                    }
                    Q::Weeks => {
                        if align_intervals && self.since_specified {
                            self.start = Some(when);
                        } else if self.since_specified && initial_start.is_some() {
                            let mut st = initial_start.unwrap();
                            let mut next = dur.add(st);
                            while next <= when {
                                st = next;
                                next = dur.add(st);
                            }
                            self.start = Some(st);
                        } else {
                            let period = dur.len * 7;
                            self.start = Some(find_nearest(when - (period + 400 % period), dur.q));
                        }
                    }
                    Q::Days => self.start = Some(when),
                }
                while self.start.unwrap() < date {
                    let mut nxt = self.clone();
                    nxt.incr()?;
                    if nxt.start.map_or(false, |s| s <= date) {
                        *self = nxt;
                    } else {
                        self.end_of_duration = None;
                        self.next = None;
                        break;
                    }
                }
                if initial_start.is_some() && (self.start.is_none() || self.start.unwrap() < initial_start.unwrap()) {
                    self.resolve_end();
                    self.start = initial_start;
                    if let Some(e) = self.end_of_duration {
                        if e <= self.start.unwrap() {
                            self.end_of_duration = None;
                            self.next = None;
                            self.resolve_end();
                        }
                    }
                }
                if initial_finish.is_some() && (self.finish.is_none() || self.finish.unwrap() > initial_finish.unwrap()) {
                    self.finish = initial_finish;
                }
            } else if let Some(r) = self.range {
                self.start = r.begin()?;
                self.finish = r.end()?;
            }
            self.aligned = true;
        }
        if self.duration.is_none() {
            if self.start.is_none() && self.finish.is_none() {
                return err("Invalid date interval: neither start, nor finish, nor duration");
            }
        } else {
            self.resolve_end();
        }
        Ok(())
    }

    pub fn find_period(&mut self, date: Date, align_intervals: bool, allow_shift: bool) -> R<bool> {
        self.stabilize(Some(date), align_intervals)?;
        if let Some(f) = self.finish {
            if date > f {
                return Ok(false);
            }
        }
        let start = match self.start {
            None => return err("Date interval is improperly initialized"),
            Some(s) => s,
        };
        if date < start {
            return Ok(false);
        }
        match self.end_of_duration {
            Some(e) => {
                if date < e {
                    return Ok(true);
                }
            }
            None => return Ok(false),
        }
        let dur = self.duration.unwrap();
        let mut scan = start;
        let mut end_of_scan = self.end_of_duration.unwrap();
        while date >= scan && self.finish.map_or(true, |f| scan < f) {
            if date < end_of_scan {
                self.start = Some(scan);
                self.end_of_duration = Some(end_of_scan);
                self.next = None;
                self.resolve_end();
                return Ok(true);
            } else if !allow_shift {
                break;
            }
            scan = dur.add(scan);
            end_of_scan = dur.add(scan);
        }
        Ok(false)
    }

    pub fn incr(&mut self) -> R<()> {
        if self.start.is_none() {
            return err("Cannot increment an unstarted date interval");
        }
        self.stabilize(None, false)?;
        let dur = match self.duration {
            None => return err("Cannot increment a date interval without a duration"),
            Some(d) => d,
        };
        let next = self.next.unwrap();
        if self.finish.map_or(false, |f| next >= f) {
            self.start = None;
        } else {
            self.start = Some(next);
            self.end_of_duration = Some(dur.add(next));
        }
        self.next = None;
        self.resolve_end();
        Ok(())
    }

    pub fn inclusive_end(&self) -> Option<Date> {
        self.end_of_duration.map(|e| e - 1)
    }
}

/// parse_date_expr: try a date first, then a period expression and use its begin.
pub fn date_interval_begin(s: &str) -> R<Date> {
    if let Ok(d) = parse_date(s) {
        return Ok(d);
    }
    let iv = Interval::parse(s)?;
    match iv.begin()? {
        Some(d) => Ok(d),
        None => err(format!("Invalid date: {}", s)),
    }
}
