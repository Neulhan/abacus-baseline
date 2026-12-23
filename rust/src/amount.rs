// Commodities, annotations and amounts.
use crate::rational::*;
use crate::times::*;
use crate::util::*;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

pub const CS_SUFFIXED: u32 = 0x001;
pub const CS_SEPARATED: u32 = 0x002;
pub const CS_DECIMAL_COMMA: u32 = 0x004;
pub const CS_THOUSANDS: u32 = 0x008;
pub const C_NOMARKET: u32 = 0x010;
pub const C_BUILTIN: u32 = 0x020;
pub const C_KNOWN: u32 = 0x080;
pub const C_PRIMARY: u32 = 0x100;
pub const C_SAW_ANNOTATED: u32 = 0x200;
pub const CS_TIME_COLON: u32 = 0x1000;
pub const CS_NO_MIGRATE: u32 = 0x2000;
pub const CS_THOUSANDS_APOS: u32 = 0x4000;
pub const C_PRECISION_FROM_PRICE: u32 = 0x8000;

pub const A_PRICE_CALCULATED: u32 = 0x01;
pub const A_PRICE_FIXATED: u32 = 0x02;
pub const A_PRICE_NOT_PER_UNIT: u32 = 0x04;
pub const A_DATE_CALCULATED: u32 = 0x08;
pub const A_TAG_CALCULATED: u32 = 0x10;
pub const A_VALUE_EXPR_CALCULATED: u32 = 0x20;
pub const A_SEMANTIC: u32 = A_PRICE_FIXATED;

pub const PARSE_NO_MIGRATE: u32 = 1;
pub const PARSE_NO_REDUCE: u32 = 2;
pub const PARSE_NO_ASSIGN: u32 = 4;
pub const PARSE_NO_ANNOT: u32 = 8;
pub const PARSE_SOFT_FAIL: u32 = 16;
pub const PARSE_APPLY_STYLE_TO_BARE: u32 = 32;

pub const PRINT_RIGHT_JUSTIFY: u32 = 0x01;
pub const PRINT_COLORIZE: u32 = 0x02;
pub const PRINT_NO_COMPUTED_ANNOTATIONS: u32 = 0x04;
pub const PRINT_ELIDE_QUOTES: u32 = 0x08;
pub const PRINT_PRESERVE_TOTAL_COST: u32 = 0x10;
pub const PRINT_SHOW_ZEROS: u32 = 0x20;
pub const PRINT_FIT_TO_WIDEST: u32 = 0x40;

pub const EXTEND_BY_DIGITS: u32 = 6;

pub type CommId = usize;

#[derive(Clone, Debug, Default)]
pub struct Annotation {
    pub price: Option<Box<Amount>>,
    pub date: Option<Date>,
    pub tag: Option<String>,
    pub value_expr: Option<String>,
    pub flags: u32,
}

impl Annotation {
    pub fn is_empty(&self) -> bool {
        self.price.is_none() && self.date.is_none() && self.tag.is_none() && self.value_expr.is_none()
    }
    pub fn has(&self, f: u32) -> bool {
        self.flags & f != 0
    }
    fn same(&self, o: &Annotation) -> bool {
        let pe = match (&self.price, &o.price) {
            (None, None) => true,
            (Some(a), Some(b)) => a.comm == b.comm && a.q_eq(b),
            _ => false,
        };
        pe && self.date == o.date
            && self.tag == o.tag
            && self.value_expr == o.value_expr
            && (self.flags & A_SEMANTIC) == (o.flags & A_SEMANTIC)
            && (self.flags & (A_PRICE_CALCULATED | A_DATE_CALCULATED | A_TAG_CALCULATED))
                == (o.flags & (A_PRICE_CALCULATED | A_DATE_CALCULATED | A_TAG_CALCULATED))
    }
}

#[derive(Clone, Debug)]
pub struct BaseComm {
    pub symbol: String,
    pub qualified: Option<String>,
    pub flags: u32,
    pub prec: u32,
    pub smaller: Option<Amount>,
    pub larger: Option<Amount>,
    pub value_expr: Option<String>,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Comm {
    pub base: usize,       // index into bases
    pub referent: CommId,  // un-annotated commodity
    pub ann: Option<Annotation>,
}

pub struct Pool {
    pub bases: Vec<BaseComm>,
    pub comms: Vec<Comm>,
    pub by_symbol: HashMap<String, CommId>,
    pub order: Vec<String>,
    pub default_commodity: Option<CommId>,
    pub history: HashMap<(usize, usize), BTreeMap<i64, Amount>>,
}

thread_local! {
    pub static POOL: RefCell<Pool> = RefCell::new(Pool::new());
}

pub fn with_pool<T>(f: impl FnOnce(&mut Pool) -> T) -> T {
    POOL.with(|p| f(&mut p.borrow_mut()))
}

const INVALID: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        let c = i as u8;
        let bad = matches!(c, 9 | 10 | 13 | 0x20 | 0x21 | 0x26)
            || (c >= 0x28 && c <= 0x40)
            || c == 0x5b
            || c == 0x5d
            || c == 0x5e
            || (c >= 0x7b && c <= 0x7f);
        if bad {
            t[i] = 1;
        }
        i += 1;
    }
    t
};

pub fn symbol_needs_quotes(s: &str) -> bool {
    s.bytes().any(|b| INVALID[b as usize] != 0)
}

impl Pool {
    fn new() -> Pool {
        let mut p = Pool {
            bases: vec![],
            comms: vec![],
            by_symbol: HashMap::new(),
            order: vec![],
            default_commodity: None,
            history: HashMap::new(),
        };
        let null = p.create("");
        p.bases[p.comms[null].base].flags |= C_BUILTIN | C_NOMARKET;
        let s = p.create("s");
        p.bases[p.comms[s].base].flags |= C_BUILTIN | C_NOMARKET;
        let pc = p.create("%");
        p.bases[p.comms[pc].base].flags |= C_BUILTIN | C_NOMARKET;
        p
    }
    pub fn create(&mut self, symbol: &str) -> CommId {
        let qualified = if symbol_needs_quotes(symbol) { Some(format!("\"{}\"", symbol)) } else { None };
        self.bases.push(BaseComm {
            symbol: symbol.to_string(),
            qualified,
            flags: 0,
            prec: 0,
            smaller: None,
            larger: None,
            value_expr: None,
            note: None,
        });
        let id = self.comms.len();
        self.comms.push(Comm { base: self.bases.len() - 1, referent: id, ann: None });
        self.by_symbol.insert(symbol.to_string(), id);
        self.order.push(symbol.to_string());
        id
    }
    pub fn find(&self, symbol: &str) -> Option<CommId> {
        self.by_symbol.get(symbol).copied()
    }
    pub fn find_or_create(&mut self, symbol: &str) -> CommId {
        match self.find(symbol) {
            Some(c) => c,
            None => self.create(symbol),
        }
    }
    pub fn find_or_create_ann(&mut self, comm: CommId, ann: &Annotation) -> CommId {
        if ann.is_empty() {
            return self.comms[comm].referent;
        }
        let r = self.comms[comm].referent;
        for (i, c) in self.comms.iter().enumerate() {
            if c.referent == r && i != r {
                if let Some(a) = &c.ann {
                    if a.same(ann) {
                        return i;
                    }
                }
            }
        }
        let base = self.comms[r].base;
        self.bases[base].flags |= C_SAW_ANNOTATED;
        self.comms.push(Comm { base, referent: r, ann: Some(ann.clone()) });
        self.comms.len() - 1
    }
}

pub fn null_comm() -> CommId {
    0
}
pub fn comm_find_or_create(sym: &str) -> CommId {
    with_pool(|p| p.find_or_create(sym))
}
pub fn comm_symbol(c: CommId) -> String {
    with_pool(|p| p.bases[p.comms[c].base].symbol.clone())
}
pub fn comm_qualified(c: CommId) -> String {
    with_pool(|p| {
        let b = &p.bases[p.comms[c].base];
        b.qualified.clone().unwrap_or_else(|| b.symbol.clone())
    })
}
pub fn comm_flags(c: CommId) -> u32 {
    with_pool(|p| p.bases[p.comms[c].base].flags)
}
pub fn comm_add_flags(c: CommId, f: u32) {
    with_pool(|p| {
        let b = p.comms[c].base;
        p.bases[b].flags |= f
    })
}
pub fn comm_drop_flags(c: CommId, f: u32) {
    with_pool(|p| {
        let b = p.comms[c].base;
        p.bases[b].flags &= !f
    })
}
pub fn comm_has(c: CommId, f: u32) -> bool {
    comm_flags(c) & f != 0
}
pub fn comm_prec(c: CommId) -> u32 {
    with_pool(|p| p.bases[p.comms[c].base].prec)
}
pub fn comm_set_prec(c: CommId, v: u32) {
    with_pool(|p| {
        let b = p.comms[c].base;
        p.bases[b].prec = v
    })
}
pub fn comm_referent(c: CommId) -> CommId {
    with_pool(|p| p.comms[c].referent)
}
pub fn comm_has_ann(c: CommId) -> bool {
    with_pool(|p| p.comms[c].ann.is_some())
}
pub fn comm_ann(c: CommId) -> Option<Annotation> {
    with_pool(|p| p.comms[c].ann.clone())
}
pub fn comm_is_null(c: CommId) -> bool {
    c == 0
}

pub fn commodity_with_ann(c: CommId, ann: &Annotation) -> CommId {
    with_pool(|p| p.find_or_create_ann(c, ann))
}

pub fn compare_by_commodity(a: &Amount, b: &Amount) -> Ordering {
    let (la, lb) = (a.comm, b.comm);
    let sa = comm_symbol(la);
    let sb = comm_symbol(lb);
    let c = sa.cmp(&sb);
    if c != Ordering::Equal {
        return c;
    }
    let aa = comm_ann(la);
    let ab = comm_ann(lb);
    match (&aa, &ab) {
        (None, None) => return Ordering::Equal,
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        _ => {}
    }
    let (aa, ab) = (aa.unwrap(), ab.unwrap());
    match (&aa.price, &ab.price) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(p1), Some(p2)) => {
            if p1.comm != p2.comm {
                let mut n1 = (**p1).clone();
                let mut n2 = (**p2).clone();
                n1.comm = 0;
                n2.comm = 0;
                let c2 = compare_by_commodity(&n1, &n2);
                if c2 != Ordering::Equal {
                    return c2;
                }
                return compare_by_commodity(p1, p2);
            } else {
                match p1.cmp_val(p2) {
                    Ordering::Less => return Ordering::Less,
                    Ordering::Greater => return Ordering::Greater,
                    _ => {}
                }
            }
        }
        _ => {}
    }
    match (&aa.date, &ab.date) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(d1), Some(d2)) => {
            if d1 < d2 {
                return Ordering::Less;
            }
            if d1 > d2 {
                return Ordering::Greater;
            }
        }
        _ => {}
    }
    match (&aa.tag, &ab.tag) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(t1), Some(t2)) => {
            if t1 < t2 {
                return Ordering::Less;
            }
            if t1 > t2 {
                return Ordering::Greater;
            }
        }
        _ => {}
    }
    match (&aa.value_expr, &ab.value_expr) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(t1), Some(t2)) => {
            return if t1 < t2 { Ordering::Less } else { Ordering::Equal };
        }
        _ => {}
    }
    let f1 = aa.flags & A_SEMANTIC;
    let f2 = ab.flags & A_SEMANTIC;
    f1.cmp(&f2)
}

// ---------------- Amount ----------------

#[derive(Clone, Debug)]
pub struct Amount {
    pub q: Option<Q>,
    pub prec: u32,
    pub keep: bool,
    pub cost_prec: bool,
    pub comm: CommId,
}

#[derive(Clone, Default)]
pub struct KeepDetails {
    pub keep_price: bool,
    pub keep_date: bool,
    pub keep_tag: bool,
    pub only_actuals: bool,
}
impl KeepDetails {
    pub fn all() -> KeepDetails {
        KeepDetails { keep_price: true, keep_date: true, keep_tag: true, only_actuals: false }
    }
    pub fn keep_all(&self, c: CommId) -> bool {
        !comm_has_ann(c) || (self.keep_price && self.keep_date && self.keep_tag && !self.only_actuals)
    }
}

impl Amount {
    pub fn null() -> Amount {
        Amount { q: None, prec: 0, keep: false, cost_prec: false, comm: 0 }
    }
    pub fn from_i(n: i64) -> Amount {
        Amount { q: Some(Q::int(n as I)), prec: 0, keep: false, cost_prec: false, comm: 0 }
    }
    pub fn from_q(q: Q, prec: u32, comm: CommId) -> Amount {
        Amount { q: Some(q), prec, keep: false, cost_prec: false, comm }
    }
    pub fn is_null(&self) -> bool {
        self.q.is_none()
    }
    pub fn q(&self) -> Q {
        self.q.unwrap_or(Q::zero())
    }
    pub fn q_eq(&self, o: &Amount) -> bool {
        self.q().eq(&o.q())
    }
    pub fn has_commodity(&self) -> bool {
        self.comm != 0
    }
    pub fn has_annotation(&self) -> bool {
        comm_has_ann(self.comm)
    }
    pub fn annotation(&self) -> Option<Annotation> {
        comm_ann(self.comm)
    }
    pub fn sign(&self) -> i32 {
        self.q().sign()
    }
    pub fn is_realzero(&self) -> bool {
        self.q().is_zero()
    }
    pub fn commodity_prec(&self) -> u32 {
        comm_prec(self.comm)
    }
    pub fn precision(&self) -> u32 {
        self.prec
    }
    pub fn keep_precision(&self) -> bool {
        self.keep
    }
    pub fn display_precision(&self) -> u32 {
        if self.has_commodity() {
            if !self.keep {
                comm_prec(self.comm)
            } else {
                self.prec.max(comm_prec(self.comm))
            }
        } else {
            self.prec
        }
    }
    pub fn is_zero(&self) -> bool {
        if self.q.is_none() {
            return false;
        }
        if self.has_commodity() {
            let mut check_prec = comm_prec(self.comm);
            if self.cost_prec && self.prec > check_prec {
                if check_prec == 0 {
                    check_prec = self.prec;
                } else {
                    let mut t = self.clone();
                    t.in_place_roundto(check_prec as i32);
                    if t.is_realzero() {
                        check_prec = self.prec;
                    }
                }
            }
            if self.keep || self.prec <= check_prec {
                return self.is_realzero();
            } else if self.is_realzero() {
                return true;
            } else {
                let q = self.q();
                if q.n.abs() > q.d {
                    return false;
                }
                let s = q.to_fixed(check_prec);
                return s.chars().all(|c| c == '0' || c == '.' || c == '-');
            }
        }
        self.is_realzero()
    }
    pub fn cmp_val(&self, o: &Amount) -> Ordering {
        self.q().cmp(&o.q())
    }
    pub fn compare(&self, o: &Amount) -> R<Ordering> {
        if self.q.is_none() || o.q.is_none() {
            return err("Cannot compare an uninitialized amount");
        }
        if self.has_commodity() && o.has_commodity() && self.comm != o.comm {
            return err(format!(
                "Cannot compare amounts with different commodities: '{}' and '{}'",
                comm_qualified_full(self.comm),
                comm_qualified_full(o.comm)
            ));
        }
        Ok(self.cmp_val(o))
    }
    pub fn equals(&self, o: &Amount) -> bool {
        match (self.q, o.q) {
            (None, None) => true,
            (Some(a), Some(b)) => self.comm == o.comm && a.eq(&b),
            _ => false,
        }
    }
    pub fn add(&mut self, o: &Amount) -> R<()> {
        if self.q.is_none() || o.q.is_none() {
            return err("Cannot add an uninitialized amount to an amount");
        }
        if self.has_commodity() && o.has_commodity() && self.comm != o.comm {
            return err(format!(
                "Adding amounts with different commodities: '{}' != '{}'",
                comm_qualified_full(self.comm),
                comm_qualified_full(o.comm)
            ));
        }
        self.q = Some(self.q().add(&o.q()));
        if self.has_commodity() == o.has_commodity() && self.prec < o.prec {
            self.prec = o.prec;
        }
        self.cost_prec = false;
        Ok(())
    }
    pub fn sub(&mut self, o: &Amount) -> R<()> {
        if self.q.is_none() || o.q.is_none() {
            return err("Cannot subtract an uninitialized amount from an amount");
        }
        if self.has_commodity() && o.has_commodity() && self.comm != o.comm {
            return err(format!(
                "Subtracting amounts with different commodities: '{}' != '{}'",
                comm_qualified_full(self.comm),
                comm_qualified_full(o.comm)
            ));
        }
        self.q = Some(self.q().sub(&o.q()));
        if self.has_commodity() == o.has_commodity() && self.prec < o.prec {
            self.prec = o.prec;
        }
        self.cost_prec = false;
        Ok(())
    }
    pub fn multiply(&mut self, o: &Amount, ignore_commodity: bool) -> R<()> {
        if self.q.is_none() || o.q.is_none() {
            return err("Cannot multiply an uninitialized amount");
        }
        let mut q = self.q().mul(&o.q());
        self.prec += o.prec;
        if o.has_commodity() && comm_symbol(o.comm) == "%" {
            q = q.div(&Q::int(100));
            self.prec += 2;
            if !self.has_commodity() && !ignore_commodity {
                self.comm = o.comm;
            }
        } else if !self.has_commodity() && !ignore_commodity {
            self.comm = o.comm;
        }
        self.q = Some(q);
        if self.has_commodity() && !self.keep {
            let cp = comm_prec(self.comm);
            if self.prec > cp + EXTEND_BY_DIGITS {
                self.prec = cp + EXTEND_BY_DIGITS;
            }
        }
        Ok(())
    }
    pub fn mul(&mut self, o: &Amount) -> R<()> {
        self.multiply(o, false)
    }
    pub fn div(&mut self, o: &Amount) -> R<()> {
        if self.q.is_none() || o.q.is_none() {
            return err("Cannot divide an uninitialized amount");
        }
        if o.is_realzero() {
            return err("Divide by zero");
        }
        if o.has_commodity() && comm_symbol(o.comm) == "%" {
            self.q = Some(self.q().div(&o.q()).mul(&Q::int(100)));
            self.prec = self.prec + o.prec + EXTEND_BY_DIGITS;
        } else {
            self.q = Some(self.q().div(&o.q()));
            self.prec = self.prec + o.prec + EXTEND_BY_DIGITS;
            if !self.has_commodity() {
                self.comm = o.comm;
            }
        }
        if self.has_commodity() && !self.keep {
            let cp = comm_prec(self.comm);
            if self.prec > cp + EXTEND_BY_DIGITS {
                self.prec = cp + EXTEND_BY_DIGITS;
            }
        }
        Ok(())
    }
    pub fn in_place_negate(&mut self) {
        if let Some(q) = self.q {
            self.q = Some(q.neg());
        }
    }
    pub fn negated(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_negate();
        t
    }
    pub fn abs(&self) -> Amount {
        if self.sign() < 0 {
            self.negated()
        } else {
            self.clone()
        }
    }
    pub fn in_place_invert(&mut self) {
        if self.sign() != 0 {
            self.q = Some(self.q().inv());
        }
    }
    pub fn inverted(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_invert();
        t
    }
    pub fn in_place_roundto(&mut self, places: i32) {
        if let Some(q) = self.q {
            self.q = Some(q.roundto(places));
        }
    }
    pub fn roundto(&self, places: i32) -> Amount {
        let mut t = self.clone();
        t.in_place_roundto(places);
        t
    }
    pub fn in_place_round(&mut self) {
        self.keep = false;
    }
    pub fn rounded(&self) -> Amount {
        let mut t = self.clone();
        t.keep = false;
        t
    }
    pub fn in_place_unround(&mut self) {
        self.keep = true;
    }
    pub fn unrounded(&self) -> Amount {
        let mut t = self.clone();
        t.keep = true;
        t
    }
    pub fn in_place_round_to_commodity_precision(&mut self) {
        if self.has_commodity() {
            let cp = comm_prec(self.comm);
            if cp > 0 && self.prec > cp {
                self.in_place_roundto(cp as i32);
                self.keep = false;
                return;
            }
            if cp == 0 && self.keep && self.prec > 0 {
                return;
            }
        }
        self.keep = false;
    }
    pub fn in_place_truncate(&mut self) {
        let places = self.display_precision() as i32;
        if let Some(q) = self.q {
            self.q = Some(q.truncate_to(places));
        }
    }
    pub fn in_place_floor(&mut self) {
        if let Some(q) = self.q {
            self.q = Some(Q::int(q.floor()));
        }
    }
    pub fn in_place_ceiling(&mut self) {
        if let Some(q) = self.q {
            self.q = Some(Q::int(q.ceil()));
        }
    }
    pub fn set_cost_precision(&mut self, prec: u32) {
        self.in_place_roundto(prec as i32);
        self.prec = prec;
        self.cost_prec = true;
    }
    pub fn clear_commodity(&mut self) {
        self.comm = 0;
    }
    pub fn number(&self) -> Amount {
        let mut t = self.clone();
        t.comm = 0;
        t
    }
    pub fn with_commodity(&self, c: CommId) -> Amount {
        let mut t = self.clone();
        t.comm = c;
        t
    }
    pub fn in_place_reduce(&mut self) {
        if self.q.is_none() {
            return;
        }
        let original = self.comm;
        let mut scale = Amount::from_i(1);
        let mut scaled = false;
        let mut depth = 0;
        loop {
            let sm = with_pool(|p| p.bases[p.comms[self.comm].base].smaller.clone());
            match sm {
                Some(step) if self.comm != 0 => {
                    depth += 1;
                    if depth > 100 {
                        break;
                    }
                    let st = step.number();
                    let _ = self.mul(&st);
                    let _ = scale.mul(&st);
                    scaled = true;
                    self.comm = step.comm;
                }
                _ => break,
            }
        }
        if original != 0 && original != self.comm && self.comm != 0 && comm_has_ann(original) {
            let mut details = comm_ann(original).unwrap();
            if scaled {
                if let Some(p) = &mut details.price {
                    let _ = p.div(&scale);
                }
            }
            self.comm = commodity_with_ann(self.comm, &details);
        }
    }
    pub fn reduced(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_reduce();
        t
    }
    pub fn in_place_unreduce(&mut self) {
        if self.q.is_none() {
            return;
        }
        let mut tmp = self.clone();
        let mut comm = self.comm;
        let mut shifted = false;
        let mut scale = Amount::from_i(1);
        let mut depth = 0;
        loop {
            let lg = with_pool(|p| p.bases[p.comms[comm].base].larger.clone());
            match lg {
                Some(step) if comm != 0 => {
                    depth += 1;
                    if depth > 100 {
                        break;
                    }
                    let st = step.number();
                    let mut next = tmp.clone();
                    if next.div(&st).is_err() {
                        break;
                    }
                    if next.abs().cmp_val(&Amount::from_i(1)) == Ordering::Less {
                        break;
                    }
                    tmp = next;
                    let _ = scale.mul(&st);
                    comm = step.comm;
                    shifted = true;
                }
                _ => break,
            }
        }
        if shifted {
            *self = tmp;
            if self.comm != 0 && comm_has_ann(self.comm) {
                let mut details = comm_ann(self.comm).unwrap();
                if let Some(p) = &mut details.price {
                    let _ = p.mul(&scale);
                }
                self.comm = commodity_with_ann(comm, &details);
            } else {
                self.comm = comm;
            }
        }
    }
    pub fn unreduced(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_unreduce();
        t
    }
    pub fn strip_annotations(&self, keep: &KeepDetails) -> Amount {
        if !keep.keep_all(self.comm) {
            let mut t = self.clone();
            t.comm = strip_comm_annotations(self.comm, keep);
            return t;
        }
        self.clone()
    }
    pub fn annotate(&mut self, details: &Annotation) {
        if self.q.is_none() || !self.has_commodity() {
            return;
        }
        let base = comm_referent(self.comm);
        self.comm = commodity_with_ann(base, details);
    }
    pub fn to_long(&self) -> i64 {
        self.q().trunc() as i64
    }
    pub fn to_f64(&self) -> f64 {
        self.q().to_f64()
    }

    // ------------- printing --------------
    pub fn print(&self, flags: u32) -> String {
        let mut out = String::new();
        if self.q.is_none() {
            return "<null>".into();
        }
        let comm = self.comm;
        let cf = comm_flags(comm);
        let has_comm = comm != 0;
        if cf & CS_SUFFIXED == 0 {
            out.push_str(&comm_print(comm, flags & PRINT_ELIDE_QUOTES != 0));
            if cf & CS_SEPARATED != 0 {
                out.push(' ');
            }
        }
        let mut disp_prec = self.display_precision();
        let mut zeros_prec: i32 = if has_comm { comm_prec(comm) as i32 } else { 0 };
        if has_comm && self.cost_prec && self.prec > comm_prec(comm) {
            let widen = if comm_prec(comm) == 0 {
                true
            } else {
                let mut t = self.clone();
                t.in_place_roundto(comm_prec(comm) as i32);
                t.is_realzero()
            };
            if widen {
                disp_prec = self.prec;
                zeros_prec = self.prec as i32;
            }
        }
        out.push_str(&stream_out_q(&self.q(), disp_prec, zeros_prec, comm));
        if cf & CS_SUFFIXED != 0 {
            if cf & CS_SEPARATED != 0 {
                out.push(' ');
            }
            out.push_str(&comm_print(comm, flags & PRINT_ELIDE_QUOTES != 0));
        }
        out.push_str(&write_annotations(comm, flags & PRINT_NO_COMPUTED_ANNOTATIONS != 0, Some(self), flags));
        out
    }
    pub fn to_string(&self) -> String {
        self.print(0)
    }
    pub fn to_fullstring(&self) -> String {
        self.unrounded().print(0)
    }
    pub fn quantity_string(&self) -> String {
        self.number().print(0)
    }
}

pub fn comm_qualified_full(c: CommId) -> String {
    let mut s = comm_qualified(c);
    s.push_str(&write_annotations(c, false, None, 0));
    s
}

fn comm_print(c: CommId, elide: bool) -> String {
    let sym = comm_qualified(c);
    if elide && comm_has(c, CS_SEPARATED) && sym.starts_with('"') && sym.len() >= 2 {
        let sub = &sym[1..sym.len() - 1];
        if !sub.chars().all(|c| c.is_ascii_digit()) {
            return sub.to_string();
        }
    }
    sym
}

pub fn write_annotations(c: CommId, no_computed: bool, qty: Option<&Amount>, flags: u32) -> String {
    let ann = match comm_ann(c) {
        Some(a) => a,
        None => return String::new(),
    };
    let mut out = String::new();
    if let Some(price) = &ann.price {
        if !no_computed || !ann.has(A_PRICE_CALCULATED) {
            if ann.has(A_PRICE_NOT_PER_UNIT) && qty.is_some() && flags & PRINT_PRESERVE_TOTAL_COST != 0 {
                let mut total = (**price).clone();
                let _ = total.mul(&qty.unwrap().abs());
                out.push_str(&format!(
                    " {{{{{}{}}}}}",
                    if ann.has(A_PRICE_FIXATED) { "=" } else { "" },
                    total.to_string()
                ));
            } else {
                out.push_str(&format!(
                    " {{{}{}}}",
                    if ann.has(A_PRICE_FIXATED) { "=" } else { "" },
                    price.unreduced().to_string()
                ));
            }
        }
    }
    if let Some(d) = ann.date {
        if !no_computed || !ann.has(A_DATE_CALCULATED) {
            out.push_str(&format!(" [{}]", format_date_written(d)));
        }
    }
    if let Some(t) = &ann.tag {
        if !no_computed || !ann.has(A_TAG_CALCULATED) {
            out.push_str(&format!(" ({})", t));
        }
    }
    if let Some(v) = &ann.value_expr {
        if !ann.has(A_VALUE_EXPR_CALCULATED) {
            out.push_str(&format!(" (({}))", v));
        }
    }
    out
}

pub fn strip_comm_annotations(c: CommId, keep: &KeepDetails) -> CommId {
    let ann = match comm_ann(c) {
        Some(a) => a,
        None => return c,
    };
    let kp = keep.keep_price && (!keep.only_actuals || !ann.has(A_PRICE_CALCULATED));
    let kd = keep.keep_date && (!keep.only_actuals || !ann.has(A_DATE_CALCULATED));
    let kt = keep.keep_tag && (!keep.only_actuals || !ann.has(A_TAG_CALCULATED));
    let referent = comm_referent(c);
    if (kp && ann.price.is_some()) || (kd && ann.date.is_some()) || (kt && ann.tag.is_some()) {
        let mut n = Annotation::default();
        if kp {
            n.price = ann.price.clone();
        }
        if kd {
            n.date = ann.date;
        }
        if kt {
            n.tag = ann.tag.clone();
        }
        n.value_expr = ann.value_expr.clone();
        n.flags = ann.flags & (A_PRICE_FIXATED | A_PRICE_NOT_PER_UNIT | A_PRICE_CALCULATED | A_DATE_CALCULATED | A_TAG_CALCULATED);
        if !kp {
            n.flags &= !(A_PRICE_FIXATED | A_PRICE_NOT_PER_UNIT | A_PRICE_CALCULATED);
        }
        if !kd {
            n.flags &= !A_DATE_CALCULATED;
        }
        if !kt {
            n.flags &= !A_TAG_CALCULATED;
        }
        if n.is_empty() {
            return referent;
        }
        return commodity_with_ann(referent, &n);
    }
    referent
}

fn stream_out_q(q: &Q, prec: u32, zeros_prec: i32, comm: CommId) -> String {
    let mut buf = q.to_fixed(prec);
    if zeros_prec >= 0 {
        if let Some(point) = buf.find('.') {
            let bytes = buf.as_bytes();
            let mut idx = bytes.len() as isize;
            let zp = zeros_prec as isize;
            let pt = point as isize;
            let mut b = bytes.to_vec();
            loop {
                idx -= 1;
                if idx >= pt + 1 + zp && b[idx as usize] == b'0' {
                    b.truncate(idx as usize);
                } else {
                    break;
                }
            }
            if idx >= pt + zp && (idx as usize) < b.len() && b[idx as usize] == b'.' {
                b.truncate(idx as usize);
            }
            buf = String::from_utf8(b).unwrap();
        }
    }
    if comm == 0 {
        return buf;
    }
    let cf = comm_flags(comm);
    let mut integer_digits = 0;
    if cf & CS_THOUSANDS != 0 {
        for ch in buf.chars() {
            if ch == '.' {
                break;
            } else if ch != '-' {
                integer_digits += 1;
            }
        }
    }
    let sym = comm_symbol(comm);
    let time_colon = (sym == "h" || sym == "m") && (cf & CS_TIME_COLON != 0 || TIME_COLON_DEFAULT.with(|t| t.get()));
    let dec_comma = DECIMAL_COMMA_DEFAULT.with(|t| t.get()) || cf & CS_DECIMAL_COMMA != 0;
    let mut out = String::new();
    let chars: Vec<char> = buf.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '.' {
            if time_colon {
                out.push(':');
                let mut num_digits = 0;
                let mut frac: i64 = 0;
                let mut divisor: i64 = 1;
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    frac = frac * 10 + (chars[j] as i64 - 48);
                    divisor *= 10;
                    num_digits += 1;
                    j += 1;
                }
                let minutes = (frac * 60 + divisor / 2) / divisor;
                let min_width = if minutes == 0 { 1 } else if minutes >= 10 { 2 } else { 1 };
                let width = std::cmp::max(num_digits, min_width);
                out.push_str(&format!("{:0>w$}", minutes, w = width));
                break;
            } else if dec_comma {
                out.push(',');
            } else {
                out.push('.');
            }
        } else if ch == '-' {
            out.push(ch);
        } else {
            out.push(ch);
            if integer_digits > 3 {
                integer_digits -= 1;
                if integer_digits % 3 == 0 {
                    if time_colon {
                        out.push(':');
                    } else if cf & CS_THOUSANDS_APOS != 0 {
                        out.push('\'');
                    } else if dec_comma {
                        out.push('.');
                    } else {
                        out.push(',');
                    }
                }
            }
        }
        i += 1;
    }
    out
}

thread_local! {
    pub static DECIMAL_COMMA_DEFAULT: std::cell::Cell<bool> = std::cell::Cell::new(false);
    pub static TIME_COLON_DEFAULT: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

// ---------------- parsing ----------------

pub struct Cursor<'a> {
    pub s: &'a [u8],
    pub pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(s: &'a str) -> Cursor<'a> {
        Cursor { s: s.as_bytes(), pos: 0 }
    }
    pub fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }
    pub fn eof(&self) -> bool {
        self.pos >= self.s.len()
    }
    pub fn peek_nonws(&mut self) -> Option<u8> {
        while self.pos < self.s.len() && is_space(self.s[self.pos]) {
            self.pos += 1;
        }
        self.peek()
    }
    pub fn rest(&self) -> &'a str {
        std::str::from_utf8(&self.s[self.pos..]).unwrap_or("")
    }
}

fn is_reserved(s: &str) -> bool {
    matches!(s, "and" | "div" | "else" | "false" | "if" | "or" | "not" | "true")
}

pub fn parse_symbol(cur: &mut Cursor) -> R<String> {
    let start = cur.pos;
    let mut symbol = String::new();
    let c = cur.peek_nonws();
    if c == Some(b'"') {
        cur.pos += 1;
        let st = cur.pos;
        while cur.pos < cur.s.len() && cur.s[cur.pos] != b'"' {
            cur.pos += 1;
        }
        if cur.pos < cur.s.len() {
            symbol = String::from_utf8_lossy(&cur.s[st..cur.pos]).to_string();
            cur.pos += 1;
        } else {
            return err("Quoted commodity symbol lacks closing quote");
        }
    } else {
        let mut bytes: Vec<u8> = vec![];
        while let Some(c) = cur.peek() {
            if INVALID[c as usize] != 0 {
                break;
            }
            cur.pos += 1;
            let mut ch = c;
            if ch == b'\\' {
                match cur.peek() {
                    Some(n) => {
                        ch = n;
                        cur.pos += 1;
                    }
                    None => return err("Backslash at end of commodity name"),
                }
            }
            bytes.push(ch);
        }
        symbol = String::from_utf8_lossy(&bytes).to_string();
        if is_reserved(&symbol) {
            symbol.clear();
        }
    }
    if symbol.is_empty() {
        cur.pos = start;
    }
    Ok(symbol)
}

fn parse_quantity(cur: &mut Cursor) -> String {
    let mut value = String::new();
    match cur.peek_nonws() {
        Some(b'-') => {
            value.push('-');
            cur.pos += 1;
        }
        Some(b'+') => {
            cur.pos += 1;
        }
        _ => {}
    }
    while let Some(c) = cur.peek() {
        if c.is_ascii_digit() || c == b'.' || c == b',' || c == b'\'' {
            value.push(c as char);
            cur.pos += 1;
        } else {
            break;
        }
    }
    while let Some(l) = value.chars().last() {
        if !l.is_ascii_digit() {
            value.pop();
            cur.pos -= 1;
        } else {
            break;
        }
    }
    if let Some(l) = value.chars().last() {
        if l.is_ascii_digit() && cur.peek() == Some(b'.') {
            cur.pos += 1;
            value.push('.');
        }
    }
    value
}

impl Annotation {
    pub fn parse(&mut self, cur: &mut Cursor) -> R<()> {
        loop {
            let pos = cur.pos;
            let c = cur.peek_nonws();
            match c {
                Some(b'{') => {
                    if self.price.is_some() {
                        return err("Commodity specifies more than one price");
                    }
                    cur.pos += 1;
                    if cur.peek() == Some(b'{') {
                        cur.pos += 1;
                        self.flags |= A_PRICE_NOT_PER_UNIT;
                    }
                    if cur.peek_nonws() == Some(b'=') {
                        cur.pos += 1;
                        self.flags |= A_PRICE_FIXATED;
                    }
                    let st = cur.pos;
                    while cur.pos < cur.s.len() && cur.s[cur.pos] != b'}' {
                        cur.pos += 1;
                    }
                    let buf = String::from_utf8_lossy(&cur.s[st..cur.pos]).to_string();
                    if cur.peek() == Some(b'}') {
                        cur.pos += 1;
                        if self.has(A_PRICE_NOT_PER_UNIT) {
                            if cur.peek() != Some(b'}') {
                                return err("Commodity lot price lacks double closing brace");
                            }
                            cur.pos += 1;
                        }
                    } else {
                        return err("Commodity lot price lacks closing brace");
                    }
                    let temp = Amount::parse_str(&buf, PARSE_NO_MIGRATE)?;
                    self.price = Some(Box::new(temp));
                }
                Some(b'[') => {
                    if self.date.is_some() {
                        return err("Commodity specifies more than one date");
                    }
                    cur.pos += 1;
                    let st = cur.pos;
                    while cur.pos < cur.s.len() && cur.s[cur.pos] != b']' {
                        cur.pos += 1;
                    }
                    let buf = String::from_utf8_lossy(&cur.s[st..cur.pos]).to_string();
                    if cur.peek() == Some(b']') {
                        cur.pos += 1;
                    } else {
                        return err("Commodity date lacks closing bracket");
                    }
                    self.date = Some(parse_date(&buf)?);
                }
                Some(b'(') => {
                    cur.pos += 1;
                    let c2 = cur.peek();
                    if c2 == Some(b'@') {
                        cur.pos = pos;
                        break;
                    } else if c2 == Some(b'(') {
                        cur.pos += 1;
                        if self.value_expr.is_some() {
                            return err("Commodity specifies more than one valuation expression");
                        }
                        let mut depth = 0;
                        let mut buf = String::new();
                        while let Some(c) = cur.peek() {
                            if c == b'\n' {
                                break;
                            }
                            if c == b')' && depth == 0 {
                                break;
                            }
                            cur.pos += 1;
                            if c == b'(' {
                                depth += 1;
                            } else if c == b')' {
                                depth -= 1;
                            }
                            buf.push(c as char);
                        }
                        if cur.peek() == Some(b')') {
                            cur.pos += 1;
                            if cur.peek() == Some(b')') {
                                cur.pos += 1;
                            } else {
                                return err("Commodity valuation expression lacks closing parentheses");
                            }
                        } else {
                            return err("Commodity valuation expression lacks closing parentheses");
                        }
                        self.value_expr = Some(buf);
                    } else {
                        if self.tag.is_some() {
                            return err("Commodity specifies more than one tag");
                        }
                        let st = cur.pos;
                        while cur.pos < cur.s.len() && cur.s[cur.pos] != b')' {
                            cur.pos += 1;
                        }
                        let buf = String::from_utf8_lossy(&cur.s[st..cur.pos]).to_string();
                        if cur.peek() == Some(b')') {
                            cur.pos += 1;
                        } else {
                            return err("Commodity tag lacks closing parenthesis");
                        }
                        self.tag = Some(buf);
                    }
                }
                _ => {
                    cur.pos = pos;
                    break;
                }
            }
        }
        Ok(())
    }
}

impl Amount {
    pub fn parse_str(s: &str, flags: u32) -> R<Amount> {
        let mut cur = Cursor::new(s);
        match Amount::parse(&mut cur, flags)? {
            Some(a) => Ok(a),
            None => err("No quantity specified for amount"),
        }
    }

    /// Parse an amount. Returns Ok(None) on soft failure (cursor is left unspecified).
    pub fn parse(cur: &mut Cursor, flags: u32) -> R<Option<Amount>> {
        let mut symbol = String::new();
        let mut quant = String::new();
        let mut details = Annotation::default();
        let mut negative = false;
        let mut comm_flags: u32 = 0;

        let mut c = cur.peek_nonws();
        if c == Some(b'-') {
            negative = true;
            cur.pos += 1;
            c = cur.peek_nonws();
        } else if c == Some(b'+') {
            cur.pos += 1;
            c = cur.peek_nonws();
        }

        let at_end = |cur: &Cursor| cur.eof() || cur.peek() == Some(b'\n');
        if matches!(c, Some(x) if x.is_ascii_digit() || x == b'.') {
            quant = parse_quantity(cur);
            if !at_end(cur) {
                if is_space(cur.peek().unwrap()) {
                    comm_flags |= CS_SEPARATED;
                }
                symbol = parse_symbol(cur)?;
                if !symbol.is_empty() {
                    comm_flags |= CS_SUFFIXED;
                }
                if flags & PARSE_NO_ANNOT == 0 && !at_end(cur) {
                    details.parse(cur)?;
                }
            }
        } else {
            symbol = parse_symbol(cur)?;
            if !at_end(cur) {
                if is_space(cur.peek().unwrap()) {
                    comm_flags |= CS_SEPARATED;
                }
                quant = parse_quantity(cur);
                if flags & PARSE_NO_ANNOT == 0 && !quant.is_empty() && !at_end(cur) {
                    details.parse(cur)?;
                }
            }
        }

        if quant.is_empty() {
            if flags & PARSE_SOFT_FAIL != 0 {
                return Ok(None);
            }
            return err("No quantity specified for amount");
        }

        let comm: CommId = if symbol.is_empty() { 0 } else { comm_find_or_create(&symbol) };
        let mut prec: u32 = 0;
        let mut decimal_offset: u32 = 0;
        let qb: Vec<char> = quant.chars().collect();
        let mut string_index = qb.len();
        let mut last_comma: Option<usize> = None;
        let mut last_period: Option<usize> = None;
        let mut last_apos: Option<usize> = None;
        let mut no_more_commas = false;
        let mut no_more_periods = false;
        let no_migrate_style = comm_has(comm, CS_NO_MIGRATE);
        let mut decimal_comma_style = DECIMAL_COMMA_DEFAULT.with(|t| t.get()) || comm_has(comm, CS_DECIMAL_COMMA);

        for &ch in qb.iter().rev() {
            string_index -= 1;
            if ch == '.' {
                if no_more_periods {
                    return err("Too many periods in amount");
                }
                if decimal_comma_style {
                    if decimal_offset % 3 != 0 {
                        return err("Incorrect use of thousand-mark period");
                    }
                    comm_flags |= CS_THOUSANDS;
                    no_more_commas = true;
                } else if let Some(lc) = last_comma {
                    decimal_comma_style = true;
                    prec = (qb.len() - 1 - lc) as u32;
                    if decimal_offset % 3 != 0 {
                        return err("Incorrect use of thousand-mark period");
                    }
                    comm_flags |= CS_THOUSANDS;
                    no_more_commas = true;
                } else {
                    no_more_periods = true;
                    prec = decimal_offset;
                    decimal_offset = 0;
                }
                if last_period.is_none() {
                    last_period = Some(string_index);
                }
            } else if ch == ',' {
                if no_more_commas {
                    return err("Too many commas in amount");
                }
                if decimal_comma_style {
                    if last_period.is_some() {
                        return err("Incorrect use of decimal comma");
                    } else {
                        no_more_commas = true;
                        prec = decimal_offset;
                        decimal_offset = 0;
                    }
                } else {
                    let mut integer_part_is_zero = false;
                    if last_comma.is_none() && string_index > 0 {
                        let mut all_zeros = true;
                        for i in 0..string_index {
                            if qb[i] != '0' && !(i == 0 && qb[i] == '-') {
                                all_zeros = false;
                                break;
                            }
                        }
                        integer_part_is_zero = all_zeros;
                    }
                    if decimal_offset % 3 != 0 || (last_comma.is_none() && decimal_offset > 3) || integer_part_is_zero {
                        if last_comma.is_some() || last_period.is_some() {
                            return err("Incorrect use of thousand-mark comma");
                        } else {
                            decimal_comma_style = true;
                            no_more_commas = true;
                            prec = decimal_offset;
                            decimal_offset = 0;
                        }
                    } else {
                        comm_flags |= CS_THOUSANDS;
                        if last_comma.is_some() {
                            no_more_periods = true;
                        }
                    }
                }
                if last_comma.is_none() {
                    last_comma = Some(string_index);
                }
            } else if ch == '\'' {
                if decimal_offset % 3 != 0 {
                    return err("Incorrect use of thousand-mark apostrophe");
                }
                comm_flags |= CS_THOUSANDS | CS_THOUSANDS_APOS;
                if last_apos.is_none() {
                    last_apos = Some(string_index);
                }
            } else {
                decimal_offset += 1;
            }
        }
        if decimal_comma_style {
            comm_flags |= CS_DECIMAL_COMMA;
        }

        let mut keep = false;
        if flags & PARSE_NO_MIGRATE != 0 {
            keep = true;
        } else if comm != 0 && !no_migrate_style {
            comm_add_flags(comm, comm_flags);
            if comm_has(comm, C_PRECISION_FROM_PRICE) && prec > 0 {
                comm_set_prec(comm, prec);
                comm_drop_flags(comm, C_PRECISION_FROM_PRICE);
            } else if prec > comm_prec(comm) {
                comm_set_prec(comm, prec);
            }
        } else if comm == 0 && !no_migrate_style && flags & PARSE_APPLY_STYLE_TO_BARE != 0 {
            let numeric = CS_THOUSANDS | CS_DECIMAL_COMMA | CS_THOUSANDS_APOS;
            comm_add_flags(0, comm_flags & numeric);
            if prec > comm_prec(0) {
                comm_set_prec(0, prec);
            }
        }

        let digits: String = qb.iter().filter(|c| !matches!(c, ',' | '.' | '\'')).collect();
        let neg_digits = digits.starts_with('-');
        let ds = digits.trim_start_matches('-');
        let n: I = if ds.is_empty() { 0 } else { ds.parse::<I>().map_err(|_| mkerr("Amount too large"))? };
        let n = if neg_digits { -n } else { n };
        let mut q = if last_comma.is_some() || last_period.is_some() || last_apos.is_some() {
            Q::new(n, pow10(prec))
        } else {
            Q::int(n)
        };
        if negative {
            q = q.neg();
        }
        let mut a = Amount { q: Some(q), prec, keep, cost_prec: false, comm };
        if flags & PARSE_NO_REDUCE == 0 {
            a.in_place_reduce();
        }
        if a.comm != 0 && !details.is_empty() {
            if details.has(A_PRICE_NOT_PER_UNIT) {
                if let Some(p) = &mut details.price {
                    let _ = p.div(&a.abs());
                    if p.has_commodity() && p.keep {
                        let round_prec = (a.prec + comm_prec(p.comm) + EXTEND_BY_DIGITS) as i32;
                        p.in_place_roundto(round_prec);
                    }
                }
            }
            a.comm = commodity_with_ann(a.comm, &details);
        }
        Ok(Some(a))
    }

    pub fn parse_conversion(larger_str: &str, smaller_str: &str) -> R<()> {
        let mut larger = Amount::parse_str(larger_str, PARSE_NO_REDUCE)?;
        let mut smaller = Amount::parse_str(smaller_str, PARSE_NO_REDUCE)?;
        if !larger.number().is_realzero() {
            let ln = larger.number();
            smaller.div(&ln)?;
            larger.div(&ln)?;
        }
        let sn = smaller.number();
        larger.mul(&sn)?;
        if larger.comm != 0 && smaller.comm != 0 {
            let mut c = smaller.comm;
            loop {
                let sm = with_pool(|p| p.bases[p.comms[c].base].smaller.clone());
                match sm {
                    Some(s) => {
                        if s.comm == larger.comm {
                            return err("Commodity conversion would create a cycle");
                        }
                        c = s.comm;
                    }
                    None => break,
                }
            }
            let mut c = larger.comm;
            loop {
                let lg = with_pool(|p| p.bases[p.comms[c].base].larger.clone());
                match lg {
                    Some(s) => {
                        if s.comm == smaller.comm {
                            return err("Commodity conversion would create a cycle");
                        }
                        c = s.comm;
                    }
                    None => break,
                }
            }
        }
        if larger.comm != 0 {
            with_pool(|p| {
                let b = p.comms[larger.comm].base;
                p.bases[b].smaller = Some(smaller.clone());
            });
            let sf = comm_flags(smaller.comm);
            comm_add_flags(larger.comm, sf | C_NOMARKET);
        }
        if smaller.comm != 0 {
            with_pool(|p| {
                let b = p.comms[smaller.comm].base;
                p.bases[b].larger = Some(larger.clone());
            });
        }
        Ok(())
    }
}

// ---------- price history ----------

fn edge_key(a: usize, b: usize) -> (usize, usize) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

pub fn add_price(source: CommId, when: DateTime, price: &Amount, reflexive: bool) {
    let src = comm_referent(source);
    if reflexive {
        comm_add_flags(price.comm, C_PRIMARY);
    } else {
        comm_add_flags(src, C_PRIMARY);
    }
    let pc = comm_referent(price.comm);
    with_pool(|p| {
        let e = p.history.entry(edge_key(src, pc)).or_default();
        e.insert(when, price.clone());
    });
}

#[derive(Clone)]
pub struct PricePoint {
    pub when: DateTime,
    pub price: Amount,
}

fn edge_point(p: &Pool, a: usize, b: usize, moment: DateTime, oldest: Option<DateTime>) -> Option<(PricePoint, i64)> {
    let map = p.history.get(&edge_key(a, b))?;
    if map.is_empty() {
        return None;
    }
    // last entry with when <= moment
    let (w, pr) = map.range(..=moment).next_back()?;
    if let Some(o) = oldest {
        if *w < o {
            return None;
        }
    }
    Some((PricePoint { when: *w, price: pr.clone() }, moment - *w))
}

pub fn find_price(source: CommId, target: Option<CommId>, moment: DateTime, oldest: Option<DateTime>) -> Option<PricePoint> {
    let src = comm_referent(source);
    let res: FpRes = with_pool(|p| {
        match target {
            None => {
                let mut most_recent = moment;
                let mut price: Option<Amount> = None;
                let mut neighbors: Vec<usize> = vec![];
                for (&(a, b), _) in p.history.iter() {
                    if a == src {
                        neighbors.push(b);
                    } else if b == src {
                        neighbors.push(a);
                    }
                }
                neighbors.sort();
                neighbors.dedup();
                for nb in neighbors {
                    if let Some((pt, _)) = edge_point(p, src, nb, moment, oldest) {
                        if price.is_none() || pt.when > most_recent {
                            most_recent = pt.when;
                            price = Some(pt.price.clone());
                        }
                        let mut pr = price.clone().unwrap();
                        if comm_referent_p(p, pr.comm) == src {
                            pr.in_place_invert();
                            pr.comm = nb;
                            price = Some(pr);
                        }
                    }
                }
                FpRes::Done(price.map(|pr| PricePoint { when: most_recent, price: pr }))
            }
            Some(t) => {
                let tgt = p.comms[t].referent;
                if src == tgt {
                    return FpRes::Done(None);
                }
                // direct edge
                if let Some((pt, _)) = edge_point(p, src, tgt, moment, oldest) {
                    let mut pr = pt.price.clone();
                    if comm_referent_p(p, pr.comm) != tgt {
                        pr = pr.inverted();
                    }
                    pr.comm = t;
                    return FpRes::Done(Some(PricePoint { when: pt.when, price: pr }));
                }
                // minimax-staleness path search (dijkstra with max combine)
                let mut nodes: Vec<usize> = vec![];
                for &(a, b) in p.history.keys() {
                    nodes.push(a);
                    nodes.push(b);
                }
                nodes.sort();
                nodes.dedup();
                let mut dist: HashMap<usize, i64> = HashMap::new();
                let mut pred: HashMap<usize, usize> = HashMap::new();
                let mut done: std::collections::HashSet<usize> = Default::default();
                dist.insert(src, 0);
                loop {
                    let mut best: Option<(usize, i64)> = None;
                    for (&n, &d) in dist.iter() {
                        if !done.contains(&n) && (best.is_none() || d < best.unwrap().1 || (d == best.unwrap().1 && n < best.unwrap().0)) {
                            best = Some((n, d));
                        }
                    }
                    let (u, du) = match best {
                        Some(b) => b,
                        None => break,
                    };
                    done.insert(u);
                    for &v in &nodes {
                        if done.contains(&v) {
                            continue;
                        }
                        if let Some((_, w)) = edge_point(p, u, v, moment, oldest) {
                            let nd = du.max(w);
                            if dist.get(&v).map_or(true, |&d| nd < d) {
                                dist.insert(v, nd);
                                pred.insert(v, u);
                            }
                        }
                    }
                }
                if !pred.contains_key(&tgt) {
                    return FpRes::Done(None);
                }
                let mut price: Option<Amount> = None;
                let mut steps: Vec<(Amount, bool)> = vec![];
                let mut least_recent = moment;
                let mut last_target = tgt;
                let mut v = tgt;
                while let Some(&u) = pred.get(&v) {
                    let (pt, _) = match edge_point(p, u, v, moment, oldest) { Some(x) => x, None => return FpRes::Done(None) };
                    let first_run = price.is_none();
                    if first_run || pt.when < least_recent {
                        least_recent = pt.when;
                    }
                    let pp = pt.price.clone();
                    let pc = comm_referent_p(p, pp.comm);
                    if !first_run {
                        steps.push((pp.clone(), pc != last_target));
                    } else if pc != last_target {
                        price = Some(pp.inverted());
                    } else {
                        price = Some(pp);
                    }
                    last_target = if last_target == v { u } else { v };
                    v = u;
                }
                match price {
                    None => FpRes::Done(None),
                    Some(pr) => FpRes::Path(pr, steps, least_recent, t),
                }
            }
        }
    });
    match res {
        FpRes::Done(x) => x,
        FpRes::Path(mut pr, steps, least_recent, t) => {
            for (pp, inv) in steps {
                if inv {
                    let _ = pr.mul(&pp.inverted());
                } else {
                    let _ = pr.mul(&pp);
                }
            }
            pr.comm = t;
            Some(PricePoint { when: least_recent, price: pr })
        }
    }
}

enum FpRes {
    Done(Option<PricePoint>),
    Path(Amount, Vec<(Amount, bool)>, DateTime, CommId),
}

fn comm_referent_p(p: &Pool, c: CommId) -> usize {
    p.comms[c].referent
}

impl Amount {
    /// Market value of this amount in terms of `in_terms_of` (or the default).
    pub fn value(&self, moment: DateTime, in_terms_of: Option<CommId>) -> Option<Amount> {
        if self.q.is_none() {
            return None;
        }
        let comm = self.comm;
        if comm != 0 {
            let f = comm_flags(comm);
            let ok = in_terms_of.is_some() || ((f & C_PRIMARY == 0) && !(f & C_NOMARKET != 0 && f & C_BUILTIN == 0));
            if ok {
                let mut point: Option<PricePoint> = None;
                let mut target = in_terms_of;
                if let Some(ann) = self.annotation() {
                    if let Some(pr) = &ann.price {
                        if ann.has(A_PRICE_FIXATED) {
                            point = Some(PricePoint { when: 0, price: (**pr).clone() });
                        } else if target.is_none() {
                            target = Some(pr.comm);
                        }
                    }
                }
                if let Some(t) = target {
                    if comm_referent(comm) == comm_referent(t) {
                        return Some(self.with_commodity(comm_referent(t)));
                    }
                }
                if point.is_none() {
                    point = find_price(comm, target, moment, None);
                    if point.is_none() {
                        // scaled lookup via larger commodities
                        let lg = with_pool(|p| p.bases[p.comms[comm].base].larger.clone());
                        if lg.is_some() {
                            let mut scaled = self.clone();
                            let mut depth = 0;
                            let mut found = None;
                            loop {
                                let l = with_pool(|p| p.bases[p.comms[scaled.comm].base].larger.clone());
                                match l {
                                    Some(l) if found.is_none() => {
                                        depth += 1;
                                        if depth > 100 {
                                            break;
                                        }
                                        let _ = scaled.div(&l.number());
                                        scaled.comm = l.comm;
                                        if let Some(t) = target {
                                            if comm_referent(scaled.comm) == comm_referent(t) {
                                                return Some(scaled);
                                            }
                                        }
                                        found = find_price(scaled.comm, target, moment, None);
                                    }
                                    _ => break,
                                }
                            }
                            if let Some(pt) = found {
                                let mut price = pt.price.clone();
                                let _ = price.multiply(&scaled, true);
                                price.in_place_round();
                                return Some(price);
                            }
                        }
                    }
                }
                if let Some(pt) = point {
                    let mut price = pt.price.clone();
                    let _ = price.multiply(self, true);
                    price.in_place_round();
                    return Some(price);
                }
            }
        }
        None
    }
}
