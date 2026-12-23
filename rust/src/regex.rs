// A small backtracking regex engine (Perl-like syntax), case-insensitive option.
#[derive(Debug, Clone)]
enum Node {
    Char(char),
    Any,
    Class(Vec<(char, char)>, bool),
    Start,
    End,
    WordB,
    NotWordB,
    Group(Box<Node>, Option<usize>),
    Alt(Vec<Node>),
    Cat(Vec<Node>),
    Repeat(Box<Node>, usize, usize, bool),
    BackRef(usize),
}

#[derive(Debug, Clone)]
pub struct Regex {
    node: Node,
    pub icase: bool,
    ngroups: usize,
    pub src: String,
}

struct Parser<'a> {
    c: &'a [char],
    i: usize,
    ng: usize,
}

type PR<T> = Result<T, String>;

impl<'a> Parser<'a> {
    fn alt(&mut self) -> PR<Node> {
        let mut alts = vec![self.cat()?];
        while self.i < self.c.len() && self.c[self.i] == '|' {
            self.i += 1;
            alts.push(self.cat()?);
        }
        Ok(if alts.len() == 1 { alts.pop().unwrap() } else { Node::Alt(alts) })
    }
    fn cat(&mut self) -> PR<Node> {
        let mut items = vec![];
        while self.i < self.c.len() && self.c[self.i] != '|' && self.c[self.i] != ')' {
            let a = self.atom()?;
            let a = self.quant(a)?;
            items.push(a);
        }
        Ok(Node::Cat(items))
    }
    fn quant(&mut self, mut a: Node) -> PR<Node> {
        loop {
            if self.i >= self.c.len() {
                break;
            }
            let (min, max) = match self.c[self.i] {
                '*' => (0, usize::MAX),
                '+' => (1, usize::MAX),
                '?' => (0, 1),
                '{' => {
                    // {m}, {m,}, {m,n}
                    let mut j = self.i + 1;
                    let mut m = String::new();
                    while j < self.c.len() && self.c[j].is_ascii_digit() {
                        m.push(self.c[j]);
                        j += 1;
                    }
                    if m.is_empty() {
                        break;
                    }
                    let mn: usize = m.parse().unwrap();
                    let mx;
                    if j < self.c.len() && self.c[j] == ',' {
                        j += 1;
                        let mut n = String::new();
                        while j < self.c.len() && self.c[j].is_ascii_digit() {
                            n.push(self.c[j]);
                            j += 1;
                        }
                        mx = if n.is_empty() { usize::MAX } else { n.parse().unwrap() };
                    } else {
                        mx = mn;
                    }
                    if j >= self.c.len() || self.c[j] != '}' {
                        break;
                    }
                    self.i = j;
                    (mn, mx)
                }
                _ => break,
            };
            self.i += 1;
            let mut greedy = true;
            if self.i < self.c.len() && self.c[self.i] == '?' {
                greedy = false;
                self.i += 1;
            }
            if matches!(a, Node::Start | Node::End) {
                // boost: repeat of anchor is allowed; ignore
            }
            a = Node::Repeat(Box::new(a), min, max, greedy);
        }
        Ok(a)
    }
    fn atom(&mut self) -> PR<Node> {
        let c = self.c[self.i];
        self.i += 1;
        match c {
            '.' => Ok(Node::Any),
            '^' => Ok(Node::Start),
            '$' => Ok(Node::End),
            '(' => {
                let mut cap = true;
                if self.i + 1 < self.c.len() && self.c[self.i] == '?' && self.c[self.i + 1] == ':' {
                    cap = false;
                    self.i += 2;
                }
                let idx = if cap {
                    self.ng += 1;
                    Some(self.ng)
                } else {
                    None
                };
                let inner = self.alt()?;
                if self.i >= self.c.len() || self.c[self.i] != ')' {
                    return Err("Unmatched ( or \\(".into());
                }
                self.i += 1;
                Ok(Node::Group(Box::new(inner), idx))
            }
            ')' => Err("Unmatched ) or \\)".into()),
            '[' => self.class(),
            '*' | '+' | '?' => Err("The repetition operator \"*\" cannot start a regular expression.".into()),
            '\\' => {
                if self.i >= self.c.len() {
                    return Err("Invalid escape".into());
                }
                let e = self.c[self.i];
                self.i += 1;
                Ok(match e {
                    'd' => Node::Class(vec![('0', '9')], false),
                    'D' => Node::Class(vec![('0', '9')], true),
                    'w' => Node::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], false),
                    'W' => Node::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], true),
                    's' => Node::Class(vec![(' ', ' '), ('\t', '\r')], false),
                    'S' => Node::Class(vec![(' ', ' '), ('\t', '\r')], true),
                    'b' => Node::WordB,
                    'B' => Node::NotWordB,
                    'n' => Node::Char('\n'),
                    't' => Node::Char('\t'),
                    'r' => Node::Char('\r'),
                    '<' => Node::WordB,
                    '>' => Node::WordB,
                    '1'..='9' => Node::BackRef(e as usize - '0' as usize),
                    other => Node::Char(other),
                })
            }
            other => Ok(Node::Char(other)),
        }
    }
    fn class(&mut self) -> PR<Node> {
        let mut neg = false;
        if self.i < self.c.len() && self.c[self.i] == '^' {
            neg = true;
            self.i += 1;
        }
        let mut ranges = vec![];
        let mut first = true;
        loop {
            if self.i >= self.c.len() {
                return Err("Unmatched [ or [^".into());
            }
            let c = self.c[self.i];
            if c == ']' && !first {
                self.i += 1;
                break;
            }
            first = false;
            if c == '[' && self.i + 1 < self.c.len() && self.c[self.i + 1] == ':' {
                // posix class
                let rest: String = self.c[self.i..].iter().collect();
                if let Some(end) = rest.find(":]") {
                    let name = &rest[2..end];
                    let rs: Vec<(char, char)> = match name {
                        "alpha" => vec![('a', 'z'), ('A', 'Z')],
                        "digit" => vec![('0', '9')],
                        "alnum" => vec![('a', 'z'), ('A', 'Z'), ('0', '9')],
                        "upper" => vec![('A', 'Z')],
                        "lower" => vec![('a', 'z')],
                        "space" => vec![(' ', ' '), ('\t', '\r')],
                        "punct" => vec![('!', '/'), (':', '@'), ('[', '`'), ('{', '~')],
                        _ => return Err("Invalid character class name".into()),
                    };
                    ranges.extend(rs);
                    self.i += rest[..end + 2].chars().count();
                    continue;
                }
            }
            let mut lo = c;
            self.i += 1;
            if c == '\\' && self.i < self.c.len() {
                let e = self.c[self.i];
                self.i += 1;
                match e {
                    'd' => {
                        ranges.push(('0', '9'));
                        continue;
                    }
                    'w' => {
                        ranges.extend([('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')]);
                        continue;
                    }
                    's' => {
                        ranges.extend([(' ', ' '), ('\t', '\r')]);
                        continue;
                    }
                    'n' => lo = '\n',
                    't' => lo = '\t',
                    other => lo = other,
                }
            }
            if self.i + 1 < self.c.len() && self.c[self.i] == '-' && self.c[self.i + 1] != ']' {
                self.i += 1;
                let mut hi = self.c[self.i];
                self.i += 1;
                if hi == '\\' && self.i < self.c.len() {
                    hi = self.c[self.i];
                    self.i += 1;
                }
                if hi < lo {
                    return Err("Invalid range end".into());
                }
                ranges.push((lo, hi));
            } else {
                ranges.push((lo, lo));
            }
        }
        Ok(Node::Class(ranges, neg))
    }
}

impl Regex {
    pub fn new(pat: &str, icase: bool) -> Result<Regex, String> {
        let chars: Vec<char> = pat.chars().collect();
        let mut p = Parser { c: &chars, i: 0, ng: 0 };
        let node = p.alt()?;
        if p.i < chars.len() {
            return Err("Unmatched ) or \\)".into());
        }
        Ok(Regex { node, icase, ngroups: p.ng, src: pat.to_string() })
    }

    pub fn is_match(&self, s: &str) -> bool {
        self.find(s).is_some()
    }

    pub fn find(&self, s: &str) -> Option<(usize, usize)> {
        let chars: Vec<char> = s.chars().collect();
        for start in 0..=chars.len() {
            let mut caps = vec![None; self.ngroups + 1];
            if let Some(end) = self.m(&self.node, &chars, start, &mut caps, &mut |_, e, _| Some(e)) {
                let bs: usize = chars[..start].iter().map(|c| c.len_utf8()).sum();
                let be: usize = chars[..end].iter().map(|c| c.len_utf8()).sum();
                return Some((bs, be));
            }
        }
        None
    }

    fn eqc(&self, a: char, b: char) -> bool {
        if self.icase {
            a.to_lowercase().eq(b.to_lowercase())
        } else {
            a == b
        }
    }

    fn is_word(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }

    #[allow(clippy::type_complexity)]
    fn m(
        &self,
        n: &Node,
        s: &[char],
        i: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(&Regex, usize, &mut Vec<Option<(usize, usize)>>) -> Option<usize>,
    ) -> Option<usize> {
        match n {
            Node::Char(c) => {
                if i < s.len() && self.eqc(s[i], *c) {
                    k(self, i + 1, caps)
                } else {
                    None
                }
            }
            Node::Any => {
                if i < s.len() && s[i] != '\n' {
                    k(self, i + 1, caps)
                } else {
                    None
                }
            }
            Node::Class(rs, neg) => {
                if i >= s.len() {
                    return None;
                }
                let c = s[i];
                let mut hit = rs.iter().any(|(lo, hi)| *lo <= c && c <= *hi);
                if !hit && self.icase {
                    let lc = c.to_lowercase().next().unwrap_or(c);
                    let uc = c.to_uppercase().next().unwrap_or(c);
                    hit = rs.iter().any(|(lo, hi)| (*lo <= lc && lc <= *hi) || (*lo <= uc && uc <= *hi));
                }
                if hit != *neg {
                    k(self, i + 1, caps)
                } else {
                    None
                }
            }
            Node::Start => {
                if i == 0 {
                    k(self, i, caps)
                } else {
                    None
                }
            }
            Node::End => {
                if i == s.len() {
                    k(self, i, caps)
                } else {
                    None
                }
            }
            Node::WordB | Node::NotWordB => {
                let a = i > 0 && Self::is_word(s[i - 1]);
                let b = i < s.len() && Self::is_word(s[i]);
                let at = a != b;
                if at == matches!(n, Node::WordB) {
                    k(self, i, caps)
                } else {
                    None
                }
            }
            Node::BackRef(g) => {
                if let Some(Some((a, b))) = caps.get(*g).cloned() {
                    let len = b - a;
                    if i + len <= s.len() && (0..len).all(|j| self.eqc(s[a + j], s[i + j])) {
                        return k(self, i + len, caps);
                    }
                    None
                } else {
                    None
                }
            }
            Node::Group(inner, idx) => {
                let idx = *idx;
                self.m(inner, s, i, caps, &mut |re, e, caps| {
                    let old = idx.map(|g| caps[g]);
                    if let Some(g) = idx {
                        caps[g] = Some((i, e));
                    }
                    let r = k(re, e, caps);
                    if r.is_none() {
                        if let (Some(g), Some(o)) = (idx, old) {
                            caps[g] = o;
                        }
                    }
                    r
                })
            }
            Node::Alt(alts) => {
                for a in alts {
                    if let Some(r) = self.m(a, s, i, caps, k) {
                        return Some(r);
                    }
                }
                None
            }
            Node::Cat(items) => self.cat(items, s, i, caps, k),
            Node::Repeat(inner, min, max, greedy) => self.rep(inner, *min, *max, *greedy, 0, s, i, caps, k),
        }
    }

    #[allow(clippy::type_complexity)]
    fn cat(
        &self,
        items: &[Node],
        s: &[char],
        i: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(&Regex, usize, &mut Vec<Option<(usize, usize)>>) -> Option<usize>,
    ) -> Option<usize> {
        if items.is_empty() {
            return k(self, i, caps);
        }
        let (first, rest) = items.split_first().unwrap();
        self.m(first, s, i, caps, &mut |re, e, caps| re.cat(rest, s, e, caps, k))
    }

    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn rep(
        &self,
        inner: &Node,
        min: usize,
        max: usize,
        greedy: bool,
        count: usize,
        s: &[char],
        i: usize,
        caps: &mut Vec<Option<(usize, usize)>>,
        k: &mut dyn FnMut(&Regex, usize, &mut Vec<Option<(usize, usize)>>) -> Option<usize>,
    ) -> Option<usize> {
        if count < min {
            return self.m(inner, s, i, caps, &mut |re, e, caps| {
                if e == i && count + 1 >= min {
                    return k(re, e, caps);
                }
                re.rep(inner, min, max, greedy, count + 1, s, e, caps, k)
            });
        }
        if greedy {
            if count < max {
                let r = self.m(inner, s, i, caps, &mut |re, e, caps| {
                    if e == i {
                        return None;
                    }
                    re.rep(inner, min, max, greedy, count + 1, s, e, caps, k)
                });
                if r.is_some() {
                    return r;
                }
            }
            k(self, i, caps)
        } else {
            if let Some(r) = k(self, i, caps) {
                return Some(r);
            }
            if count < max {
                return self.m(inner, s, i, caps, &mut |re, e, caps| {
                    if e == i {
                        return None;
                    }
                    re.rep(inner, min, max, greedy, count + 1, s, e, caps, k)
                });
            }
            None
        }
    }
}
