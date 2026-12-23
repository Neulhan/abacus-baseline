// Dynamic values: the expression engine's data model.
use crate::amount::*;
use crate::rational::*;
use crate::regex::Regex;
use crate::times::*;
use crate::util::*;
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Mask {
    pub re: Rc<Regex>,
    pub text: String,
}
impl Mask {
    pub fn new(pat: &str) -> R<Mask> {
        match Regex::new(pat, true) {
            Ok(re) => Ok(Mask { re: Rc::new(re), text: pat.to_string() }),
            Err(e) => err(e),
        }
    }
    pub fn matches(&self, s: &str) -> bool {
        self.re.is_match(s)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Balance {
    pub amounts: Vec<Amount>,
}

impl Balance {
    pub fn new() -> Balance {
        Balance { amounts: vec![] }
    }
    pub fn from_amount(a: &Amount) -> Balance {
        let mut b = Balance::new();
        let _ = b.add_amount(a);
        b
    }
    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty()
    }
    pub fn add_amount(&mut self, a: &Amount) -> R<()> {
        if a.is_null() {
            return err("Cannot add an uninitialized amount to a balance");
        }
        if a.is_realzero() {
            return Ok(());
        }
        for x in self.amounts.iter_mut() {
            if x.comm == a.comm {
                return x.add(a);
            }
        }
        self.amounts.push(a.clone());
        Ok(())
    }
    pub fn sub_amount(&mut self, a: &Amount) -> R<()> {
        if a.is_null() {
            return err("Cannot subtract an uninitialized amount from a balance");
        }
        if a.is_realzero() {
            return Ok(());
        }
        for i in 0..self.amounts.len() {
            if self.amounts[i].comm == a.comm {
                self.amounts[i].sub(a)?;
                if self.amounts[i].is_realzero() {
                    self.amounts.remove(i);
                }
                return Ok(());
            }
        }
        self.amounts.push(a.negated());
        Ok(())
    }
    pub fn add_balance(&mut self, b: &Balance) -> R<()> {
        for a in &b.amounts {
            self.add_amount(a)?;
        }
        Ok(())
    }
    pub fn sub_balance(&mut self, b: &Balance) -> R<()> {
        for a in &b.amounts {
            self.sub_amount(a)?;
        }
        Ok(())
    }
    pub fn negated(&self) -> Balance {
        Balance { amounts: self.amounts.iter().map(|a| a.negated()).collect() }
    }
    pub fn is_zero(&self) -> bool {
        self.amounts.iter().all(|a| a.is_zero())
    }
    pub fn is_realzero(&self) -> bool {
        self.amounts.iter().all(|a| a.is_realzero())
    }
    pub fn sorted(&self) -> Vec<Amount> {
        let mut v: Vec<Amount> = self.amounts.iter().filter(|a| !a.is_null()).cloned().collect();
        v.sort_by(|a, b| compare_by_commodity(a, b));
        v
    }
    pub fn strip_annotations(&self, keep: &KeepDetails) -> Balance {
        if self.amounts.iter().all(|a| keep.keep_all(a.comm)) {
            return self.clone();
        }
        let mut t = Balance::new();
        for a in &self.amounts {
            let _ = t.add_amount(&a.strip_annotations(keep));
        }
        t
    }
    pub fn commodity_amount(&self, c: Option<CommId>) -> R<Option<Amount>> {
        match c {
            None => {
                if self.amounts.len() == 1 {
                    return Ok(Some(self.amounts[0].clone()));
                } else if self.amounts.len() > 1 {
                    let t = self.strip_annotations(&KeepDetails::default());
                    if t.amounts.len() == 1 {
                        return Ok(Some(t.amounts[0].clone()));
                    }
                    return err(format!("Requested amount of a balance with multiple commodities: {}", t.to_display()));
                }
                Ok(None)
            }
            Some(c) => Ok(self.amounts.iter().find(|a| a.comm == c).cloned()),
        }
    }
    pub fn to_display(&self) -> String {
        let (s, _) = self.print(-1, -1, 0);
        s
    }
    /// print like balance_t::print. Returns (text, lines)
    pub fn print(&self, first_width: i32, latter_width: i32, flags: u32) -> (String, usize) {
        let mut eff_first = first_width;
        let mut eff_latter = if latter_width < 0 { first_width } else { latter_width };
        if first_width > 0 && flags & PRINT_RIGHT_JUSTIFY != 0 && flags & PRINT_FIT_TO_WIDEST != 0 {
            let mut widest = 0;
            for a in self.sorted() {
                if a.is_zero() && flags & PRINT_SHOW_ZEROS == 0 {
                    continue;
                }
                let w = str_width(&a.print(flags)) as i32;
                if w > widest {
                    widest = w;
                }
            }
            let extra = (widest - first_width).max(0);
            eff_first += extra;
            eff_latter += extra;
        }
        let mut out = String::new();
        let mut first = true;
        let mut lines = 0;
        for a in self.sorted() {
            if a.is_zero() && flags & PRINT_SHOW_ZEROS == 0 {
                continue;
            }
            let width;
            if !first {
                out.push('\n');
                width = eff_latter;
            } else {
                first = false;
                width = eff_first;
            }
            lines += 1;
            let buf = a.print(flags);
            out.push_str(&justify(&buf, width, flags & PRINT_RIGHT_JUSTIFY != 0, flags & PRINT_COLORIZE != 0 && a.sign() < 0));
        }
        if first {
            // all zero
            let w = if eff_first > 0 { eff_first as usize } else { 0 };
            if flags & PRINT_RIGHT_JUSTIFY != 0 {
                out.push_str(&format!("{:>w$}", 0, w = w));
            } else {
                out.push_str(&format!("{:<w$}", 0, w = w));
            }
            lines = 1;
        }
        (out, lines)
    }
}

pub fn justify(s: &str, width: i32, right: bool, _color: bool) -> String {
    if width <= 0 {
        return s.to_string();
    }
    let w = str_width(s);
    let width = width as usize;
    if w >= width {
        return s.to_string();
    }
    let pad = " ".repeat(width - w);
    if right {
        format!("{}{}", pad, s)
    } else {
        format!("{}{}", s, pad)
    }
}

#[derive(Clone, Debug)]
pub enum Value {
    Void,
    Bool(bool),
    DateTime(i64),
    Date(i32),
    Int(i64),
    Amount(Amount),
    Balance(Balance),
    Str(String),
    Mask(Mask),
    Seq(Vec<Value>),
    Commodity(CommId),
    Expr(Rc<crate::expr::Node>),
}

impl Value {
    pub fn label(&self) -> &'static str {
        match self {
            Value::Void => "an uninitialized value",
            Value::Bool(_) => "a boolean",
            Value::DateTime(_) => "a date/time",
            Value::Date(_) => "a date",
            Value::Int(_) => "an integer",
            Value::Amount(_) => "an amount",
            Value::Balance(_) => "a balance",
            Value::Commodity(_) => "a commodity",
            Value::Str(_) => "a string",
            Value::Mask(_) => "a regex",
            Value::Seq(_) => "a sequence",
            Value::Expr(_) => "an expression",
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Void)
    }
    pub fn from_bool(b: bool) -> Value {
        Value::Bool(b)
    }
    pub fn to_boolean(&self) -> R<bool> {
        Ok(match self {
            Value::Void => false,
            Value::Bool(b) => *b,
            Value::Int(i) => *i != 0,
            Value::Amount(a) => !a.is_zero(),
            Value::Balance(b) => !b.is_zero(),
            Value::Str(s) => !s.is_empty(),
            Value::Date(_) | Value::DateTime(_) => true,
            Value::Seq(v) => !v.is_empty(),
            Value::Mask(_) => true,
            Value::Commodity(_) => true,
            Value::Expr(_) => true,
        })
    }
    pub fn to_long(&self) -> R<i64> {
        match self {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(*b as i64),
            Value::Amount(a) => Ok(a.to_long()),
            Value::Str(s) => s.trim().parse::<i64>().map_err(|_| mkerr(format!("Cannot convert {} to an integer", "a string"))),
            Value::Void => Ok(0),
            Value::Balance(b) => {
                if b.amounts.len() == 1 {
                    Ok(b.amounts[0].to_long())
                } else {
                    err("Cannot convert a balance to an integer")
                }
            }
            _ => err(format!("Cannot convert {} to an integer", self.label())),
        }
    }
    pub fn to_amount(&self) -> R<Amount> {
        match self {
            Value::Amount(a) => Ok(a.clone()),
            Value::Int(i) => Ok(Amount::from_i(*i)),
            Value::Bool(b) => Ok(Amount::from_i(*b as i64)),
            Value::Balance(b) => {
                if b.amounts.len() == 1 {
                    Ok(b.amounts[0].clone())
                } else if b.amounts.is_empty() {
                    Ok(Amount::from_i(0))
                } else {
                    err("Cannot convert a balance with multiple commodities to an amount")
                }
            }
            Value::Void => Ok(Amount::from_i(0)),
            Value::Str(s) => Amount::parse_str(s, 0),
            _ => err(format!("Cannot convert {} to an amount", self.label())),
        }
    }
    pub fn to_balance(&self) -> R<Balance> {
        match self {
            Value::Balance(b) => Ok(b.clone()),
            Value::Amount(a) => Ok(Balance::from_amount(a)),
            Value::Int(i) => Ok(Balance::from_amount(&Amount::from_i(*i))),
            Value::Void => Ok(Balance::new()),
            _ => err(format!("Cannot convert {} to a balance", self.label())),
        }
    }
    pub fn to_string_val(&self) -> String {
        match self {
            Value::Str(s) => s.clone(),
            Value::Commodity(c) => comm_symbol(*c),
            Value::Void => String::new(),
            other => other.print_plain(),
        }
    }
    pub fn to_date(&self) -> R<Date> {
        match self {
            Value::Date(d) => Ok(*d),
            Value::DateTime(t) => Ok(t.div_euclid(86400) as i32),
            Value::Str(s) => parse_date(s),
            _ => err(format!("Cannot convert {} to a date", self.label())),
        }
    }
    pub fn to_datetime(&self) -> R<i64> {
        match self {
            Value::DateTime(t) => Ok(*t),
            Value::Date(d) => Ok(*d as i64 * 86400),
            Value::Str(s) => parse_datetime(s),
            _ => err(format!("Cannot convert {} to a date/time", self.label())),
        }
    }

    /// Print without width (value_t::print with no widths)
    pub fn print_plain(&self) -> String {
        self.print(-1, -1, 0)
    }

    pub fn print(&self, first_width: i32, latter_width: i32, flags: u32) -> String {
        let mut out = String::new();
        match self {
            Value::Void => {}
            Value::Bool(b) => {
                let s = if *b { "1" } else { "0" };
                out.push_str(&pad_to(s, first_width, flags));
            }
            Value::DateTime(t) => {
                let s = if crate::report::date_format_is_set() { format_datetime_printed(*t) } else { format_datetime_written(*t) };
                out.push_str(&pad_to(&s, first_width, flags));
            }
            Value::Date(d) => {
                let s = if crate::report::date_format_is_set() { format_date_printed(*d) } else { format_date_written(*d) };
                out.push_str(&pad_to(&s, first_width, flags));
            }
            Value::Int(i) => {
                out.push_str(&pad_to(&i.to_string(), first_width, flags));
            }
            Value::Amount(a) => {
                if a.is_zero() {
                    out.push_str(&pad_to("0", first_width, flags));
                } else {
                    let buf = a.print(flags);
                    out.push_str(&justify(&buf, first_width, flags & PRINT_RIGHT_JUSTIFY != 0, flags & PRINT_COLORIZE != 0 && a.sign() < 0));
                }
            }
            Value::Balance(b) => {
                out.push_str(&b.print(first_width, latter_width, flags).0);
            }
            Value::Commodity(c) => {
                out.push_str(&justify(&comm_symbol(*c), first_width, flags & PRINT_RIGHT_JUSTIFY != 0, false));
            }
            Value::Str(s) => {
                if first_width > 0 {
                    out.push_str(&justify(s, first_width, flags & PRINT_RIGHT_JUSTIFY != 0, false));
                } else {
                    out.push_str(s);
                }
            }
            Value::Mask(m) => {
                out.push('/');
                out.push_str(&m.text);
                out.push('/');
            }
            Value::Seq(v) => {
                out.push('(');
                let mut first = true;
                for x in v {
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    out.push_str(&x.print(first_width, latter_width, flags));
                }
                out.push(')');
            }
            Value::Expr(n) => {
                out.push_str("<#EXPR ");
                out.push_str(&n.to_text());
                out.push('>');
            }
        }
        out
    }

    pub fn simplify(&mut self) {
        if self.is_null() {
            return;
        }
        if self.is_realzero() {
            *self = Value::Int(0);
            return;
        }
        if let Value::Balance(b) = self {
            if b.amounts.len() == 1 {
                *self = Value::Amount(b.amounts[0].clone());
            }
        }
    }
    pub fn is_realzero(&self) -> bool {
        match self {
            Value::Void => true,
            Value::Bool(b) => !*b,
            Value::Int(i) => *i == 0,
            Value::Amount(a) => a.is_realzero(),
            Value::Balance(b) => b.is_realzero(),
            Value::Str(s) => s.is_empty(),
            Value::Seq(v) => v.is_empty(),
            _ => false,
        }
    }
    pub fn is_zero(&self) -> bool {
        match self {
            Value::Amount(a) => a.is_zero(),
            Value::Balance(b) => b.is_zero(),
            other => other.is_realzero(),
        }
    }

    // ---------- arithmetic ----------
    pub fn add(&mut self, val: &Value) -> R<()> {
        if val.is_null() {
            return Ok(());
        }
        match self {
            Value::Str(s) => {
                s.push_str(&val.to_string_val());
                return Ok(());
            }
            Value::Commodity(c) => {
                *self = Value::Str(comm_symbol(*c));
                return self.add(val);
            }
            Value::Seq(v) => {
                if let Value::Seq(w) = val {
                    if v.len() == w.len() {
                        for (a, b) in v.iter_mut().zip(w.iter()) {
                            a.add(b)?;
                        }
                        return Ok(());
                    }
                    return err("Cannot add sequences of different lengths");
                }
                v.push(val.clone());
                return Ok(());
            }
            _ => {}
        }
        let this = std::mem::replace(self, Value::Void);
        let r = match (this, val) {
            (Value::Void, v) => Ok(v.clone()),
            (Value::DateTime(t), Value::Int(i)) => Ok(Value::DateTime(t + i)),
            (Value::DateTime(t), Value::Amount(a)) => Ok(Value::DateTime(t + a.to_long())),
            (Value::Date(d), Value::Int(i)) => Ok(Value::Date(d + *i as i32)),
            (Value::Date(d), Value::Amount(a)) => Ok(Value::Date(d + a.to_long() as i32)),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
            (Value::Int(a), Value::Amount(b)) => {
                if b.has_commodity() {
                    let mut bal = Balance::from_amount(&Amount::from_i(a));
                    bal.add_amount(b)?;
                    Ok(Value::Balance(bal))
                } else {
                    let mut x = Amount::from_i(a);
                    x.add(b)?;
                    Ok(Value::Amount(x))
                }
            }
            (Value::Int(a), Value::Balance(b)) => {
                let mut bal = Balance::from_amount(&Amount::from_i(a));
                bal.add_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (Value::Amount(mut a), Value::Int(i)) => {
                if a.has_commodity() {
                    let mut bal = Balance::from_amount(&a);
                    bal.add_amount(&Amount::from_i(*i))?;
                    Ok(Value::Balance(bal))
                } else {
                    a.add(&Amount::from_i(*i))?;
                    Ok(Value::Amount(a))
                }
            }
            (Value::Amount(mut a), Value::Amount(b)) => {
                if a.comm != b.comm {
                    let mut bal = Balance::from_amount(&a);
                    bal.add_amount(b)?;
                    Ok(Value::Balance(bal))
                } else {
                    a.add(b)?;
                    Ok(Value::Amount(a))
                }
            }
            (Value::Amount(a), Value::Balance(b)) => {
                let mut bal = Balance::from_amount(&a);
                bal.add_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Int(i)) => {
                bal.add_amount(&Amount::from_i(*i))?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Amount(a)) => {
                bal.add_amount(a)?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Balance(b)) => {
                bal.add_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (other, v) => {
                add_error_context(&format!("While adding {} to {}:", v.print_plain(), other.print_plain()));
                let l = other.label();
                *self = other;
                err(format!("Cannot add {} to {}", v.label(), l))
            }
        };
        match r {
            Ok(v) => {
                *self = v;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub fn sub(&mut self, val: &Value) -> R<()> {
        if val.is_null() {
            return Ok(());
        }
        let this = std::mem::replace(self, Value::Void);
        let r = match (this, val) {
            (Value::Void, v) => {
                let mut t = v.clone();
                t.negate()?;
                Ok(t)
            }
            (Value::DateTime(t), Value::Int(i)) => Ok(Value::DateTime(t - i)),
            (Value::DateTime(t), Value::DateTime(u)) => Ok(Value::Int(t - u)),
            (Value::DateTime(t), Value::Amount(a)) => Ok(Value::DateTime(t - a.to_long())),
            (Value::Date(d), Value::Int(i)) => Ok(Value::Date(d - *i as i32)),
            (Value::Date(d), Value::Date(e)) => Ok(Value::Int((d - e) as i64)),
            (Value::Date(d), Value::Amount(a)) => Ok(Value::Date(d - a.to_long() as i32)),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a - b)),
            (Value::Int(a), Value::Amount(b)) => {
                if b.has_commodity() {
                    let mut bal = Balance::from_amount(&Amount::from_i(a));
                    bal.sub_amount(b)?;
                    Ok(Value::Balance(bal))
                } else {
                    let mut x = Amount::from_i(a);
                    x.sub(b)?;
                    Ok(Value::Amount(x))
                }
            }
            (Value::Int(a), Value::Balance(b)) => {
                let mut bal = Balance::from_amount(&Amount::from_i(a));
                bal.sub_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (Value::Amount(mut a), Value::Int(i)) => {
                if a.has_commodity() {
                    let mut bal = Balance::from_amount(&a);
                    bal.sub_amount(&Amount::from_i(*i))?;
                    Ok(Value::Balance(bal))
                } else {
                    a.sub(&Amount::from_i(*i))?;
                    Ok(Value::Amount(a))
                }
            }
            (Value::Amount(mut a), Value::Amount(b)) => {
                if a.comm != b.comm {
                    let mut bal = Balance::from_amount(&a);
                    bal.sub_amount(b)?;
                    Ok(Value::Balance(bal))
                } else {
                    a.sub(b)?;
                    Ok(Value::Amount(a))
                }
            }
            (Value::Amount(a), Value::Balance(b)) => {
                let mut bal = Balance::from_amount(&a);
                bal.sub_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Int(i)) => {
                bal.sub_amount(&Amount::from_i(*i))?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Amount(a)) => {
                bal.sub_amount(a)?;
                Ok(Value::Balance(bal))
            }
            (Value::Balance(mut bal), Value::Balance(b)) => {
                bal.sub_balance(b)?;
                Ok(Value::Balance(bal))
            }
            (other, v) => {
                add_error_context(&format!("While subtracting {} from {}:", v.print_plain(), other.print_plain()));
                let l = other.label();
                *self = other;
                err(format!("Cannot subtract {} from {}", v.label(), l))
            }
        };
        match r {
            Ok(v) => {
                *self = v;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub fn mul(&mut self, val: &Value) -> R<()> {
        let this = std::mem::replace(self, Value::Void);
        let r: R<Value> = match (this, val) {
            (Value::Void, _) => Ok(Value::Void),
            (_, Value::Void) => Ok(Value::Void),
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
            (Value::Int(a), Value::Amount(b)) => {
                let mut x = Amount::from_i(a);
                x.mul(b)?;
                Ok(Value::Amount(x))
            }
            (Value::Int(a), Value::Balance(b)) => {
                let mut bal = b.clone();
                for x in bal.amounts.iter_mut() {
                    x.mul(&Amount::from_i(a))?;
                }
                Ok(Value::Balance(bal))
            }
            (Value::Amount(mut a), Value::Int(b)) => {
                a.mul(&Amount::from_i(*b))?;
                Ok(Value::Amount(a))
            }
            (Value::Amount(mut a), Value::Amount(b)) => {
                a.mul(b)?;
                Ok(Value::Amount(a))
            }
            (Value::Balance(mut bal), v @ (Value::Int(_) | Value::Amount(_))) => {
                let a = v.to_amount()?;
                if bal.is_realzero() {
                } else if a.is_realzero() {
                    return {
                        *self = Value::Amount(a);
                        Ok(())
                    };
                } else if !a.has_commodity() {
                    for x in bal.amounts.iter_mut() {
                        x.mul(&a)?;
                    }
                } else if bal.amounts.len() == 1 {
                    if bal.amounts[0].comm == a.comm {
                        bal.amounts[0].mul(&a)?;
                    } else {
                        return err("Cannot multiply a balance with annotated commodities by a commoditized amount");
                    }
                } else {
                    return err("Cannot multiply a multi-commodity balance by a commoditized amount");
                }
                Ok(Value::Balance(bal))
            }
            (Value::Str(s), Value::Int(n)) => Ok(Value::Str(s.repeat((*n).max(0) as usize))),
            (other, v) => {
                add_error_context(&format!("While multiplying {} by {}:", other.print_plain(), v.print_plain()));
                let l = other.label();
                *self = other;
                return err(format!("Cannot multiply {} with {}", l, v.label()));
            }
        };
        *self = r?;
        Ok(())
    }

    pub fn div(&mut self, val: &Value) -> R<()> {
        let this = std::mem::replace(self, Value::Void);
        let r: R<Value> = match (this, val) {
            (Value::Void, _) => Ok(Value::Void),
            (Value::Int(a), Value::Int(b)) => {
                if *b == 0 {
                    return err("Divide by zero");
                }
                // integer division produces amount in this engine
                let mut x = Amount::from_i(a);
                x.div(&Amount::from_i(*b))?;
                Ok(Value::Amount(x))
            }
            (Value::Int(a), Value::Amount(b)) => {
                let mut x = Amount::from_i(a);
                x.div(b)?;
                Ok(Value::Amount(x))
            }
            (Value::Amount(mut a), Value::Int(b)) => {
                a.div(&Amount::from_i(*b))?;
                Ok(Value::Amount(a))
            }
            (Value::Amount(mut a), Value::Amount(b)) => {
                a.div(b)?;
                Ok(Value::Amount(a))
            }
            (Value::Balance(mut bal), v @ (Value::Int(_) | Value::Amount(_))) => {
                let a = v.to_amount()?;
                if bal.is_realzero() {
                } else if a.is_realzero() {
                    return err("Divide by zero");
                } else if !a.has_commodity() {
                    for x in bal.amounts.iter_mut() {
                        x.div(&a)?;
                    }
                } else if bal.amounts.len() == 1 {
                    if bal.amounts[0].comm == a.comm {
                        bal.amounts[0].div(&a)?;
                    } else {
                        return err("Cannot divide a balance with annotated commodities by a commoditized amount");
                    }
                } else {
                    return err("Cannot divide a multi-commodity balance by a commoditized amount");
                }
                Ok(Value::Balance(bal))
            }
            (other, v) => {
                add_error_context(&format!("While dividing {} by {}:", other.print_plain(), v.print_plain()));
                let l = other.label();
                *self = other;
                return err(format!("Cannot divide {} by {}", l, v.label()));
            }
        };
        *self = r?;
        Ok(())
    }

    pub fn negate(&mut self) -> R<()> {
        match self {
            Value::Void => {
                *self = Value::Int(0);
                Ok(())
            }
            Value::Bool(b) => {
                *self = Value::Bool(!*b);
                Ok(())
            }
            Value::Int(i) => {
                *i = -*i;
                Ok(())
            }
            Value::Amount(a) => {
                a.in_place_negate();
                Ok(())
            }
            Value::Balance(b) => {
                *b = b.negated();
                Ok(())
            }
            Value::Seq(v) => {
                for x in v.iter_mut() {
                    x.negate()?;
                }
                Ok(())
            }
            _ => {
                add_error_context(&format!("While negating {}:", self.print_plain()));
                err(format!("Cannot negate {}", self.label()))
            }
        }
    }
    pub fn negated(&self) -> R<Value> {
        let mut t = self.clone();
        t.negate()?;
        Ok(t)
    }
    pub fn not(&self) -> R<Value> {
        Ok(Value::Bool(!self.to_boolean()?))
    }

    pub fn abs(&self) -> R<Value> {
        match self {
            Value::Int(i) => Ok(Value::Int(i.abs())),
            Value::Amount(a) => Ok(Value::Amount(a.abs())),
            Value::Balance(b) => {
                let mut r = Balance::new();
                for a in &b.amounts {
                    r.add_amount(&a.abs())?;
                }
                Ok(Value::Balance(r))
            }
            Value::Seq(v) => Ok(Value::Seq(v.iter().map(|x| x.abs()).collect::<R<Vec<_>>>()?)),
            _ => {
                add_error_context(&format!("While taking abs of {}:", self.print_plain()));
                err(format!("Cannot abs {}", self.label()))
            }
        }
    }

    pub fn strip_annotations(&self, keep: &KeepDetails) -> Value {
        match self {
            Value::Amount(a) => Value::Amount(a.strip_annotations(keep)),
            Value::Balance(b) => Value::Balance(b.strip_annotations(keep)),
            Value::Seq(v) => Value::Seq(v.iter().map(|x| x.strip_annotations(keep)).collect()),
            other => other.clone(),
        }
    }

    pub fn is_equal_to(&self, val: &Value) -> R<bool> {
        match (self, val) {
            (Value::Void, v) => return Ok(v.is_realzero()),
            (v, Value::Void) => return Ok(v.is_realzero()),
            (Value::Bool(a), Value::Bool(b)) => return Ok(a == b),
            (Value::Bool(a), b) => return Ok(*a == b.to_boolean()?),
            (Value::DateTime(a), Value::DateTime(b)) => return Ok(a == b),
            (Value::DateTime(a), Value::Date(b)) => return Ok(*a == *b as i64 * 86400),
            (Value::Date(a), Value::Date(b)) => return Ok(a == b),
            (Value::Date(a), Value::DateTime(b)) => return Ok(*a as i64 * 86400 == *b),
            (Value::Int(a), Value::Int(b)) => return Ok(a == b),
            (Value::Int(a), Value::Amount(b)) => return Ok(b.equals(&Amount::from_i(*a))),
            (Value::Int(a), Value::Balance(b)) => return Ok(b.amounts.len() == 1 && b.amounts[0].equals(&Amount::from_i(*a)) || (*a == 0 && b.is_realzero())),
            (Value::Amount(a), Value::Int(b)) => return Ok(a.equals(&Amount::from_i(*b))),
            (Value::Amount(a), Value::Amount(b)) => return Ok(a.equals(b)),
            (Value::Amount(a), Value::Balance(b)) => return Ok(b.amounts.len() == 1 && b.amounts[0].equals(a)),
            (Value::Balance(a), Value::Int(b)) => return Ok(a.amounts.len() == 1 && a.amounts[0].equals(&Amount::from_i(*b)) || (*b == 0 && a.is_realzero())),
            (Value::Balance(a), Value::Amount(b)) => return Ok(a.amounts.len() == 1 && a.amounts[0].equals(b)),
            (Value::Balance(a), Value::Balance(b)) => {
                if a.amounts.len() != b.amounts.len() {
                    return Ok(false);
                }
                return Ok(a.amounts.iter().all(|x| b.amounts.iter().any(|y| x.equals(y))));
            }
            (Value::Commodity(a), Value::Commodity(b)) => return Ok(a == b),
            (Value::Str(a), Value::Str(b)) => return Ok(a == b),
            (Value::Str(a), Value::Commodity(b)) | (Value::Commodity(b), Value::Str(a)) => {
                return Ok(with_pool(|p| p.find(a)).map_or(false, |c| c == *b));
            }
            (Value::Mask(a), Value::Mask(b)) => return Ok(a.text == b.text),
            (Value::Seq(a), Value::Seq(b)) => {
                if a.len() != b.len() {
                    return Ok(false);
                }
                for (x, y) in a.iter().zip(b.iter()) {
                    if !x.is_equal_to(y)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            _ => {}
        }
        add_error_context(&format!("While comparing equality of {} and {}:", self.print_plain(), val.print_plain()));
        err(format!("Cannot compare {} to {}", self.label(), val.label()))
    }

    fn cmp_amounts_loose(a: &Amount, b: &Amount) -> Ordering {
        if a.comm == b.comm || !a.has_commodity() || !b.has_commodity() {
            a.cmp_val(b)
        } else {
            compare_by_commodity(a, b)
        }
    }

    /// Ordering for `<` and `>` operators; error if incomparable.
    pub fn compare(&self, val: &Value) -> R<Ordering> {
        match (self, val) {
            (Value::Void, Value::Void) => return Ok(Ordering::Equal),
            (Value::Void, _) => return Ok(Ordering::Less),
            (_, Value::Void) => return Ok(Ordering::Greater),
            (Value::Bool(a), Value::Bool(b)) => return Ok(a.cmp(b)),
            (Value::DateTime(a), Value::DateTime(b)) => return Ok(a.cmp(b)),
            (Value::Date(a), Value::Date(b)) => return Ok(a.cmp(b)),
            (Value::Date(a), Value::DateTime(b)) => return Ok((*a as i64 * 86400).cmp(b)),
            (Value::DateTime(a), Value::Date(b)) => return Ok(a.cmp(&(*b as i64 * 86400))),
            (Value::Int(a), Value::Int(b)) => return Ok(a.cmp(b)),
            (Value::Int(a), Value::Amount(b)) => return Ok(Amount::from_i(*a).cmp_val(b)),
            (Value::Amount(a), Value::Int(b)) => return Ok(a.cmp_val(&Amount::from_i(*b))),
            (Value::Amount(a), Value::Amount(b)) => return Ok(Self::cmp_amounts_loose(a, b)),
            (Value::Int(a), Value::Balance(b)) => return Ok(Amount::from_i(*a).cmp_val(&val.to_amount()?).then(Ordering::Equal)).map(|o| { let _ = b; o }),
            (Value::Balance(a), Value::Int(_)) | (Value::Balance(a), Value::Amount(_)) => {
                let v = val.to_amount()?;
                let mut any = false;
                let mut ord = Ordering::Equal;
                for x in &a.amounts {
                    any = true;
                    ord = x.cmp_val(&v);
                }
                if !any {
                    return Ok(Ordering::Equal);
                }
                return Ok(ord);
            }
            (Value::Amount(a), Value::Balance(_)) => return Ok(a.cmp_val(&val.to_amount()?)),
            (Value::Balance(_), Value::Balance(_)) => return Ok(self.to_amount()?.cmp_val(&val.to_amount()?)),
            (Value::Str(a), Value::Str(b)) => return Ok(a.cmp(b)),
            (Value::Commodity(_), Value::Commodity(_)) | (Value::Commodity(_), Value::Str(_)) | (Value::Str(_), Value::Commodity(_)) => {
                return Ok(self.to_string_val().cmp(&val.to_string_val()))
            }
            (Value::Seq(a), Value::Seq(b)) => {
                for (x, y) in a.iter().zip(b.iter()) {
                    let o = x.compare(y)?;
                    if o != Ordering::Equal {
                        return Ok(o);
                    }
                }
                return Ok(a.len().cmp(&b.len()));
            }
            _ => {}
        }
        add_error_context(&format!("While comparing if {} is less than {}:", self.print_plain(), val.print_plain()));
        err(format!("Cannot compare {} to {}", self.label(), val.label()))
    }
}

fn pad_to(s: &str, width: i32, flags: u32) -> String {
    if width > 0 {
        justify(s, width, flags & PRINT_RIGHT_JUSTIFY != 0, false)
    } else {
        s.to_string()
    }
}

pub fn add_or_set(v: &mut Value, a: &Value) -> R<()> {
    if v.is_null() {
        *v = a.clone();
        Ok(())
    } else {
        v.add(a)
    }
}

pub fn q_from_i(n: i64) -> Q {
    Q::int(n as I)
}
