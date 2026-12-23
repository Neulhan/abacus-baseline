// Value expression parser and evaluator.
use crate::amount::*;
use crate::times::*;
use crate::util::*;
use crate::value::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Value,
    Ident,
    Not,
    Neg,
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
    Query,
    Colon,
    Cons,
    Seq,
    Define,
    Lookup,
    Lambda,
    Call,
    Match,
    EMatch,
}

#[derive(Debug)]
pub struct Node {
    pub kind: Kind,
    pub left: Option<Rc<Node>>,
    pub right: Option<Rc<Node>>,
    pub value: Value,
    pub ident: String,
}

pub type NodeP = Rc<Node>;

impl Node {
    pub fn new(kind: Kind) -> Node {
        Node { kind, left: None, right: None, value: Value::Void, ident: String::new() }
    }
    pub fn bin(kind: Kind, l: NodeP, r: Option<NodeP>) -> NodeP {
        Rc::new(Node { kind, left: Some(l), right: r, value: Value::Void, ident: String::new() })
    }
    pub fn val(v: Value) -> NodeP {
        Rc::new(Node { kind: Kind::Value, left: None, right: None, value: v, ident: String::new() })
    }
    pub fn ident(s: &str) -> NodeP {
        Rc::new(Node { kind: Kind::Ident, left: None, right: None, value: Value::Void, ident: s.to_string() })
    }
    pub fn call(name: &str, args: Vec<NodeP>) -> NodeP {
        let mut arg: Option<NodeP> = None;
        for a in args.into_iter().rev() {
            arg = Some(match arg {
                None => a,
                Some(rest) => Node::bin(Kind::Cons, a, Some(rest)),
            });
        }
        Node::bin(Kind::Call, Node::ident(name), arg)
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        self.print(&mut s, None, &mut None, &mut None);
        s
    }

    fn dump_value(v: &Value) -> String {
        match v {
            Value::Void => "null".into(),
            Value::Bool(b) => (if *b { "true" } else { "false" }).into(),
            Value::DateTime(t) => format!("[{}]", format_datetime_written(*t)),
            Value::Date(d) => format!("[{}]", format_date_written(*d)),
            Value::Int(i) => i.to_string(),
            Value::Amount(a) => format!("{{{}}}", a.to_string()),
            Value::Balance(b) => b.to_display(),
            Value::Commodity(c) => comm_qualified(*c),
            Value::Str(s) => {
                let mut o = String::from("\"");
                for ch in s.chars() {
                    match ch {
                        '"' => o.push_str("\\\""),
                        '\\' => o.push_str("\\\\"),
                        c => o.push(c),
                    }
                }
                o.push('"');
                o
            }
            Value::Mask(m) => {
                let mut o = String::from("/");
                for ch in m.text.chars() {
                    match ch {
                        '/' => o.push_str("\\/"),
                        '\\' => o.push_str("\\\\"),
                        c => o.push(c),
                    }
                }
                o.push('/');
                o
            }
            Value::Seq(v) => {
                let parts: Vec<String> = v.iter().map(Node::dump_value).collect();
                format!("({})", parts.join(", "))
            }
            Value::Expr(n) => format!("<#EXPR {}>", n.to_text()),
        }
    }

    /// Print the expression; if `find` is given, record start/end of that node.
    fn print(&self, out: &mut String, find: Option<*const Node>, start: &mut Option<usize>, end: &mut Option<usize>) -> bool {
        let mut found = false;
        let me = self as *const Node;
        if find == Some(me) {
            *start = Some(out.chars().count());
            found = true;
        }
        let paren = !matches!(self.kind, Kind::Value | Kind::Ident | Kind::Call | Kind::Define);
        if paren {
            out.push('(');
        }
        let mut bin = |sym: &str, out: &mut String, found: &mut bool, s: &Node| {
            if let Some(l) = &s.left {
                if l.print(out, find, start, end) {
                    *found = true;
                }
            }
            out.push_str(sym);
            if let Some(r) = &s.right {
                if r.print(out, find, start, end) {
                    *found = true;
                }
            }
        };
        match self.kind {
            Kind::Value => out.push_str(&Node::dump_value(&self.value)),
            Kind::Ident => out.push_str(&self.ident),
            Kind::Not | Kind::Neg => {
                out.push_str(if self.kind == Kind::Not { "! " } else { "- " });
                if let Some(l) = &self.left {
                    if l.print(out, find, start, end) {
                        found = true;
                    }
                }
            }
            Kind::Add => bin(" + ", out, &mut found, self),
            Kind::Sub => bin(" - ", out, &mut found, self),
            Kind::Mul => bin(" * ", out, &mut found, self),
            Kind::Div => bin(" / ", out, &mut found, self),
            Kind::Eq => bin(" == ", out, &mut found, self),
            Kind::Lt => bin(" < ", out, &mut found, self),
            Kind::Lte => bin(" <= ", out, &mut found, self),
            Kind::Gt => bin(" > ", out, &mut found, self),
            Kind::Gte => bin(" >= ", out, &mut found, self),
            Kind::And => bin(" & ", out, &mut found, self),
            Kind::Or => bin(" | ", out, &mut found, self),
            Kind::Query => bin(" ? ", out, &mut found, self),
            Kind::Colon => bin(" : ", out, &mut found, self),
            Kind::Define => bin(" = ", out, &mut found, self),
            Kind::Lookup => bin(".", out, &mut found, self),
            Kind::Lambda => bin(" -> ", out, &mut found, self),
            Kind::Match => bin(" =~ ", out, &mut found, self),
            Kind::EMatch => bin(" ==~ ", out, &mut found, self),
            Kind::Cons => {
                if let Some(l) = &self.left {
                    if l.print(out, find, start, end) {
                        found = true;
                    }
                }
                if let Some(r) = &self.right {
                    out.push_str(", ");
                    if r.print(out, find, start, end) {
                        found = true;
                    }
                }
            }
            Kind::Seq => {
                if let Some(l) = &self.left {
                    if l.print(out, find, start, end) {
                        found = true;
                    }
                }
                if let Some(r) = &self.right {
                    out.push_str("; ");
                    if r.print(out, find, start, end) {
                        found = true;
                    }
                }
            }
            Kind::Call => {
                if let Some(l) = &self.left {
                    if l.print(out, find, start, end) {
                        found = true;
                    }
                }
                match &self.right {
                    Some(r) => {
                        if r.kind == Kind::Cons {
                            if r.print(out, find, start, end) {
                                found = true;
                            }
                        } else {
                            out.push('(');
                            if r.print(out, find, start, end) {
                                found = true;
                            }
                            out.push(')');
                        }
                    }
                    None => out.push_str("()"),
                }
            }
        }
        if paren {
            out.push(')');
        }
        if find == Some(me) {
            *end = Some(out.chars().count());
        }
        found
    }
}

pub fn op_context(root: &Node, locus: Option<*const Node>) -> String {
    let mut buf = String::from("  ");
    let mut start = None;
    let mut end = None;
    let pre = buf.chars().count();
    let found = {
        let mut body = String::new();
        let f = root.print(&mut body, locus, &mut start, &mut end);
        buf.push_str(&body);
        f
    };
    if found {
        let s = start.unwrap() as i64 + pre as i64 - 1;
        let e = end.unwrap() as i64 + pre as i64 - 1;
        buf.push('\n');
        let mut i = 0;
        while i <= e {
            buf.push(if i > s { '^' } else { ' ' });
            i += 1;
        }
    }
    buf
}

// ---------------- tokenizer ----------------

#[derive(Clone, Debug)]
enum Tok {
    Eof,
    LParen,
    RParen,
    Value(Value),
    Ident(String),
    And,
    Or,
    KwIf,
    KwElse,
    KwDiv,
    Not,
    NEq,
    NMatch,
    Minus,
    Arrow,
    Plus,
    Star,
    Query,
    Colon,
    Slash,
    Eq,
    Match,
    EMatch,
    Assign,
    Lt,
    Lte,
    Gt,
    Gte,
    Dot,
    Comma,
    Semi,
}

impl PartialEq for Tok {
    fn eq(&self, o: &Tok) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }
}

#[derive(Clone, Copy)]
pub struct PFlags {
    pub op_context: bool,
    pub single: bool,
    pub partial: bool,
    pub no_assign: bool,
    pub no_migrate: bool,
    pub no_reduce: bool,
}

struct Lexer<'a> {
    s: &'a str,
    pos: usize,
    look: Option<(Tok, usize, usize)>,
}

pub struct Parser<'a> {
    lx: Lexer<'a>,
    depth: usize,
}

fn expected(wanted: char, c: Option<char>) -> Error {
    match c {
        None => {
            if wanted == '\0' {
                mkerr("Unexpected end of expression")
            } else {
                mkerr(format!("Missing '{}'", wanted))
            }
        }
        Some(ch) => {
            if wanted == '\0' {
                mkerr(format!("Invalid char '{}'", ch))
            } else {
                mkerr(format!("Invalid char '{}' (wanted '{}')", ch, wanted))
            }
        }
    }
}

impl<'a> Lexer<'a> {
    fn skip_ws(&mut self) {
        let b = self.s.as_bytes();
        while self.pos < b.len() && is_space(b[self.pos]) {
            self.pos += 1;
        }
    }
    fn peekc(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }

    fn next(&mut self, fl: PFlags) -> R<(Tok, usize, usize)> {
        self.skip_ws();
        let start = self.pos;
        let c = match self.peekc() {
            None => return Ok((Tok::Eof, start, start)),
            Some(c) => c,
        };
        let b = self.s.as_bytes();
        let adv = |lx: &mut Lexer, n: usize| lx.pos += n;
        let mut pflags = PARSE_NO_ANNOT | PARSE_SOFT_FAIL;
        if fl.no_migrate {
            pflags |= PARSE_NO_MIGRATE;
        }
        if fl.no_reduce {
            pflags |= PARSE_NO_REDUCE;
        }
        let t = match c {
            '&' => {
                adv(self, 1);
                if self.peekc() == Some('&') {
                    adv(self, 1);
                }
                Tok::And
            }
            '|' => {
                adv(self, 1);
                if self.peekc() == Some('|') {
                    adv(self, 1);
                }
                Tok::Or
            }
            '(' => {
                adv(self, 1);
                Tok::LParen
            }
            ')' => {
                adv(self, 1);
                Tok::RParen
            }
            '[' => {
                adv(self, 1);
                let st = self.pos;
                while self.pos < b.len() && b[self.pos] != b']' {
                    self.pos += 1;
                }
                if self.pos >= b.len() {
                    return Err(expected(']', None));
                }
                let buf = &self.s[st..self.pos];
                self.pos += 1;
                let d = crate::period::date_interval_begin(buf)?;
                Tok::Value(Value::Date(d))
            }
            '\'' => {
                adv(self, 1);
                let st = self.pos;
                while self.pos < b.len() && b[self.pos] != b'\'' {
                    self.pos += 1;
                }
                if self.pos >= b.len() {
                    return Err(expected('\'', None));
                }
                let v = self.s[st..self.pos].to_string();
                self.pos += 1;
                Tok::Value(Value::Str(v))
            }
            '"' => {
                let save = self.pos;
                let mut cur = Cursor::new(self.s);
                cur.pos = save;
                if let Ok(Some(a)) = Amount::parse(&mut cur, pflags) {
                    self.pos = cur.pos;
                    return Ok((Tok::Value(Value::Amount(a)), start, self.pos));
                }
                self.pos = save + 1;
                let st = self.pos;
                while self.pos < b.len() && b[self.pos] != b'"' {
                    self.pos += 1;
                }
                if self.pos >= b.len() {
                    return Err(expected('"', None));
                }
                let v = self.s[st..self.pos].to_string();
                self.pos += 1;
                Tok::Value(Value::Str(v))
            }
            '{' => {
                adv(self, 1);
                let mut cur = Cursor::new(self.s);
                cur.pos = self.pos;
                let a = Amount::parse(&mut cur, PARSE_NO_MIGRATE)?.ok_or_else(|| mkerr("No quantity specified for amount"))?;
                self.pos = cur.pos;
                if self.peekc() != Some('}') {
                    return Err(expected('}', self.peekc()));
                }
                adv(self, 1);
                Tok::Value(Value::Amount(a))
            }
            '!' => {
                adv(self, 1);
                match self.peekc() {
                    Some('=') => {
                        adv(self, 1);
                        Tok::NEq
                    }
                    Some('~') => {
                        adv(self, 1);
                        Tok::NMatch
                    }
                    _ => Tok::Not,
                }
            }
            '-' => {
                adv(self, 1);
                if self.peekc() == Some('>') {
                    adv(self, 1);
                    Tok::Arrow
                } else {
                    Tok::Minus
                }
            }
            '+' => {
                adv(self, 1);
                Tok::Plus
            }
            '*' => {
                adv(self, 1);
                Tok::Star
            }
            '?' => {
                adv(self, 1);
                Tok::Query
            }
            ':' => {
                adv(self, 1);
                Tok::Colon
            }
            '/' => {
                adv(self, 1);
                if fl.op_context {
                    Tok::Slash
                } else {
                    let mut pat = String::new();
                    let mut closed = false;
                    while let Some(ch) = self.peekc() {
                        self.pos += ch.len_utf8();
                        if ch == '\\' {
                            match self.peekc() {
                                Some('/') => {
                                    adv(self, 1);
                                    pat.push('/');
                                }
                                Some('\\') => {
                                    adv(self, 1);
                                    pat.push('\\');
                                }
                                _ => pat.push('\\'),
                            }
                        } else if ch == '/' {
                            closed = true;
                            break;
                        } else {
                            pat.push(ch);
                        }
                    }
                    if !closed {
                        return Err(expected('/', None));
                    }
                    Tok::Value(Value::Mask(Mask::new(&pat)?))
                }
            }
            '=' => {
                adv(self, 1);
                match self.peekc() {
                    Some('~') => {
                        adv(self, 1);
                        Tok::Match
                    }
                    Some('=') => {
                        adv(self, 1);
                        if self.peekc() == Some('~') {
                            adv(self, 1);
                            Tok::EMatch
                        } else {
                            Tok::Eq
                        }
                    }
                    _ => Tok::Assign,
                }
            }
            '<' => {
                adv(self, 1);
                if self.peekc() == Some('=') {
                    adv(self, 1);
                    Tok::Lte
                } else {
                    Tok::Lt
                }
            }
            '>' => {
                adv(self, 1);
                if self.peekc() == Some('=') {
                    adv(self, 1);
                    Tok::Gte
                } else {
                    Tok::Gt
                }
            }
            '.' if !self.s[self.pos + 1..].starts_with(|c: char| c.is_ascii_digit()) => {
                adv(self, 1);
                Tok::Dot
            }
            ',' => {
                adv(self, 1);
                Tok::Comma
            }
            ';' => {
                adv(self, 1);
                Tok::Semi
            }
            _ => {
                if matches!(c, 'a' | 'd' | 'e' | 'f' | 'i' | 'o' | 'n' | 't') {
                    let mut j = self.pos;
                    while j < b.len() && (b[j] as char).is_ascii_alphabetic() {
                        j += 1;
                    }
                    let w = &self.s[self.pos..j];
                    let t = match w {
                        "and" => Some(Tok::And),
                        "div" => Some(Tok::KwDiv),
                        "else" => Some(Tok::KwElse),
                        "false" => Some(Tok::Value(Value::Bool(false))),
                        "if" => Some(Tok::KwIf),
                        "or" => Some(Tok::Or),
                        "not" => Some(Tok::Not),
                        "true" => Some(Tok::Value(Value::Bool(true))),
                        _ => None,
                    };
                    if let Some(t) = t {
                        self.pos = j;
                        return Ok((t, start, self.pos));
                    }
                }
                let mut cur = Cursor::new(self.s);
                cur.pos = self.pos;
                match Amount::parse(&mut cur, pflags) {
                    Ok(Some(a)) => {
                        self.pos = cur.pos;
                        Tok::Value(Value::Amount(a))
                    }
                    _ => {
                        let first = self.peekc().unwrap();
                        if !(first.is_ascii_alphabetic() || first == '_') {
                            return Err(expected('\0', Some(first)));
                        }
                        let mut j = self.pos;
                        while j < b.len() && ((b[j] as char).is_ascii_alphabetic() || b[j] == b'_') {
                            j += 1;
                        }
                        let id = self.s[self.pos..j].to_string();
                        self.pos = j;
                        Tok::Ident(id)
                    }
                }
            }
        };
        Ok((t, start, self.pos))
    }
}

impl<'a> Parser<'a> {
    fn next_full(&mut self, fl: PFlags) -> R<(Tok, usize, usize)> {
        if let Some(t) = self.lx.look.take() {
            return Ok(t);
        }
        self.lx.next(fl)
    }
    fn push(&mut self, t: (Tok, usize, usize)) {
        self.lx.look = Some(t);
    }
    fn opf(fl: PFlags) -> PFlags {
        PFlags { op_context: true, ..fl }
    }

    fn value_term(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let t = self.next_full(fl)?;
        match t.0.clone() {
            Tok::Value(v) => Ok(Some(Node::val(v))),
            Tok::Ident(s) => Ok(Some(Node::ident(&s))),
            Tok::LParen => {
                self.depth += 1;
                if self.depth > 256 {
                    return err("Expression nesting depth limit exceeded");
                }
                let n = self.value_expr(PFlags { partial: true, single: false, ..fl })?;
                self.depth -= 1;
                let t2 = self.next_full(fl)?;
                if t2.0 != Tok::RParen {
                    return Err(self.unexpected(&t2.0, ')'));
                }
                Ok(n)
            }
            _ => {
                self.push(t);
                Ok(None)
            }
        }
    }

    fn unexpected(&self, t: &Tok, wanted: char) -> Error {
        if wanted != '\0' {
            match t {
                Tok::Eof => return mkerr(format!("Missing '{}'", wanted)),
                _ => return mkerr(format!("Invalid char '{}' (wanted '{}')", tok_symbol(t), wanted)),
            }
        }
        match t {
            Tok::Eof => mkerr("Unexpected end of expression"),
            Tok::Ident(s) => mkerr(format!("Unexpected symbol '{}'", s)),
            Tok::Value(v) => mkerr(format!("Unexpected value '{}'", v.print_plain())),
            _ => mkerr(format!("Unexpected expression token '{}'", tok_symbol(t))),
        }
    }

    fn call_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.value_term(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                if t.0 == Tok::LParen {
                    let prev = node.take().unwrap();
                    self.push(t);
                    let arg = self.value_expr(PFlags { single: true, ..fl })?;
                    node = Some(Node::bin(Kind::Call, prev, arg));
                } else {
                    self.push(t);
                    break;
                }
            }
        }
        Ok(node)
    }

    fn dot_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.call_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                if t.0 == Tok::Dot {
                    let prev = node.take().unwrap();
                    let r = self.call_expr(fl)?;
                    if r.is_none() {
                        return err(". operator not followed by argument");
                    }
                    node = Some(Node::bin(Kind::Lookup, prev, r));
                } else {
                    self.push(t);
                    break;
                }
            }
        }
        Ok(node)
    }

    fn unary_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let t = self.next_full(fl)?;
        match t.0 {
            Tok::Not => {
                let term = self.dot_expr(fl)?;
                let term = term.ok_or_else(|| mkerr("! operator not followed by argument"))?;
                if term.kind == Kind::Value {
                    let v = term.value.not()?;
                    Ok(Some(Node::val(v)))
                } else {
                    Ok(Some(Node::bin(Kind::Not, term, None)))
                }
            }
            Tok::Minus => {
                let term = self.dot_expr(fl)?;
                let term = term.ok_or_else(|| mkerr("- operator not followed by argument"))?;
                if term.kind == Kind::Value {
                    let v = term.value.negated()?;
                    Ok(Some(Node::val(v)))
                } else {
                    Ok(Some(Node::bin(Kind::Neg, term, None)))
                }
            }
            _ => {
                self.push(t);
                self.dot_expr(fl)
            }
        }
    }

    fn mul_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.unary_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                match t.0 {
                    Tok::Star | Tok::Slash | Tok::KwDiv => {
                        let prev = node.take().unwrap();
                        let r = self.unary_expr(fl)?;
                        let sym = tok_symbol(&t.0);
                        if r.is_none() {
                            return err(format!("{} operator not followed by argument", sym));
                        }
                        node = Some(Node::bin(if t.0 == Tok::Star { Kind::Mul } else { Kind::Div }, prev, r));
                    }
                    _ => {
                        self.push(t);
                        break;
                    }
                }
            }
        }
        Ok(node)
    }

    fn add_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.mul_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                match t.0 {
                    Tok::Plus | Tok::Minus => {
                        let prev = node.take().unwrap();
                        let r = self.mul_expr(fl)?;
                        let sym = tok_symbol(&t.0);
                        if r.is_none() {
                            return err(format!("{} operator not followed by argument", sym));
                        }
                        node = Some(Node::bin(if t.0 == Tok::Plus { Kind::Add } else { Kind::Sub }, prev, r));
                    }
                    _ => {
                        self.push(t);
                        break;
                    }
                }
            }
        }
        Ok(node)
    }

    fn logic_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.add_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                let mut negate = false;
                let kind = match t.0 {
                    Tok::Eq => {
                        if fl.no_assign {
                            self.push(t);
                            break;
                        }
                        Kind::Eq
                    }
                    Tok::NEq => {
                        negate = true;
                        Kind::Eq
                    }
                    Tok::Match => Kind::Match,
                    Tok::NMatch => {
                        negate = true;
                        Kind::Match
                    }
                    Tok::EMatch => Kind::EMatch,
                    Tok::Lt => Kind::Lt,
                    Tok::Lte => Kind::Lte,
                    Tok::Gt => Kind::Gt,
                    Tok::Gte => Kind::Gte,
                    _ => {
                        self.push(t);
                        break;
                    }
                };
                let prev = node.take().unwrap();
                let r = self.add_expr(fl)?;
                if r.is_none() {
                    return err(format!("{} operator not followed by argument", tok_symbol(&t.0)));
                }
                let mut n = Node::bin(kind, prev, r);
                if negate {
                    n = Node::bin(Kind::Not, n, None);
                }
                node = Some(n);
            }
        }
        Ok(node)
    }

    fn and_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.logic_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                if t.0 == Tok::And {
                    let prev = node.take().unwrap();
                    let r = self.logic_expr(fl)?;
                    if r.is_none() {
                        return err("& operator not followed by argument");
                    }
                    node = Some(Node::bin(Kind::And, prev, r));
                } else {
                    self.push(t);
                    break;
                }
            }
        }
        Ok(node)
    }

    fn or_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.and_expr(fl)?;
        if node.is_some() && !fl.single {
            loop {
                let t = self.next_full(Self::opf(fl))?;
                if t.0 == Tok::Or {
                    let prev = node.take().unwrap();
                    let r = self.and_expr(fl)?;
                    if r.is_none() {
                        return err("| operator not followed by argument");
                    }
                    node = Some(Node::bin(Kind::Or, prev, r));
                } else {
                    self.push(t);
                    break;
                }
            }
        }
        Ok(node)
    }

    fn querycolon_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.or_expr(fl)?;
        if node.is_some() && !fl.single {
            let t = self.next_full(Self::opf(fl))?;
            match t.0 {
                Tok::Query => {
                    let prev = node.take().unwrap();
                    let r = self.or_expr(fl)?;
                    let r = r.ok_or_else(|| mkerr("? operator not followed by argument"))?;
                    let t2 = self.next_full(Self::opf(fl))?;
                    if t2.0 != Tok::Colon {
                        return Err(self.unexpected(&t2.0, ':'));
                    }
                    let r2 = self.or_expr(fl)?.ok_or_else(|| mkerr("? operator not followed by argument"))?;
                    let sub = Node::bin(Kind::Colon, r, Some(r2));
                    node = Some(Node::bin(Kind::Query, prev, Some(sub)));
                }
                Tok::KwIf => {
                    let prev = node.take().unwrap();
                    let if_op = self.or_expr(fl)?.ok_or_else(|| mkerr("'if' keyword not followed by argument"))?;
                    let t2 = self.next_full(Self::opf(fl))?;
                    if t2.0 == Tok::KwElse {
                        let else_op = self.or_expr(fl)?.ok_or_else(|| mkerr("'else' keyword not followed by argument"))?;
                        let sub = Node::bin(Kind::Colon, prev, Some(else_op));
                        node = Some(Node::bin(Kind::Query, if_op, Some(sub)));
                    } else {
                        let sub = Node::bin(Kind::Colon, prev, Some(Node::val(Value::Void)));
                        node = Some(Node::bin(Kind::Query, if_op, Some(sub)));
                        self.push(t2);
                    }
                }
                _ => self.push(t),
            }
        }
        Ok(node)
    }

    fn comma_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let first = self.querycolon_expr(fl)?;
        if first.is_none() || fl.single {
            return Ok(first);
        }
        let mut items: Vec<NodeP> = vec![first.clone().unwrap()];
        let mut is_cons = false;
        loop {
            let t = self.next_full(Self::opf(fl))?;
            if t.0 == Tok::Comma {
                is_cons = true;
                let nt = self.next_full(fl)?;
                let is_rparen = nt.0 == Tok::RParen;
                self.push(nt);
                if is_rparen {
                    break;
                }
                let n = self.querycolon_expr(fl)?;
                match n {
                    Some(n) => items.push(n),
                    None => break,
                }
            } else {
                self.push(t);
                break;
            }
        }
        if !is_cons {
            return Ok(first);
        }
        let mut node: Option<NodeP> = None;
        for it in items.into_iter().rev() {
            node = Some(match node {
                None => Node::bin(Kind::Cons, it, None),
                Some(rest) => Node::bin(Kind::Cons, it, Some(rest)),
            });
        }
        Ok(node)
    }

    fn lambda_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.comma_expr(fl)?;
        if node.is_some() && !fl.single {
            let t = self.next_full(Self::opf(fl))?;
            if t.0 == Tok::Arrow {
                let prev = node.take().unwrap();
                let r = self.querycolon_expr(fl)?;
                node = Some(Node::bin(Kind::Lambda, prev, r));
            } else {
                self.push(t);
            }
        }
        Ok(node)
    }

    fn assign_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let mut node = self.lambda_expr(fl)?;
        if node.is_some() && !fl.single {
            let t = self.next_full(Self::opf(fl))?;
            if t.0 == Tok::Assign {
                let prev = node.take().unwrap();
                let r = self.lambda_expr(fl)?;
                node = Some(Node::bin(Kind::Define, prev, r));
            } else {
                self.push(t);
            }
        }
        Ok(node)
    }

    fn value_expr(&mut self, fl: PFlags) -> R<Option<NodeP>> {
        let node = self.assign_expr(fl)?;
        if node.is_some() && !fl.single {
            let mut items: Vec<NodeP> = vec![node.clone().unwrap()];
            let mut seq = false;
            loop {
                let t = self.next_full(Self::opf(fl))?;
                if t.0 == Tok::Semi {
                    seq = true;
                    match self.assign_expr(fl)? {
                        Some(n) => items.push(n),
                        None => break,
                    }
                } else {
                    self.push(t);
                    break;
                }
            }
            if seq {
                let mut n: Option<NodeP> = None;
                for it in items.into_iter().rev() {
                    n = Some(match n {
                        None => it,
                        Some(rest) => Node::bin(Kind::Seq, it, Some(rest)),
                    });
                }
                return Ok(n);
            }
        }
        Ok(node)
    }
}

fn tok_symbol(t: &Tok) -> String {
    match t {
        Tok::Eof => "<EOF>".into(),
        Tok::LParen => "(".into(),
        Tok::RParen => ")".into(),
        Tok::And => "&".into(),
        Tok::Or => "|".into(),
        Tok::KwIf => "if".into(),
        Tok::KwElse => "else".into(),
        Tok::KwDiv => "/".into(),
        Tok::Not => "!".into(),
        Tok::NEq => "!=".into(),
        Tok::NMatch => "!~".into(),
        Tok::Minus => "-".into(),
        Tok::Arrow => "->".into(),
        Tok::Plus => "+".into(),
        Tok::Star => "*".into(),
        Tok::Query => "?".into(),
        Tok::Colon => ":".into(),
        Tok::Slash => "/".into(),
        Tok::Eq => "==".into(),
        Tok::Match => "=~".into(),
        Tok::EMatch => "==~".into(),
        Tok::Assign => "=".into(),
        Tok::Lt => "<".into(),
        Tok::Lte => "<=".into(),
        Tok::Gt => ">".into(),
        Tok::Gte => ">=".into(),
        Tok::Dot => ".".into(),
        Tok::Comma => ",".into(),
        Tok::Semi => ";".into(),
        Tok::Ident(s) => s.clone(),
        Tok::Value(v) => v.print_plain(),
    }
}

#[derive(Clone)]
pub struct Expr {
    pub root: Option<NodeP>,
    pub text: String,
}

impl Expr {
    pub fn empty() -> Expr {
        Expr { root: None, text: String::new() }
    }
    pub fn from_node(n: NodeP) -> Expr {
        let text = n.to_text();
        Expr { root: Some(n), text }
    }
    pub fn parse(s: &str) -> R<Expr> {
        Expr::parse_flags(s, PFlags { op_context: false, single: false, partial: false, no_assign: false, no_migrate: false, no_reduce: false })
    }
    pub fn parse_flags(s: &str, fl: PFlags) -> R<Expr> {
        let mut p = Parser { lx: Lexer { s, pos: 0, look: None }, depth: 0 };
        let res = p.value_expr(fl);
        match res {
            Ok(root) => {
                if !fl.partial {
                    let t = p.next_full(fl);
                    match t {
                        Ok((Tok::Eof, _, _)) => {}
                        Ok((t, _, _)) => {
                            add_error_context("While parsing value expression:");
                            add_error_context(&line_context(s, p.lx.pos, p.lx.pos));
                            return Err(p.unexpected(&t, '\0'));
                        }
                        Err(e) => {
                            add_error_context("While parsing value expression:");
                            add_error_context(&line_context(s, p.lx.pos, p.lx.pos));
                            return Err(e);
                        }
                    }
                }
                Ok(Expr { text: s.to_string(), root })
            }
            Err(e) => {
                add_error_context("While parsing value expression:");
                let end = p.lx.pos;
                if end >= s.len() {
                    add_error_context(&line_context(s, 0, 0));
                } else {
                    let pos = p.lx.look.as_ref().map(|l| l.1).unwrap_or(end);
                    add_error_context(&line_context(s, pos, end));
                }
                Err(e)
            }
        }
    }
    /// Parse a leading expression; returns the expression and the byte offset after it.
    pub fn parse_prefix(s: &str, fl: PFlags) -> R<(Expr, usize)> {
        let mut p = Parser { lx: Lexer { s, pos: 0, look: None }, depth: 0 };
        let res = p.value_expr(fl);
        match res {
            Ok(root) => {
                let used = p.lx.look.as_ref().map(|l| l.1).unwrap_or(p.lx.pos);
                Ok((Expr { text: s[..used].to_string(), root }, used))
            }
            Err(e) => {
                add_error_context("While parsing value expression:");
                add_error_context(&line_context(s, p.lx.pos, p.lx.pos));
                Err(e)
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }
}

pub fn line_context(line: &str, pos: usize, end_pos: usize) -> String {
    let mut buf = format!("  {}\n", line);
    if pos != 0 {
        buf.push_str("  ");
        if end_pos == 0 {
            for _ in 0..pos {
                buf.push(' ');
            }
            buf.push('^');
        } else {
            for i in 0..end_pos {
                buf.push(if i >= pos { '^' } else { ' ' });
            }
        }
    }
    buf
}

// ---------------- evaluation ----------------

pub trait Env {
    /// Evaluate identifier `name`; `args` are call arguments (empty if not called).
    /// Ok(None) means the identifier is unknown.
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>>;
    fn set_var(&self, _name: &str, _v: Value) {}
}

pub struct EvalState {
    pub locus: Option<*const Node>,
}

pub fn eval(node: &NodeP, env: &dyn Env) -> R<Value> {
    let mut st = EvalState { locus: None };
    match calc(node, env, &mut st, 0) {
        Ok(v) => Ok(v),
        Err(e) => {
            let cur = error_context();
            add_error_context("While evaluating value expression:");
            add_error_context(&op_context(node, st.locus));
            if !cur.is_empty() {
                add_error_context(&cur);
            }
            Err(e)
        }
    }
}

pub fn eval_expr(e: &Expr, env: &dyn Env) -> R<Value> {
    match &e.root {
        Some(n) => eval(n, env),
        None => Ok(Value::Void),
    }
}

fn mark(st: &mut EvalState, n: &Node) {
    if st.locus.is_none() {
        st.locus = Some(n as *const Node);
    }
}

fn collect_args(n: &Option<NodeP>, env: &dyn Env, st: &mut EvalState, depth: usize) -> R<Vec<Value>> {
    let mut out = vec![];
    if let Some(a) = n {
        let mut cur: NodeP = a.clone();
        loop {
            if cur.kind == Kind::Cons {
                out.push(calc(cur.left.as_ref().unwrap(), env, st, depth + 1)?);
                match &cur.right {
                    Some(r) => {
                        let r = r.clone();
                        cur = r;
                    }
                    None => break,
                }
            } else {
                out.push(calc(&cur, env, st, depth + 1)?);
                break;
            }
        }
    }
    Ok(out)
}

pub fn calc(node: &NodeP, env: &dyn Env, st: &mut EvalState, depth: usize) -> R<Value> {
    if depth > 1024 {
        return err("Expression evaluation depth limit exceeded");
    }
    let r = calc_inner(node, env, st, depth);
    if r.is_err() {
        mark(st, node);
    }
    r
}

fn calc_inner(node: &NodeP, env: &dyn Env, st: &mut EvalState, depth: usize) -> R<Value> {
    let l = |st: &mut EvalState| calc(node.left.as_ref().unwrap(), env, st, depth + 1);
    let rr = |st: &mut EvalState| calc(node.right.as_ref().unwrap(), env, st, depth + 1);
    match node.kind {
        Kind::Value => Ok(node.value.clone()),
        Kind::Ident => match env.call(&node.ident, &[])? {
            None => err(format!("Unknown identifier '{}'", node.ident)),
            Some(v) => Ok(v),
        },
        Kind::Call => {
            let callee = node.left.as_ref().unwrap();
            let args = collect_args(&node.right, env, st, depth)?;
            if callee.kind == Kind::Ident {
                match env.call(&callee.ident, &args)? {
                    None => {
                        mark(st, callee);
                        err(format!("Unknown identifier '{}'", callee.ident))
                    }
                    Some(v) => Ok(v),
                }
            } else {
                let v = calc(callee, env, st, depth + 1)?;
                match v {
                    Value::Expr(n) => calc(&n, env, st, depth + 1),
                    _ => err("Cannot call a non-function"),
                }
            }
        }
        Kind::Lookup => {
            let (a, b) = (node.left.as_ref().unwrap(), node.right.as_ref().unwrap());
            if a.kind == Kind::Ident && b.kind == Kind::Ident {
                let name = format!("{}.{}", a.ident, b.ident);
                return match env.call(&name, &[])? {
                    Some(v) => Ok(v),
                    None => {
                        mark(st, b);
                        err(format!("Unknown identifier '{}'", b.ident))
                    }
                };
            }
            err("Unsupported lookup")
        }
        Kind::Not => {
            let v = l(st)?;
            Ok(Value::Bool(!v.to_boolean()?))
        }
        Kind::Neg => {
            let v = l(st)?;
            v.negated()
        }
        Kind::Add => {
            let mut a = l(st)?;
            let b = rr(st)?;
            a.add(&b)?;
            Ok(a)
        }
        Kind::Sub => {
            let mut a = l(st)?;
            let b = rr(st)?;
            a.sub(&b)?;
            Ok(a)
        }
        Kind::Mul => {
            let mut a = l(st)?;
            let b = rr(st)?;
            a.mul(&b)?;
            Ok(a)
        }
        Kind::Div => {
            let mut a = l(st)?;
            let b = rr(st)?;
            a.div(&b)?;
            Ok(a)
        }
        Kind::Eq => {
            let a = l(st)?;
            let b = rr(st)?;
            Ok(Value::Bool(a.is_equal_to(&b)?))
        }
        Kind::Lt | Kind::Lte | Kind::Gt | Kind::Gte => {
            let a = l(st)?;
            let b = rr(st)?;
            use std::cmp::Ordering::*;
            let o = a.compare(&b)?;
            // Equality with void handled by compare
            Ok(Value::Bool(match node.kind {
                Kind::Lt => o == Less,
                Kind::Lte => o != Greater,
                Kind::Gt => o == Greater,
                _ => o != Less,
            }))
        }
        Kind::And => {
            let a = l(st)?;
            if !a.to_boolean()? {
                return Ok(a);
            }
            rr(st)
        }
        Kind::Or => {
            let a = l(st)?;
            if a.to_boolean()? {
                return Ok(a);
            }
            rr(st)
        }
        Kind::Query => {
            let c = l(st)?;
            let sub = node.right.as_ref().unwrap();
            if c.to_boolean()? {
                calc(sub.left.as_ref().unwrap(), env, st, depth + 1)
            } else {
                calc(sub.right.as_ref().unwrap(), env, st, depth + 1)
            }
        }
        Kind::Colon => err("Unexpected ':'"),
        Kind::Cons => {
            let mut items = vec![];
            let mut cur = node.clone();
            loop {
                items.push(calc(cur.left.as_ref().unwrap(), env, st, depth + 1)?);
                match &cur.right {
                    Some(r) => {
                        if r.kind == Kind::Cons {
                            let r = r.clone();
                            cur = r;
                        } else {
                            items.push(calc(r, env, st, depth + 1)?);
                            break;
                        }
                    }
                    None => break,
                }
            }
            Ok(Value::Seq(items))
        }
        Kind::Seq => {
            let mut cur = node.clone();
            loop {
                let v = calc(cur.left.as_ref().unwrap(), env, st, depth + 1)?;
                match &cur.right {
                    Some(r) => {
                        if r.kind == Kind::Seq {
                            let r = r.clone();
                            cur = r;
                        } else {
                            return calc(r, env, st, depth + 1);
                        }
                    }
                    None => return Ok(v),
                }
            }
        }
        Kind::Define => {
            let a = node.left.as_ref().unwrap();
            let v = rr(st)?;
            if a.kind == Kind::Ident {
                env.set_var(&a.ident, v.clone());
                Ok(v)
            } else {
                err("Cannot define a non-identifier")
            }
        }
        Kind::Lambda => Ok(Value::Expr(node.right.clone().unwrap())),
        Kind::Match | Kind::EMatch => {
            let a = l(st)?;
            let b = rr(st)?;
            let mask = match &b {
                Value::Mask(m) => m.clone(),
                Value::Str(s) => Mask::new(s)?,
                _ => return err("Right-hand argument to match operator must be a regex"),
            };
            let s = match &a {
                Value::Str(s) => s.clone(),
                Value::Seq(v) => {
                    // any element matches
                    for x in v {
                        if mask.matches(&x.to_string_val()) {
                            return Ok(Value::Bool(true));
                        }
                    }
                    return Ok(Value::Bool(false));
                }
                other => other.to_string_val(),
            };
            Ok(Value::Bool(mask.matches(&s)))
        }
    }
}
