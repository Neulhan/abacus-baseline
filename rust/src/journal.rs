// Journal model, textual parser and transaction finalization.
use crate::amount::*;
use crate::expr::*;
use crate::regex::Regex;
use crate::times::*;
use crate::util::*;
use crate::value::*;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

pub const POST_VIRTUAL: u32 = 0x0001;
pub const POST_MUST_BALANCE: u32 = 0x0002;
pub const POST_CALCULATED: u32 = 0x0004;
pub const POST_COST_CALCULATED: u32 = 0x0008;
pub const POST_COST_IN_FULL: u32 = 0x0010;
pub const POST_COST_VIRTUAL: u32 = 0x0020;
pub const POST_COST_FIXATED: u32 = 0x0040;
pub const POST_DEFERRED: u32 = 0x0080;
pub const POST_AMOUNT_USER_ANNOTATED: u32 = 0x0100;
pub const POST_AMOUNT_USER_DATE: u32 = 0x0200;
pub const ITEM_GENERATED: u32 = 0x0400;
pub const ITEM_INFERRED: u32 = 0x0800;
pub const ITEM_NOTE_ON_NEXT_LINE: u32 = 0x1000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Uncleared,
    Cleared,
    Pending,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Check {
    Permissive,
    Normal,
    Warning,
    Error,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub items: Vec<(String, Option<Value>)>,
}

impl Meta {
    pub fn find(&self, k: &str) -> Option<usize> {
        let lk = k.to_lowercase();
        self.items.iter().position(|(n, _)| n.to_lowercase() == lk)
    }
    pub fn set(&mut self, k: &str, v: Option<Value>, overwrite: bool) {
        let v = match v {
            Some(Value::Void) => None,
            Some(Value::Str(ref s)) if s.is_empty() => None,
            o => o,
        };
        match self.find(k) {
            None => {
                // keep ordered case-insensitively by key
                let lk = k.to_lowercase();
                let pos = self.items.iter().position(|(n, _)| n.to_lowercase() > lk).unwrap_or(self.items.len());
                self.items.insert(pos, (k.to_string(), v));
            }
            Some(i) => {
                if overwrite {
                    self.items[i].1 = v;
                }
            }
        }
    }
    pub fn has_tag(&self, k: &str) -> bool {
        self.find(k).is_some()
    }
    pub fn get(&self, k: &str) -> Option<Option<Value>> {
        self.find(k).map(|i| self.items[i].1.clone())
    }
    pub fn has_mask(&self, tag: &Mask, val: Option<&Mask>) -> bool {
        for (n, v) in &self.items {
            if tag.matches(n) {
                match val {
                    None => return true,
                    Some(vm) => {
                        if let Some(v) = v {
                            return vm.matches(&v.to_string_val());
                        }
                    }
                }
            }
        }
        false
    }
    pub fn get_mask(&self, tag: &Mask, val: Option<&Mask>) -> Option<Option<Value>> {
        for (n, v) in &self.items {
            if tag.matches(n) {
                match val {
                    None => return Some(v.clone()),
                    Some(vm) => {
                        if let Some(vv) = v {
                            if vm.matches(&vv.to_string_val()) {
                                return Some(v.clone());
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
pub struct Pos {
    pub path: Rc<String>,
    pub beg_line: usize,
    pub end_line: usize,
    pub beg_pos: usize,
    pub end_pos: usize,
    pub seq: usize,
}

#[derive(Clone, Debug)]
pub struct Post {
    pub xact: usize,
    pub account: usize,
    pub amount: Amount,
    pub cost: Option<Amount>,
    pub given_cost: Option<Amount>,
    pub assigned: Option<Amount>,
    pub flags: u32,
    pub state: State,
    pub note: Option<String>,
    pub meta: Meta,
    pub date: Option<Date>,
    pub aux_date: Option<Date>,
    pub payee: Option<String>,
    pub pos: Option<Pos>,
}

impl Post {
    pub fn new(account: usize, amount: Amount) -> Post {
        Post {
            xact: usize::MAX,
            account,
            amount,
            cost: None,
            given_cost: None,
            assigned: None,
            flags: 0,
            state: State::Uncleared,
            note: None,
            meta: Meta::default(),
            date: None,
            aux_date: None,
            payee: None,
            pos: None,
        }
    }
    pub fn has(&self, f: u32) -> bool {
        self.flags & f != 0
    }
    pub fn must_balance(&self) -> bool {
        !self.has(POST_VIRTUAL) || self.has(POST_MUST_BALANCE)
    }
}

#[derive(Clone, Debug)]
pub struct Xact {
    pub date: Date,
    pub aux_date: Option<Date>,
    pub state: State,
    pub code: Option<String>,
    pub payee: String,
    pub note: Option<String>,
    pub meta: Meta,
    pub posts: Vec<usize>,
    pub pos: Option<Pos>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub name: String,
    pub parent: Option<usize>,
    pub children: BTreeMap<String, usize>,
    pub posts: Vec<usize>,
    pub known: bool,
    pub depth: usize,
    pub fullname: String,
    pub note: Option<String>,
    pub meta: Meta,
}

pub struct Journal {
    pub accounts: Vec<Account>,
    pub xacts: Vec<Xact>,
    pub posts: Vec<Post>,
    pub bucket: Option<usize>,
    pub aliases: BTreeMap<String, usize>,
    pub payee_aliases: Vec<(Mask, String)>,
    pub payee_rewrites: Vec<(Mask, String)>,
    pub account_rewrites: Vec<(Mask, String)>,
    pub known_payees: Vec<String>,
    pub payee_uuid: HashMap<String, String>,
    pub payees_for_unknown: Vec<(Mask, usize)>,
    pub checking: Check,
    pub commodity_checking: Check,
    pub check_payees: bool,
    pub no_aliases: bool,
    pub recursive_aliases: bool,
    pub check_in_file_order: bool,
    pub paths: Vec<Rc<String>>,
    pub seq: usize,
    pub use_aux_date: bool,
    pub auto_xacts: Vec<AutoXact>,
    pub period_xacts: Vec<PeriodXact>,
    pub sources: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct AutoXact {
    pub pred: String,
    pub posts: Vec<Post>,
}
#[derive(Clone, Debug)]
pub struct PeriodXact {
    pub period: String,
    pub posts: Vec<usize>,
}

impl Journal {
    pub fn new() -> Journal {
        let master = Account {
            name: String::new(),
            parent: None,
            children: BTreeMap::new(),
            posts: vec![],
            known: false,
            depth: 0,
            fullname: String::new(),
            note: None,
            meta: Meta::default(),
        };
        Journal {
            accounts: vec![master],
            xacts: vec![],
            posts: vec![],
            bucket: None,
            aliases: BTreeMap::new(),
            payee_aliases: vec![],
            payee_rewrites: vec![],
            account_rewrites: vec![],
            known_payees: vec![],
            payee_uuid: HashMap::new(),
            payees_for_unknown: vec![],
            checking: Check::Normal,
            commodity_checking: Check::Normal,
            check_payees: false,
            no_aliases: false,
            recursive_aliases: false,
            check_in_file_order: false,
            paths: vec![],
            seq: 0,
            use_aux_date: false,
            auto_xacts: vec![],
            period_xacts: vec![],
            sources: vec![],
        }
    }

    pub fn find_account_from(&mut self, from: usize, name: &str, auto_create: bool) -> R<Option<usize>> {
        let (first, rest) = match name.find(':') {
            None => (name, ""),
            Some(i) => (&name[..i], &name[i + 1..]),
        };
        if first.is_empty() {
            return err("Account name contains an empty sub-account name");
        }
        let child = match self.accounts[from].children.get(first) {
            Some(&c) => c,
            None => {
                if !auto_create {
                    return Ok(None);
                }
                let id = self.accounts.len();
                let depth = self.accounts[from].depth + 1;
                let full = if from == 0 { first.to_string() } else { format!("{}:{}", self.accounts[from].fullname, first) };
                self.accounts.push(Account {
                    name: first.to_string(),
                    parent: Some(from),
                    children: BTreeMap::new(),
                    posts: vec![],
                    known: false,
                    depth,
                    fullname: full,
                    note: None,
                    meta: Meta::default(),
                });
                self.accounts[from].children.insert(first.to_string(), id);
                id
            }
        };
        if rest.is_empty() {
            Ok(Some(child))
        } else {
            self.find_account_from(child, rest, auto_create)
        }
    }

    pub fn find_account(&mut self, name: &str) -> R<usize> {
        Ok(self.find_account_from(0, name, true)?.unwrap())
    }

    pub fn expand_aliases(&mut self, name: &str) -> R<Option<usize>> {
        if self.no_aliases {
            return Ok(None);
        }
        let original = name.to_string();
        let mut name = name.to_string();
        let mut result: Option<usize> = None;
        let mut seen: Vec<String> = vec![];
        let mut keep = true;
        loop {
            if !self.aliases.is_empty() {
                if let Some(&a) = self.aliases.get(&name) {
                    if seen.contains(&name) {
                        return err(format!("Infinite recursion on alias expansion for {}", name));
                    }
                    seen.push(name.clone());
                    result = Some(a);
                    name = self.accounts[a].fullname.clone();
                } else {
                    let mut pos = 0usize;
                    let mut found = false;
                    while pos < name.len() {
                        let colon = name[pos..].find(':').map(|i| i + pos);
                        let comp_end = colon.unwrap_or(name.len());
                        let comp = name[pos..comp_end].to_string();
                        if let Some(&j) = self.aliases.get(&comp) {
                            if !seen.contains(&comp) {
                                let target = self.accounts[j].fullname.clone();
                                let mut already = false;
                                if comp_end >= target.len() {
                                    let start = comp_end - target.len();
                                    if (start == 0 || name.as_bytes()[start - 1] == b':') && name[start..].starts_with(&target) {
                                        already = true;
                                    }
                                }
                                if !already {
                                    seen.push(comp);
                                    let mut nn = String::new();
                                    if pos > 0 {
                                        nn.push_str(&name[..pos]);
                                    }
                                    nn.push_str(&target);
                                    if let Some(c) = colon {
                                        nn.push_str(&name[c..]);
                                    }
                                    let r = self.find_account(&nn)?;
                                    result = Some(r);
                                    name = self.accounts[r].fullname.clone();
                                    found = true;
                                    break;
                                }
                            }
                        }
                        if !self.recursive_aliases || colon.is_none() {
                            break;
                        }
                        pos = colon.unwrap() + 1;
                    }
                    if !found {
                        keep = false;
                    }
                }
            } else {
                keep = false;
            }
            if !(keep && self.recursive_aliases) {
                break;
            }
        }
        if self.recursive_aliases && !seen.is_empty() && name == original {
            return err(format!("Infinite recursion on alias expansion for {}", name));
        }
        Ok(result)
    }

    pub fn register_account(&mut self, name: &str, post_payee: Option<&str>, generated: bool, has_post: bool, master: usize) -> R<usize> {
        let mut result = match self.expand_aliases(name)? {
            Some(r) => r,
            None => match self.find_account_from(master, name, true)? {
                Some(r) => r,
                None => unreachable!(),
            },
        };
        if self.accounts[result].name == "Unknown" {
            if let Some(p) = post_payee {
                for (m, a) in &self.payees_for_unknown {
                    if m.matches(p) {
                        result = *a;
                        break;
                    }
                }
            }
        }
        if self.checking == Check::Warning || self.checking == Check::Error {
            if !self.accounts[result].known {
                if !has_post {
                    self.accounts[result].known = true;
                } else if generated {
                    self.accounts[result].known = true;
                } else {
                    let fname = self.accounts[result].fullname.clone();
                    let mut has_tmpl = fname.contains("%(");
                    if !has_tmpl {
                        let b = fname.as_bytes();
                        for i in 0..b.len().saturating_sub(1) {
                            if b[i] == b'$' && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == b'_') {
                                has_tmpl = true;
                                break;
                            }
                        }
                    }
                    if has_tmpl {
                        self.accounts[result].known = true;
                    } else if self.checking == Check::Warning {
                        eprintln!("Warning: {} {}", "", format!("Unknown account '{}'", fname));
                    } else {
                        return err(format!("Unknown account '{}'", fname));
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn translate_payee(&self, name: &str) -> String {
        for (m, p) in &self.payee_aliases {
            if m.matches(name) {
                return if p.is_empty() { name.to_string() } else { p.clone() };
            }
        }
        name.to_string()
    }

    pub fn validate_payee(&mut self, name: &str) -> R<String> {
        let payee = self.translate_payee(name);
        if self.check_payees && (self.checking == Check::Warning || self.checking == Check::Error) && !self.known_payees.contains(&payee) {
            if self.checking == Check::Error {
                return err(format!("Unknown payee '{}'", payee));
            }
        }
        Ok(payee)
    }

    pub fn register_payee(&mut self, name: &str) -> String {
        if self.check_payees && (self.checking == Check::Warning || self.checking == Check::Error) && !self.known_payees.contains(&name.to_string()) {
            self.known_payees.push(name.to_string());
        }
        name.to_string()
    }

    pub fn register_commodity(&mut self, comm: CommId, has_post: bool) -> R<()> {
        let style = if self.commodity_checking != Check::Normal { self.commodity_checking } else { self.checking };
        if style == Check::Warning || style == Check::Error {
            if !comm_has(comm, C_KNOWN) {
                if !has_post {
                    comm_add_flags(comm, C_KNOWN);
                } else if style == Check::Error {
                    return err(format!("Unknown commodity '{}'", comm_symbol(comm)));
                }
            }
        }
        Ok(())
    }

    // ---- item accessors ----
    pub fn post_date(&self, p: usize) -> Date {
        let post = &self.posts[p];
        if self.use_aux_date {
            if let Some(a) = self.post_aux_date(p) {
                return a;
            }
        }
        self.post_primary_date(p)
    }
    pub fn post_primary_date(&self, p: usize) -> Date {
        let post = &self.posts[p];
        match post.date {
            Some(d) => d,
            None => self.xacts[post.xact].date,
        }
    }
    pub fn post_aux_date(&self, p: usize) -> Option<Date> {
        let post = &self.posts[p];
        post.aux_date.or(self.xacts[post.xact].aux_date)
    }
    pub fn post_payee(&self, p: usize) -> String {
        let post = &self.posts[p];
        if let Some(pp) = &post.payee {
            return pp.clone();
        }
        if let Some(Some(v)) = post.meta.get("Payee") {
            return v.to_string_val();
        }
        self.xacts[post.xact].payee.clone()
    }
    pub fn post_state(&self, p: usize) -> State {
        self.posts[p].state
    }
    pub fn account_fullname(&self, a: usize) -> &str {
        &self.accounts[a].fullname
    }
}

// ---------- exchange ----------

pub struct CostBreakdown {
    pub amount: Amount,
    pub final_cost: Amount,
    pub basis_cost: Amount,
}

pub fn exchange_prices(commodity: CommId, per_unit: &Amount, moment: DateTime) {
    add_price(commodity, moment, per_unit, true);
}

pub fn exchange(
    amount: &Amount,
    cost: &Amount,
    is_per_unit: bool,
    add_pr: bool,
    moment: Option<DateTime>,
    lot_date: Option<Date>,
) -> R<CostBreakdown> {
    let commodity = amount.comm;
    let current_annotation = comm_ann(commodity);
    let mut per_unit_cost = if is_per_unit || amount.is_zero() { cost.abs() } else {
        let mut t = cost.clone();
        t.div(amount)?;
        t.abs()
    };
    if !cost.has_commodity() {
        per_unit_cost.clear_commodity();
    }
    if cost.has_annotation() {
        per_unit_cost = per_unit_cost.strip_annotations(&KeepDetails::default());
    }
    if per_unit_cost.has_commodity() && per_unit_cost.keep_precision() {
        let round_prec = if !is_per_unit && !amount.is_zero() {
            (amount.precision() + comm_prec(per_unit_cost.comm) + EXTEND_BY_DIGITS) as i32
        } else {
            per_unit_cost.display_precision() as i32
        };
        per_unit_cost.in_place_roundto(round_prec);
    }
    let cost_has_lot_price_in_amount_currency = match cost.annotation() {
        Some(a) => match &a.price {
            Some(pr) => pr.has_commodity() && comm_referent(pr.comm) == comm_referent(commodity),
            None => false,
        },
        None => false,
    };
    let cur_fixated_price = match &current_annotation {
        Some(a) => a.price.is_some() && a.has(A_PRICE_FIXATED),
        None => false,
    };
    if add_pr
        && !per_unit_cost.is_realzero()
        && !cur_fixated_price
        && !cost_has_lot_price_in_amount_currency
        && comm_referent(commodity) != comm_referent(per_unit_cost.comm)
    {
        exchange_prices(commodity, &per_unit_cost, moment.unwrap_or_else(current_time));
    }
    let final_cost = if !is_per_unit {
        cost.clone()
    } else {
        let mut t = cost.clone();
        t.mul(&amount.abs())?;
        t
    };
    let basis_cost = match &current_annotation {
        Some(a) if a.price.is_some() => {
            let mut t = (**a.price.as_ref().unwrap()).clone();
            t.mul(amount)?;
            t.unrounded()
        }
        _ => final_cost.clone(),
    };
    let mut ann = Annotation::default();
    ann.price = Some(Box::new(per_unit_cost.clone()));
    ann.date = match lot_date {
        Some(d) => Some(d),
        None => moment.map(|m| m.div_euclid(86400) as i32),
    };
    ann.flags |= A_PRICE_CALCULATED;
    if cur_fixated_price || current_annotation.as_ref().map_or(false, |a| a.has(A_PRICE_FIXATED)) {
        ann.flags |= A_PRICE_FIXATED;
    }
    if lot_date.is_none() && moment.is_some() {
        ann.flags |= A_DATE_CALCULATED;
    }
    let mut amt = amount.clone();
    // amount_t(amount, annotation): re-annotate the referent commodity
    amt.annotate(&ann);
    Ok(CostBreakdown { amount: amt, final_cost, basis_cost })
}

// ---------- finalize ----------

fn account_ends_special(name: &str) -> bool {
    match name.as_bytes().last() {
        None => false,
        Some(&c) => c.is_ascii_digit() || c == b')' || c == b'}' || c == b']',
    }
}

fn add_or_set(v: &mut Value, a: &Value) -> R<()> {
    if v.is_null() {
        *v = a.clone();
        Ok(())
    } else {
        v.add(a)
    }
}

pub fn magnitude(j: &Journal, x: usize) -> Value {
    let mut half = Value::Int(0);
    for &p in &j.xacts[x].posts {
        let post = &j.posts[p];
        if !post.amount.is_null() && post.amount.sign() > 0 {
            if let Some(c) = &post.cost {
                let _ = half.add(&Value::Amount(c.clone()));
            } else {
                let _ = half.add(&Value::Amount(post.amount.clone()));
            }
        }
    }
    half
}

pub fn value_context(v: &Value) -> String {
    v.print(20, 20, PRINT_RIGHT_JUSTIFY)
}

fn set_cost_prec_if_needed(j: &Journal, x: usize, amt: &mut Amount) {
    let comm = amt.comm;
    for &p in &j.xacts[x].posts {
        let post = &j.posts[p];
        if let Some(cost) = &post.cost {
            if !post.amount.is_null() && !post.amount.is_zero() {
                if cost.comm == comm_referent(comm) {
                    let cost_prec = cost.precision();
                    let amt_prec = post.amount.precision();
                    let price_prec = if cost_prec > amt_prec { cost_prec - amt_prec } else { cost_prec };
                    if price_prec > comm_prec(comm) {
                        let mut rounded = amt.clone();
                        rounded.in_place_roundto(price_prec as i32);
                        if !amt.equals(&rounded) {
                            continue;
                        }
                        let mut truncated = amt.clone();
                        truncated.in_place_truncate();
                        if !amt.equals(&truncated) {
                            amt.set_cost_precision(price_prec);
                        }
                        return;
                    }
                }
            }
        }
    }
}

/// Returns Ok(true) if the xact should be kept, Ok(false) to ignore it completely.
pub fn finalize_xact(j: &mut Journal, x: usize, ctx_pathname: &str) -> R<bool> {
    let mut balance = Value::Void;
    let mut virtual_balance = Value::Void;
    let mut null_post: Option<usize> = None;
    let mut virtual_null_post: Option<usize> = None;
    let post_ids: Vec<usize> = j.xacts[x].posts.clone();

    for &p in &post_ids {
        if !j.posts[p].must_balance() {
            continue;
        }
        let is_virt = j.posts[p].has(POST_VIRTUAL);
        let amt = match &j.posts[p].cost {
            Some(c) => c.clone(),
            None => j.posts[p].amount.clone(),
        };
        if !amt.is_null() {
            let v = if amt.keep_precision() { amt.rounded().reduced() } else { amt.reduced() };
            let tgt = if is_virt { &mut virtual_balance } else { &mut balance };
            add_or_set(tgt, &Value::Amount(v))?;
        } else {
            let cur = if is_virt { &mut virtual_null_post } else { &mut null_post };
            if let Some(cp) = *cur {
                let post_bad = account_ends_special(&j.accounts[j.posts[p].account].fullname);
                let np_bad = account_ends_special(&j.accounts[j.posts[cp].account].fullname);
                if post_bad || np_bad {
                    let nm = if post_bad { &j.accounts[j.posts[p].account].fullname } else { &j.accounts[j.posts[cp].account].fullname };
                    return err(format!("Posting with null amount's account may be misspelled:\n  \"{}\"", nm));
                } else {
                    return err("Only one posting with null amount allowed per transaction");
                }
            }
            *cur = Some(p);
        }
    }

    // bucket
    if let Some(b) = j.bucket {
        if post_ids.len() == 1 && !balance.is_null() {
            let mut np = Post::new(b, Amount::null());
            np.flags |= ITEM_INFERRED;
            np.state = j.posts[post_ids[0]].state;
            np.xact = x;
            let id = j.posts.len();
            j.posts.push(np);
            j.xacts[x].posts.push(id);
            null_post = Some(id);
        }
    }

    // two-commodity cost inference
    if null_post.is_none() {
        if let Value::Balance(bal) = &balance {
            if bal.amounts.len() == 2 {
                let mut saw_cost = false;
                let mut top_post: Option<usize> = None;
                for &p in &j.xacts[x].posts.clone() {
                    let post = &j.posts[p];
                    if !post.amount.is_null() && post.must_balance() {
                        if post.amount.has_annotation() {
                            top_post = Some(p);
                        } else if top_post.is_none() {
                            top_post = Some(p);
                        }
                    }
                    if post.cost.is_some() && !post.has(POST_COST_CALCULATED) {
                        saw_cost = true;
                        break;
                    }
                }
                let top_fixated = match top_post {
                    Some(tp) => match j.posts[tp].amount.annotation() {
                        Some(a) => a.price.is_some() && a.has(A_PRICE_FIXATED),
                        None => false,
                    },
                    None => false,
                };
                if !saw_cost && top_post.is_some() && !top_fixated {
                    let tp = top_post.unwrap();
                    let bal = bal.clone();
                    let mut x_amt = bal.amounts[0].clone();
                    let mut y_amt = bal.amounts[1].clone();
                    // map order is by commodity pointer in original; use insertion order
                    if !x_amt.is_realzero() && !y_amt.is_realzero() {
                        if x_amt.comm != j.posts[tp].amount.comm {
                            std::mem::swap(&mut x_amt, &mut y_amt);
                        }
                        if comm_has(comm_referent(x_amt.comm), C_PRIMARY) && !comm_has(comm_referent(y_amt.comm), C_PRIMARY) {
                            std::mem::swap(&mut x_amt, &mut y_amt);
                        }
                        let x_lot = x_amt.annotation().map_or(false, |a| a.price.is_some());
                        let y_lot = y_amt.annotation().map_or(false, |a| a.price.is_some());
                        let same_base = comm_referent(x_amt.comm) == comm_referent(y_amt.comm);
                        if !(same_base && x_lot && !y_lot) {
                            let comm = x_amt.comm;
                            let mut per_unit = y_amt.clone();
                            per_unit.div(&x_amt)?;
                            let per_unit_cost = per_unit.abs().unrounded();
                            let mut bal_v = balance.clone();
                            for &p in &j.xacts[x].posts.clone() {
                                let amt = j.posts[p].amount.reduced();
                                if j.posts[p].must_balance() && amt.comm == comm {
                                    bal_v.sub(&Value::Amount(amt.clone()))?;
                                    let mut c = per_unit_cost.clone();
                                    c.mul(&amt)?;
                                    j.posts[p].cost = Some(c.clone());
                                    j.posts[p].flags |= POST_COST_CALCULATED;
                                    bal_v.add(&Value::Amount(c))?;
                                }
                            }
                            balance = bal_v;
                        }
                    }
                }
            }
        }
    }

    // fixated lot price -> cost
    let balance_is_multi = matches!(&balance, Value::Balance(b) if b.amounts.len() >= 2);
    if null_post.is_none() && balance_is_multi {
        let mut recompute = false;
        for &p in &j.xacts[x].posts.clone() {
            let post = &j.posts[p];
            if post.cost.is_none() && !post.amount.is_null() && post.must_balance() {
                if let Some(ann) = post.amount.annotation() {
                    if ann.price.is_some() && ann.has(A_PRICE_FIXATED) {
                        let mut c = (**ann.price.as_ref().unwrap()).clone();
                        c.in_place_unround();
                        if ann.has(A_PRICE_NOT_PER_UNIT) {
                            if post.amount.sign() < 0 {
                                c.in_place_negate();
                            }
                        } else {
                            let cc = c.comm;
                            let amt = post.amount.clone();
                            c.mul(&amt)?;
                            c.comm = cc;
                        }
                        let pm = &mut j.posts[p];
                        pm.cost = Some(c);
                        pm.flags |= POST_COST_CALCULATED | POST_COST_FIXATED;
                        recompute = true;
                    }
                }
            }
        }
        if recompute {
            balance = Value::Void;
            for &p in &j.xacts[x].posts.clone() {
                let post = &j.posts[p];
                if !post.must_balance() || post.has(POST_VIRTUAL) {
                    continue;
                }
                let a = match &post.cost {
                    Some(c) => c.clone(),
                    None => post.amount.clone(),
                };
                if !a.is_null() {
                    let v = if a.keep_precision() { a.rounded().reduced() } else { a.reduced() };
                    add_or_set(&mut balance, &Value::Amount(v))?;
                }
            }
        }
    }

    // costs -> exchange
    let copy: Vec<usize> = j.xacts[x].posts.clone();
    for &p in &copy {
        if j.posts[p].cost.is_none() {
            continue;
        }
        if j.posts[p].amount.comm == j.posts[p].cost.as_ref().unwrap().comm {
            return err("A posting's cost must be of a different commodity than its amount");
        }
        let mut lot_date: Option<Date> = None;
        if j.posts[p].has(POST_AMOUNT_USER_DATE) {
            if let Some(a) = j.posts[p].amount.annotation() {
                lot_date = a.date;
            }
        }
        let pdate = j.post_date(p);
        let cost = j.posts[p].cost.clone().unwrap();
        let amount = j.posts[p].amount.clone();
        let add_pr = !j.posts[p].has(POST_COST_VIRTUAL);
        let breakdown = exchange(&amount, &cost, false, add_pr, Some(pdate as i64 * 86400), lot_date)?;
        let amt_ann = amount.annotation();
        if amt_ann.as_ref().map_or(false, |a| a.price.is_some()) {
            if breakdown.basis_cost.comm == breakdown.final_cost.comm {
                let mut gain_loss = breakdown.basis_cost.clone();
                gain_loss.sub(&breakdown.final_cost)?;
                if !gain_loss.is_zero() {
                    if gain_loss.has_commodity() {
                        gain_loss.in_place_roundto((comm_prec(gain_loss.comm) + amount.precision()) as i32);
                    }
                    gain_loss.in_place_round();
                    if j.posts[p].must_balance() {
                        add_or_set(&mut balance, &Value::Amount(gain_loss.reduced()))?;
                    }
                    let c = j.posts[p].cost.as_mut().unwrap();
                    c.add(&gain_loss)?;
                }
            } else if cost.has_annotation() {
                let cost_ann = cost.annotation().unwrap();
                if let Some(pr) = &cost_ann.price {
                    let from_cost = breakdown.basis_cost.clone();
                    if from_cost.comm == pr.comm {
                        let mut to_cost = (**pr).clone();
                        to_cost.mul(&cost)?;
                        let mut gain_loss = from_cost.clone();
                        gain_loss.sub(&to_cost)?;
                        if gain_loss.has_commodity() {
                            gain_loss.in_place_roundto((comm_prec(gain_loss.comm) + amount.precision()) as i32);
                        }
                        gain_loss.in_place_round();
                        if !gain_loss.is_zero() && j.posts[p].must_balance() {
                            add_or_set(&mut balance, &Value::Amount(gain_loss.reduced()))?;
                        }
                        let mut nc = to_cost.clone();
                        nc.add(&gain_loss)?;
                        j.posts[p].cost = Some(nc);
                    }
                }
            } else if j.posts[p].has(POST_COST_CALCULATED) && !j.posts[p].has(POST_COST_VIRTUAL) && !amt_ann.as_ref().map_or(false, |a| a.has(A_PRICE_FIXATED)) {
                if let Some(a) = &amt_ann {
                    if let Some(pr) = &a.price {
                        exchange_prices(amount.comm, pr, pdate as i64 * 86400);
                    }
                }
            }
        } else {
            let mut na = breakdown.amount.clone();
            if let Some(ba) = breakdown.amount.annotation() {
                let mut d = Annotation::default();
                d.price = ba.price.clone();
                d.date = ba.date;
                d.tag = if let Some(oa) = &amt_ann { oa.tag.clone() } else { ba.tag.clone() };
                d.value_expr = ba.value_expr.clone();
                na = breakdown.amount.clone();
                na.annotate(&d);
            }
            j.posts[p].amount = na;
            j.posts[p].flags &= !POST_AMOUNT_USER_ANNOTATED;
        }
        if j.posts[p].has(POST_COST_FIXATED) {
            let a = j.posts[p].amount.clone();
            if let Some(ann) = a.annotation() {
                if ann.price.is_some() {
                    let mut na = ann.clone();
                    na.flags |= A_PRICE_FIXATED;
                    let mut aa = a.clone();
                    aa.annotate(&na);
                    j.posts[p].amount = aa;
                }
            }
        }
    }

    // balancing posts
    for (np, is_virt) in [(null_post, false), (virtual_null_post, true)] {
        if let Some(np) = np {
            let bal = if is_virt { virtual_balance.clone() } else { balance.clone() };
            let amounts: Vec<Amount> = match &bal {
                Value::Balance(b) => b.sorted(),
                Value::Amount(a) => vec![a.clone()],
                Value::Int(i) => vec![Amount::from_i(*i)],
                Value::Void => vec![],
                other => {
                    if !other.is_realzero() {
                        return err("Transaction does not balance");
                    }
                    vec![]
                }
            };
            let mut first = true;
            for a in amounts {
                let mut neg = a.negated();
                if first {
                    set_cost_prec_if_needed(j, x, &mut neg);
                    j.posts[np].amount = neg;
                    j.posts[np].flags |= POST_CALCULATED;
                    first = false;
                } else {
                    let mut p = Post::new(j.posts[np].account, neg.clone());
                    set_cost_prec_if_needed(j, x, &mut p.amount);
                    // copy_details
                    p.note = j.posts[np].note.clone();
                    p.meta = j.posts[np].meta.clone();
                    p.state = j.posts[np].state;
                    p.date = j.posts[np].date;
                    p.aux_date = j.posts[np].aux_date;
                    p.payee = j.posts[np].payee.clone();
                    p.flags = j.posts[np].flags | ITEM_GENERATED | POST_CALCULATED;
                    p.xact = x;
                    p.pos = j.posts[np].pos.clone();
                    let id = j.posts.len();
                    j.posts.push(p);
                    j.xacts[x].posts.push(id);
                }
            }
            if is_virt {
                virtual_balance = Value::Void;
            } else {
                balance = Value::Void;
            }
        }
    }

    // precision tweaks for unbalanced
    let mut saved_prec: Vec<(CommId, u32)> = vec![];
    for &p in &j.xacts[x].posts.clone() {
        let post = &j.posts[p];
        if let Some(c) = &post.cost {
            if !post.has(POST_COST_CALCULATED) && c.has_commodity() && comm_prec(c.comm) == 0 && c.precision() > 0 {
                let cm = c.comm;
                if !saved_prec.iter().any(|s| s.0 == cm) {
                    saved_prec.push((cm, 0));
                    comm_set_prec(cm, c.precision());
                }
            }
        }
    }

    let restore = |sp: &Vec<(CommId, u32)>| {
        for (c, p) in sp {
            comm_set_prec(*c, *p);
        }
    };

    let unbalanced = |v: &Value| -> bool { !v.is_null() && !v.is_zero() };
    let mut skip_main_err = false;
    if unbalanced(&balance) {
        // rounding adjustment
        let mut rounding_adj = Value::Void;
        for &p in &j.xacts[x].posts.clone() {
            let post = &j.posts[p];
            if !post.must_balance() || post.has(POST_VIRTUAL) {
                continue;
            }
            let c = match &post.cost {
                Some(c) if c.keep_precision() => c,
                _ => continue,
            };
            if post.has(POST_COST_IN_FULL | POST_COST_CALCULATED) {
                continue;
            }
            let exact = c.rounded();
            let price_prec = exact.precision() as i64 - post.amount.precision() as i64;
            if price_prec > 0 && exact.precision() as i64 > price_prec {
                let mut r = exact.roundto(price_prec as i32);
                r.sub(&exact)?;
                add_or_set(&mut rounding_adj, &Value::Amount(r.reduced()))?;
            }
        }
        if !rounding_adj.is_null() {
            let mut test = balance.clone();
            test.add(&rounding_adj)?;
            if test.is_null() || test.is_zero() {
                skip_main_err = true;
            }
        }
        if !skip_main_err && j.checking == Check::Permissive {
            for &p in &j.xacts[x].posts.clone() {
                let post = &j.posts[p];
                if post.has(POST_CALCULATED) && post.assigned.is_some() && post.must_balance() && !post.has(POST_VIRTUAL) {
                    match &balance {
                        Value::Amount(a) => {
                            let a = a.clone();
                            j.posts[p].amount.sub(&a)?;
                        }
                        Value::Int(i) => {
                            j.posts[p].amount.sub(&Amount::from_i(*i))?;
                        }
                        _ => break,
                    }
                    balance = Value::Void;
                    skip_main_err = true;
                    break;
                }
            }
        }
        if !skip_main_err {
            restore(&saved_prec);
            add_error_context(&item_context(j, x, "While balancing transaction", ctx_pathname));
            add_error_context("Unbalanced remainder is:");
            add_error_context(&value_context(&balance));
            add_error_context("Amount to balance against:");
            add_error_context(&value_context(&magnitude(j, x)));
            return err("Transaction does not balance");
        }
    }
    restore(&saved_prec);
    if unbalanced(&virtual_balance) {
        add_error_context(&item_context(j, x, "While balancing transaction", ctx_pathname));
        add_error_context("Unbalanced remainder is:");
        add_error_context(&value_context(&virtual_balance));
        add_error_context("Amount to balance against:");
        add_error_context(&value_context(&magnitude(j, x)));
        return err("Transaction does not balance");
    }

    let mut all_null = true;
    let mut some_null = false;
    for &p in &j.xacts[x].posts.clone() {
        if !j.posts[p].amount.is_null() {
            all_null = false;
            j.posts[p].amount.in_place_reduce();
        } else {
            some_null = true;
        }
        if !j.posts[p].has(POST_DEFERRED) {
            let a = j.posts[p].account;
            j.accounts[a].posts.push(p);
        }
    }
    if all_null {
        return Ok(false);
    } else if some_null {
        return err("There cannot be null amounts after balancing a transaction");
    }
    Ok(true)
}

pub fn source_context(j: &Journal, path: &str, beg: usize, end: usize, prefix: &str) -> String {
    let len = end as i64 - beg as i64;
    if len == 0 || path.is_empty() {
        return "<no source context>".to_string();
    }
    let data = std::fs::read(path).unwrap_or_default();
    let _ = j;
    let b = beg.min(data.len());
    let mut e = end.min(data.len());
    let truncated = (e - b) > 4096;
    if truncated {
        e = b + 4096;
    }
    let content = String::from_utf8_lossy(&data[b..e]).to_string();
    let mut out = String::new();
    let mut first = true;
    for line in content.split(|c| c == '\r' || c == '\n') {
        if line.is_empty() {
            continue;
        }
        if first {
            first = false;
        } else {
            out.push('\n');
        }
        out.push_str(prefix);
        out.push_str(line);
    }
    if truncated {
        out.push('\n');
        out.push_str(prefix);
        out.push_str("...(context truncated)");
    }
    out
}

pub fn item_context(j: &Journal, x: usize, desc: &str, _p: &str) -> String {
    let pos = match &j.xacts[x].pos {
        None => return String::new(),
        Some(p) => p,
    };
    if pos.end_pos <= pos.beg_pos {
        return String::new();
    }
    if pos.path.is_empty() {
        return format!("{} from streamed input:", desc);
    }
    let mut out = format!("{} from \"{}\"", desc, pos.path);
    if pos.beg_line != pos.end_line {
        out.push_str(&format!(", lines {}-{}:\n", pos.beg_line, pos.end_line));
    } else {
        out.push_str(&format!(", line {}:\n", pos.beg_line));
    }
    out.push_str(&source_context(j, &pos.path, pos.beg_pos, pos.end_pos, "> "));
    out
}

// ---------- textual parser ----------

#[derive(Clone)]
enum Apply {
    Account(usize),
    Tag(String),
    Fixed(CommId, Amount),
    Year(Option<DateTime>, Option<i32>),
}

pub struct Settings {
    pub no_assertions: bool,
    pub strict_commodity: bool,
    pub explicit_flag: bool,
}

pub struct ParseState {
    pub errors: usize,
    pub count: usize,
    pub include_chain: Vec<String>,
    pub depth: usize,
}

struct File {
    path: String,
    pathrc: Rc<String>,
    data: Vec<u8>,
    off: usize,
    linenum: usize,
    line_beg: usize,
    curr_pos: usize,
    linebuf: String,
}

impl File {
    fn eof(&self) -> bool {
        self.off >= self.data.len()
    }
    fn read_line(&mut self) -> bool {
        self.line_beg = self.curr_pos;
        if self.off >= self.data.len() {
            return false;
        }
        let start = self.off;
        let mut e = start;
        while e < self.data.len() && self.data[e] != b'\n' {
            e += 1;
        }
        let has_nl = e < self.data.len();
        let mut line = self.data[start..e].to_vec();
        self.off = if has_nl { e + 1 } else { e };
        self.linenum += 1;
        self.curr_pos = self.line_beg + line.len() + if has_nl { 1 } else { 0 };
        if self.linenum == 1 && line.starts_with(&[0xEF, 0xBB, 0xBF]) {
            line.drain(0..3);
        }
        // trim trailing whitespace (ascii) then unicode whitespace
        loop {
            while let Some(&c) = line.last() {
                if is_space(c) {
                    line.pop();
                } else {
                    break;
                }
            }
            // unicode whitespace
            let s = &line;
            let n = s.len();
            let tail3 = |a: u8, b: u8, c: u8| n >= 3 && s[n - 3] == a && s[n - 2] == b && s[n - 1] == c;
            let tail2 = |a: u8, b: u8| n >= 2 && s[n - 2] == a && s[n - 1] == b;
            let mut cut = 0;
            if tail2(0xC2, 0x85) || tail2(0xC2, 0xA0) {
                cut = 2;
            } else if tail3(0xE1, 0x9A, 0x80) || tail3(0xE3, 0x80, 0x80) || tail3(0xE2, 0x80, 0xA8) || tail3(0xE2, 0x80, 0xA9) || tail3(0xE2, 0x80, 0xAF) || tail3(0xE2, 0x81, 0x9F) {
                cut = 3;
            } else if n >= 3 && s[n - 3] == 0xE2 && s[n - 2] == 0x80 && (0x80..=0x8A).contains(&s[n - 1]) {
                cut = 3;
            }
            if cut > 0 {
                let nl = line.len() - cut;
                line.truncate(nl);
            } else {
                break;
            }
        }
        self.linebuf = String::from_utf8_lossy(&line).to_string();
        true
    }
    fn peek_ws(&self) -> bool {
        self.off < self.data.len() && (self.data[self.off] == b' ' || self.data[self.off] == b'\t')
    }
    fn peek_indent(&self) -> usize {
        if self.off >= self.data.len() {
            return 0;
        }
        let mut i = self.off;
        while i < self.data.len() && (self.data[i] == b' ' || self.data[i] == b'\t') {
            i += 1;
        }
        i - self.off
    }
}

pub struct Parser<'a> {
    pub j: &'a mut Journal,
    pub st: &'a mut ParseState,
    pub set: &'a Settings,
    f: File,
    apply: Vec<Apply>,
    parents: Vec<String>,
    env: &'a dyn Env,
}

fn skip_ws_str(s: &str) -> &str {
    s.trim_start_matches(|c| c == ' ' || c == '\t')
}

fn next_element<'b>(buf: &'b str, variable: bool) -> (&'b str, Option<&'b str>) {
    let b = buf.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c != b' ' && c != b'\t' {
            i += 1;
            continue;
        }
        if !variable {
            return (&buf[..i], Some(skip_ws_str(&buf[i + 1..])));
        } else if c == b'\t' {
            return (&buf[..i], Some(skip_ws_str(&buf[i + 1..])));
        } else if i + 1 < b.len() && b[i + 1] == b' ' {
            return (&buf[..i], Some(skip_ws_str(&buf[i + 2..])));
        }
        i += 1;
    }
    (buf, None)
}

pub fn read_journal_file(j: &mut Journal, path: &str, st: &mut ParseState, set: &Settings, env: &dyn Env, master: usize, parents: Vec<String>) -> R<()> {
    let data: Vec<u8> = if path == "-" {
        let mut buf = vec![];
        use std::io::Read;
        let _ = std::io::stdin().read_to_end(&mut buf);
        buf
    } else {
        match std::fs::metadata(path) {
            Ok(m) if m.is_dir() => return err(format!("Could not read journal file {}", path)),
            _ => {}
        }
        match std::fs::read(path) {
            Ok(d) => d,
            Err(_) => return err(format!("Could not read journal file {}", path)),
        }
    };
    let disp = if path == "-" { String::new() } else { path.to_string() };
    let pathrc = Rc::new(disp.clone());
    j.paths.push(pathrc.clone());
    let f = File { path: disp, pathrc, data, off: 0, linenum: 0, line_beg: 0, curr_pos: 0, linebuf: String::new() };
    let mut p = Parser { j, st, set, f, apply: vec![Apply::Account(master)], parents, env };
    p.parse();
    Ok(())
}

impl<'a> Parser<'a> {
    fn top_account(&self) -> usize {
        for a in self.apply.iter().rev() {
            if let Apply::Account(x) = a {
                return *x;
            }
        }
        0
    }

    fn parse(&mut self) {
        let mut error_flag = false;
        while !self.f.eof() {
            if self.f.data[self.f.off] == b'^' {
                break;
            }
            let r = self.read_next_directive(&mut error_flag);
            if let Err(e) = r {
                error_flag = true;
                let current_context = error_context();
                for pth in self.parents.clone() {
                    add_error_context(&format!("In file included from {}", pth));
                }
                add_error_context(&format!("While parsing file {}", self.location()));
                let err_context = error_context();
                if !err_context.is_empty() {
                    eprintln!("{}", err_context);
                }
                if !current_context.is_empty() {
                    eprintln!("{}", current_context);
                }
                eprintln!("Error: {}", e.msg);
                self.st.errors += 1;
            }
        }
        // restore year directive/epoch from apply stack front handled by caller via apply
        for a in self.apply.iter().rev() {
            if let Apply::Year(ep, yd) = a {
                set_epoch(*ep);
                set_year_directive(*yd);
                break;
            }
        }
    }

    fn location(&self) -> String {
        format!("\"{}\", line {}:", self.f.path, self.f.linenum)
    }

    fn read_next_directive(&mut self, error_flag: &mut bool) -> R<()> {
        if !self.f.read_line() {
            return Ok(());
        }
        let line = self.f.linebuf.clone();
        if line.is_empty() {
            return Ok(());
        }
        let c0 = line.as_bytes()[0];
        if !is_space(c0) {
            *error_flag = false;
        }
        match c0 {
            b' ' | b'\t' => {
                if !*error_flag {
                    return err("Unexpected whitespace at beginning of line");
                }
            }
            b';' | b'#' | b'%' | b'*' | b'|' => {}
            b'-' => self.option_directive(&line)?,
            b'0'..=b'9' => self.xact_directive(&line)?,
            b'=' => self.automated_xact_directive(&line)?,
            b'~' => self.period_xact_directive(&line)?,
            _ => {
                let mut l: &str = &line;
                if c0 == b'@' || c0 == b'!' {
                    l = &line[1..];
                }
                let l = l.to_string();
                if !self.general_directive(&l)? {
                    let c = l.as_bytes().first().copied().unwrap_or(0);
                    match c {
                        b'A' => self.default_account_directive(&l[1..])?,
                        b'C' => self.price_conversion_directive(&l)?,
                        b'D' => self.default_commodity_directive(&l)?,
                        b'N' => self.nomarket_directive(&l)?,
                        b'P' => self.price_xact_directive(&l)?,
                        b'Y' => {
                            if l.len() == 1 {
                                return err(format!("Directive '{}' requires an argument", 'Y'));
                            }
                            self.apply_year_directive(&l[1..], false)?;
                        }
                        _ => return err(format!("Unrecognized source line '{}'", l)),
                    }
                }
            }
        }
        Ok(())
    }

    fn option_directive(&mut self, line: &str) -> R<()> {
        let b = line.as_bytes();
        if b[0] == b'-' && b.get(1) != Some(&b'-') {
            return err("Short options (e.g., -S) are not supported in configuration files. Please use long options (e.g., --sort) instead");
        }
        // options in journals are not supported by this port beyond erroring
        let name = &line[2..];
        let (nm, _) = next_element(name, false);
        let nm = nm.split('=').next().unwrap_or(nm);
        err(format!("Illegal option --{}", nm))
    }

    fn general_directive(&mut self, line: &str) -> R<bool> {
        let (p, arg) = next_element(line, false);
        let p_stripped = if p.starts_with('@') || p.starts_with('!') { &p[1..] } else { p };
        if arg.is_none() && !matches!(p_stripped, "comment" | "end" | "python" | "test") && !p_stripped.starts_with('Y') {
            return err(format!("Directive '{}' requires an argument", p_stripped));
        }
        let arg = arg.unwrap_or("");
        match p_stripped {
            "account" => {
                self.account_directive(arg)?;
                Ok(true)
            }
            "account-rewrite" => {
                let (pat, repl) = next_element(arg, true);
                let repl = repl.ok_or_else(|| mkerr("account-rewrite directive requires a pattern and a replacement"))?;
                self.j.account_rewrites.push((Mask::new(pat.trim())?, repl.trim().to_string()));
                Ok(true)
            }
            "alias" => {
                self.alias_directive(arg)?;
                Ok(true)
            }
            "apply" => {
                self.apply_directive(arg)?;
                Ok(true)
            }
            "assert" => {
                let e = Expr::parse(arg)?;
                if !eval_expr(&e, self.env)?.to_boolean()? {
                    return err(format!("Assertion failed: {}", arg));
                }
                Ok(true)
            }
            "bucket" => {
                self.default_account_directive(arg)?;
                Ok(true)
            }
            "check" => {
                let e = Expr::parse(arg)?;
                if !eval_expr(&e, self.env)?.to_boolean()? {
                    eprintln!("Warning: {} {}", self.location(), format!("Check failed: {}", arg));
                }
                Ok(true)
            }
            "comment" | "test" => {
                while !self.f.eof() {
                    if self.f.read_line() && !self.f.linebuf.is_empty() {
                        let b = &self.f.linebuf;
                        if b.starts_with("end comment") || b.starts_with("end test") {
                            break;
                        }
                    }
                }
                Ok(true)
            }
            "commodity" => {
                self.commodity_directive(arg)?;
                Ok(true)
            }
            "def" | "define" | "expr" | "eval" => {
                let e = Expr::parse(arg)?;
                eval_expr(&e, self.env)?;
                Ok(true)
            }
            "end" => {
                self.end_apply_directive(arg)?;
                Ok(true)
            }
            "include" => {
                self.include_directive(arg)?;
                Ok(true)
            }
            "import" => err("'import' directive seen, but Python support is missing"),
            "python" => err("'python' directive seen, but Python support is missing"),
            "payee" => {
                self.payee_directive(arg)?;
                Ok(true)
            }
            "payee-rewrite" => {
                let (pat, repl) = next_element(arg, true);
                let repl = repl.ok_or_else(|| mkerr("payee-rewrite directive requires a pattern and a replacement"))?;
                self.j.payee_rewrites.push((Mask::new(pat.trim())?, repl.trim().to_string()));
                Ok(true)
            }
            "tag" => {
                self.tag_directive(arg)?;
                Ok(true)
            }
            "value" => Ok(true),
            "year" => {
                self.apply_year_directive(arg, false)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn account_directive(&mut self, arg: &str) -> R<()> {
        let top = self.top_account();
        self.account_directive_body(arg, top, 0)
    }

    fn account_directive_body(&mut self, line: &str, parent: usize, outer_indent: usize) -> R<()> {
        let p = skip_ws_str(line);
        let acct = self.j.register_account(p, None, false, false, parent)?;
        self.j.accounts[acct].known = true;
        loop {
            let ni = self.f.peek_indent();
            if ni == 0 || ni <= outer_indent {
                break;
            }
            self.f.read_line();
            let l = self.f.linebuf.clone();
            let q = skip_ws_str(&l);
            if q.is_empty() {
                break;
            }
            let c = q.as_bytes()[0];
            if c == b';' || c == b'#' || c == b'*' || c == b'|' {
                let body = skip_ws_str(&q[1..]);
                let mut m = std::mem::take(&mut self.j.accounts[acct].meta);
                parse_metadata_tags(&mut m, body, true, self.env);
                self.j.accounts[acct].meta = m;
                continue;
            }
            let (keyword, b) = next_element(q, false);
            if b.is_none() && keyword != "default" {
                return err(format!("Account directive '{}' requires an argument", keyword));
            }
            let b = b.unwrap_or("");
            match keyword {
                "alias" => {
                    let alias = b.trim();
                    if alias == self.j.accounts[acct].fullname {
                        return err(format!("Illegal alias {}={}", alias, self.j.accounts[acct].fullname));
                    }
                    self.j.aliases.insert(alias.to_string(), acct);
                }
                "payee" => {
                    let m = Mask::new(b.trim())?;
                    self.j.payees_for_unknown.push((m, acct));
                }
                "value" => {}
                "default" => self.j.bucket = Some(acct),
                "account" => self.account_directive_body(b, acct, ni)?,
                "assert" | "check" | "eval" | "expr" => {}
                "note" => self.j.accounts[acct].note = Some(b.to_string()),
                _ => {}
            }
        }
        Ok(())
    }

    fn alias_directive(&mut self, line: &str) -> R<()> {
        if let Some(e) = line.find('=') {
            let name = line[..e].trim_end();
            let target = skip_ws_str(&line[e + 1..]);
            let top = self.top_account();
            let acct = match self.j.find_account_from(top, target, true)? {
                Some(a) => a,
                None => unreachable!(),
            };
            self.j.accounts[acct].known = true;
            let alias = name.trim();
            if alias == self.j.accounts[acct].fullname {
                return err(format!("Illegal alias {}={}", alias, self.j.accounts[acct].fullname));
            }
            self.j.aliases.insert(alias.to_string(), acct);
        }
        Ok(())
    }

    fn payee_directive(&mut self, line: &str) -> R<()> {
        let payee = self.j.register_payee(line);
        while self.f.peek_ws() {
            self.f.read_line();
            let l = self.f.linebuf.clone();
            let p = skip_ws_str(&l);
            if p.is_empty() {
                break;
            }
            let (keyword, b) = next_element(p, false);
            let b = match b {
                None => return err(format!("Payee directive '{}' requires an argument", keyword)),
                Some(b) => b,
            };
            if keyword == "alias" {
                self.j.payee_aliases.push((Mask::new(b.trim())?, payee.clone()));
            } else if keyword == "uuid" {
                self.j.payee_uuid.insert(b.trim().to_string(), payee.clone());
            }
        }
        Ok(())
    }

    fn commodity_directive(&mut self, line: &str) -> R<()> {
        let p = skip_ws_str(line);
        let mut cur = Cursor::new(p);
        let symbol = parse_symbol(&mut cur)?;
        let comm = comm_find_or_create(&symbol);
        self.j.register_commodity(comm, false)?;
        while self.f.peek_ws() {
            self.f.read_line();
            let l = self.f.linebuf.clone();
            let q = skip_ws_str(&l);
            if q.is_empty() {
                break;
            }
            let (keyword, b) = next_element(q, false);
            if b.is_none() && keyword != "nomarket" && keyword != "default" {
                return err(format!("Commodity directive '{}' requires an argument", keyword));
            }
            let b = b.unwrap_or("");
            match keyword {
                "alias" => {
                    let mut alias = b.trim().to_string();
                    if alias.len() > 2 && alias.starts_with('"') && alias.ends_with('"') {
                        alias = alias[1..alias.len() - 1].to_string();
                    }
                    with_pool(|p| {
                        p.by_symbol.insert(alias.clone(), comm);
                    });
                }
                "value" | "note" => {}
                "format" => {
                    let fmt = b.trim();
                    let mut cur = Cursor::new(fmt);
                    let amt = Amount::parse(&mut cur, PARSE_NO_REDUCE)?.ok_or_else(|| mkerr("No quantity specified for amount"))?;
                    let rest = cur.rest().trim();
                    if !rest.is_empty() {
                        let tok = rest.split_whitespace().next().unwrap_or("");
                        return err(format!("unexpected characters '{}' after commodity symbol in format directive", tok));
                    }
                    if amt.comm != comm {
                        return err(format!(
                            "commodity directive symbol {} and format directive symbol {} should be the same",
                            comm_symbol(comm),
                            comm_symbol(amt.comm)
                        ));
                    }
                    comm_set_prec(amt.comm, amt.precision());
                    comm_add_flags(amt.comm, CS_NO_MIGRATE);
                }
                "nomarket" => comm_add_flags(comm, C_NOMARKET),
                "default" => with_pool(|p| p.default_commodity = Some(comm)),
                _ => {}
            }
        }
        Ok(())
    }

    fn tag_directive(&mut self, line: &str) -> R<()> {
        let _ = line;
        while self.f.peek_ws() {
            self.f.read_line();
            if skip_ws_str(&self.f.linebuf.clone()).is_empty() {
                break;
            }
        }
        Ok(())
    }

    fn default_commodity_directive(&mut self, line: &str) -> R<()> {
        let mut cur = Cursor::new(skip_ws_str(&line[1..]));
        let amt = Amount::parse(&mut cur, PARSE_APPLY_STYLE_TO_BARE)?;
        if let Some(a) = amt {
            with_pool(|p| p.default_commodity = Some(a.comm));
            comm_add_flags(a.comm, C_KNOWN);
            comm_add_flags(a.comm, CS_NO_MIGRATE);
        }
        Ok(())
    }

    fn default_account_directive(&mut self, line: &str) -> R<()> {
        let top = self.top_account();
        let b = self.j.register_account(skip_ws_str(line), None, false, false, top)?;
        self.j.bucket = Some(b);
        self.j.accounts[b].known = true;
        Ok(())
    }

    fn price_conversion_directive(&mut self, line: &str) -> R<()> {
        if let Some(i) = line[1..].find('=') {
            let i = i + 1;
            let ls = &line[1..i];
            let ss = &line[i..];
            let _ = (ls, ss);
            let mut cur = Cursor::new(&line[1..i]);
            let larger = Amount::parse(&mut cur, PARSE_NO_REDUCE)?;
            let mut cur2 = Cursor::new(&line[i + 1..]);
            let smaller = Amount::parse(&mut cur2, PARSE_NO_REDUCE)?;
            if let (Some(l), Some(s)) = (larger, smaller) {
                if l.has_commodity() && s.has_commodity() {
                    let mut per = s.clone();
                    per.div(&l.number())?;
                    add_price(l.comm, 0, &per, true);
                }
            }
            Amount::parse_conversion(&line[1..i], &line[i + 1..])?;
        }
        Ok(())
    }

    fn nomarket_directive(&mut self, line: &str) -> R<()> {
        let p = skip_ws_str(&line[1..]);
        let mut cur = Cursor::new(p);
        let symbol = parse_symbol(&mut cur)?;
        let c = comm_find_or_create(&symbol);
        comm_add_flags(c, C_NOMARKET | C_KNOWN);
        Ok(())
    }

    fn price_xact_directive(&mut self, line: &str) -> R<()> {
        let l = skip_ws_str(&line[1..]);
        if parse_price_directive(l, false, false)?.is_none() {
            return err("Pricing entry failed to parse");
        }
        Ok(())
    }

    fn apply_directive(&mut self, line: &str) -> R<()> {
        let (keyword, b) = next_element(line, false);
        let b = match b {
            None => return err(format!("Directive 'apply {}' requires an argument", keyword)),
            Some(b) => b,
        };
        match keyword {
            "account" => {
                let top = self.top_account();
                let a = self.j.find_account_from(top, b, true)?.unwrap();
                self.apply.push(Apply::Account(a));
            }
            "tag" => {
                let mut tag = b.trim().to_string();
                if !tag.contains(':') {
                    tag = format!(":{}:", tag);
                }
                self.apply.push(Apply::Tag(tag));
            }
            "fixed" | "rate" => {
                match parse_price_directive(b.trim(), true, true)? {
                    Some((c, price)) => self.apply.push(Apply::Fixed(c, price)),
                    None => return err("Error in fixed directive"),
                }
            }
            "year" => self.apply_year_directive(b, true)?,
            _ => {}
        }
        Ok(())
    }

    fn end_apply_directive(&mut self, kind: &str) -> R<()> {
        let (_, b) = next_element(kind, false);
        let name = b.unwrap_or("");
        if self.apply.len() <= 1 {
            if name.is_empty() {
                return err("'end' or 'end apply' found, but no enclosing 'apply' directive");
            } else {
                return err(format!("'end apply {}' found, but no enclosing 'apply' directive", name));
            }
        }
        let label = match self.apply.last().unwrap() {
            Apply::Account(_) => "account",
            Apply::Tag(_) => "tag",
            Apply::Fixed(..) => "fixed",
            Apply::Year(..) => "year",
        };
        if !name.is_empty() && name != label {
            return err(format!("'end apply {}' directive does not match 'apply {}' directive", name, label));
        }
        if let Some(Apply::Year(ep, yd)) = self.apply.last() {
            set_epoch(*ep);
            set_year_directive(*yd);
        }
        self.apply.pop();
        Ok(())
    }

    fn apply_year_directive(&mut self, line: &str, use_stack: bool) -> R<()> {
        let arg = skip_ws_str(line);
        let year: u16 = match arg.parse() {
            Ok(y) => y,
            Err(_) => return err(format!("Argument '{}' not a valid year", arg)),
        };
        if use_stack {
            self.apply.push(Apply::Year(epoch(), year_directive()));
        }
        set_year_directive(Some(year as i32));
        if epoch().is_none() {
            set_epoch(Some(mk(year as i32, 12, 31) as i64 * 86400));
        }
        Ok(())
    }

    fn include_directive(&mut self, line: &str) -> R<()> {
        if self.parents.len() > 100 {
            return err("Maximum include depth exceeded (100)");
        }
        let mut l = line.to_string();
        if l.len() >= 2 && (l.starts_with('"') || l.starts_with('\'')) && l.ends_with(l.chars().next().unwrap()) {
            l = l[1..l.len() - 1].to_string();
        }
        let filename: String = if l.starts_with('/') || l.starts_with('\\') || l.starts_with('~') {
            l.clone()
        } else {
            let parent = std::path::Path::new(&self.f.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            if parent.is_empty() {
                l.clone()
            } else {
                format!("{}/{}", parent, l)
            }
        };
        let mut matched: Vec<String> = vec![];
        glob_expand(&filename, &mut matched);
        let mut found = false;
        for m in matched {
            if m == self.f.path {
                continue;
            }
            let save_epoch = epoch();
            let save_year = year_directive();
            let master = self.top_account();
            let mut parents = self.parents.clone();
            parents.push(self.location());
            let r = read_journal_file(self.j, &m, self.st, self.set, self.env, master, parents);
            set_epoch(save_epoch);
            set_year_directive(save_year);
            r?;
            found = true;
        }
        if !found {
            return err(format!("File to include was not found: {}", filename));
        }
        Ok(())
    }

    fn automated_xact_directive(&mut self, line: &str) -> R<()> {
        let q = skip_ws_str(&line[1..]);
        if q.starts_with('=') {
            let r = q.trim_start_matches('=');
            let r = skip_ws_str(r);
            if r.is_empty() || r.starts_with(';') {
                return err("Lines beginning with '=' are automated transactions, not dividers; for a comment or divider line, use ';' instead");
            }
        }
        let words: Vec<String> = q.split_whitespace().map(|w| w.to_string()).collect();
        let pred = if words.first().map(|w| w.to_lowercase()) == Some("expr".to_string()) {
            let r = skip_ws_str(&q[4..]);
            format!("({})", r)
        } else {
            match crate::report::build_pred(&words)? {
                Some(p) => p,
                None => return err("Expected predicate after '='"),
            }
        };
        // dummy transaction for parse_post context
        let xid = self.j.xacts.len();
        self.j.xacts.push(Xact { date: 0, aux_date: None, state: State::Uncleared, code: None, payee: String::new(), note: None, meta: Meta::default(), posts: vec![], pos: None });
        let mut posts: Vec<Post> = vec![];
        let mut res: R<()> = Ok(());
        while self.f.peek_ws() {
            self.f.read_line();
            let l = self.f.linebuf.clone();
            let p = skip_ws_str(&l);
            if p.is_empty() {
                break;
            }
            if p.starts_with(';') {
                continue;
            }
            match self.parse_post(p, xid) {
                Ok(np) => posts.push(np),
                Err(e) => {
                    res = Err(e);
                    break;
                }
            }
        }
        self.j.xacts.truncate(xid);
        res?;
        self.j.auto_xacts.push(AutoXact { pred, posts });
        Ok(())
    }

    fn extend_xact(&mut self, xid: usize) -> R<()> {
        for ai in 0..self.j.auto_xacts.len() {
            let initial: Vec<usize> = self.j.xacts[xid].posts.clone();
            let pred = Expr::parse(&self.j.auto_xacts[ai].pred)?;
            for ip in initial {
                if self.j.posts[ip].has(ITEM_GENERATED) && !self.j.posts[ip].has(POST_CALCULATED) && !self.j.auto_xacts[ai].posts.is_empty() {
                    continue;
                }
                let m = crate::report::post_passes(self.j, &pred, ip)?;
                if !m {
                    continue;
                }
                for tp in self.j.auto_xacts[ai].posts.clone() {
                    let mut amt = tp.amount.clone();
                    if amt.is_null() {
                        return err("Automated transaction's posting has no amount");
                    }
                    if !amt.has_commodity() {
                        let mut a = self.j.posts[ip].amount.clone();
                        a.mul(&amt)?;
                        amt = a;
                    }
                    let mut np = Post::new(tp.account, amt);
                    np.flags = (tp.flags & (POST_VIRTUAL | POST_MUST_BALANCE)) | ITEM_GENERATED;
                    np.state = tp.state;
                    np.note = tp.note.clone();
                    np.meta = tp.meta.clone();
                    np.date = tp.date.or(self.j.posts[ip].date);
                    np.aux_date = tp.aux_date.or(self.j.posts[ip].aux_date);
                    np.cost = tp.cost.clone();
                    np.xact = xid;
                    let id = self.j.posts.len();
                    self.j.posts.push(np);
                    self.j.xacts[xid].posts.push(id);
                    self.j.accounts[tp.account].posts.push(id);
                }
            }
        }
        Ok(())
    }

    fn period_xact_directive(&mut self, _line: &str) -> R<()> {
        while self.f.peek_ws() {
            self.f.read_line();
            if skip_ws_str(&self.f.linebuf.clone()).is_empty() {
                break;
            }
        }
        Ok(())
    }

    fn xact_directive(&mut self, line: &str) -> R<()> {
        let xid = self.j.xacts.len();
        let post_mark = self.j.posts.len();
        let beg_line = self.f.linenum;
        let beg_pos = self.f.line_beg;
        let seq = self.j.seq;
        self.j.seq += 1;
        self.j.xacts.push(Xact {
            date: 0,
            aux_date: None,
            state: State::Uncleared,
            code: None,
            payee: String::new(),
            note: None,
            meta: Meta::default(),
            posts: vec![],
            pos: Some(Pos { path: self.f.pathrc.clone(), beg_line, end_line: beg_line, beg_pos, end_pos: self.f.curr_pos, seq }),
        });
        let mut reveal = true;
        let r = self.parse_xact(line, xid, &mut reveal);
        match r {
            Ok(()) => {
                let ok = {
                    let path = self.f.path.clone();
                    finalize_xact(self.j, xid, &path)
                };
                match ok {
                    Ok(true) => {
                        self.st.count += 1;
                        self.extend_xact(xid)
                    }
                    Ok(false) => {
                        self.j.xacts.truncate(xid);
                        self.j.posts.truncate(post_mark);
                        Ok(())
                    }
                    Err(e) => {
                        self.j.xacts.truncate(xid);
                        self.j.posts.truncate(post_mark);
                        Err(e)
                    }
                }
            }
            Err(e) => {
                if reveal {
                    add_error_context("While parsing transaction:");
                    let (beg, end) = (beg_pos, self.f.curr_pos);
                    let path = self.f.path.clone();
                    add_error_context(&source_context(self.j, &path, beg, end, "> "));
                }
                self.j.xacts.truncate(xid);
                self.j.posts.truncate(post_mark);
                Err(e)
            }
        }
    }

    fn parse_xact(&mut self, line: &str, xid: usize, reveal: &mut bool) -> R<()> {
        let (mut datefield, mut next) = next_element(line, false);
        let mut aux: Option<Date> = None;
        let df_owned;
        if let Some(i) = datefield.find('=') {
            aux = Some(parse_date(&datefield[i + 1..])?);
            df_owned = datefield[..i].to_string();
            datefield = &df_owned;
        }
        let date = parse_date(datefield)?;
        self.j.xacts[xid].date = date;
        self.j.xacts[xid].aux_date = aux;
        let mut state = State::Uncleared;
        if let Some(n) = next {
            match n.as_bytes().first() {
                Some(b'*') => {
                    state = State::Cleared;
                    next = Some(skip_ws_str(&n[1..]));
                }
                Some(b'!') => {
                    state = State::Pending;
                    next = Some(skip_ws_str(&n[1..]));
                }
                _ => {}
            }
        }
        let mut code: Option<String> = None;
        if let Some(n) = next {
            if n.starts_with('(') {
                let rest = &n[1..];
                match rest.find(')') {
                    Some(i) => {
                        code = Some(rest[..i].to_string());
                        next = Some(skip_ws_str(&rest[i + 1..]));
                    }
                    None => next = Some(rest),
                }
            }
        }
        if let Some(n) = next {
            if state == State::Uncleared {
                match n.as_bytes().first() {
                    Some(b'*') => {
                        state = State::Cleared;
                        next = Some(skip_ws_str(&n[1..]));
                    }
                    Some(b'!') => {
                        state = State::Pending;
                        next = Some(skip_ws_str(&n[1..]));
                    }
                    _ => {}
                }
            }
        }
        self.j.xacts[xid].state = state;
        self.j.xacts[xid].code = code;
        let mut note_text: Option<String> = None;
        let payee: String;
        match next {
            Some(n) if !n.is_empty() => {
                let b = n.as_bytes();
                let mut spaces = 0;
                let mut tabs = 0;
                let mut i = 0;
                let mut payee_end = b.len();
                while i < b.len() {
                    if b[i] == b' ' {
                        spaces += 1;
                    } else if b[i] == b'\t' {
                        tabs += 1;
                    } else if b[i] == b';' && (tabs > 0 || spaces > 1) {
                        let mut q = i as isize - 1;
                        while q > 0 && is_space(b[q as usize]) {
                            q -= 1;
                        }
                        if q >= 0 {
                            payee_end = (q + 1) as usize;
                        }
                        note_text = Some(n[i + 1..].to_string());
                        break;
                    } else {
                        spaces = 0;
                        tabs = 0;
                    }
                    i += 1;
                }
                payee = self.j.validate_payee(&n[..payee_end])?;
            }
            _ => payee = "<Unspecified payee>".to_string(),
        }
        self.j.xacts[xid].payee = payee;
        if let Some(nt) = note_text {
            self.xact_append_note(xid, &nt, false);
        }
        let mut last_post: Option<usize> = None;
        while self.f.peek_ws() {
            self.f.read_line();
            let l = self.f.linebuf.clone();
            let p = skip_ws_str(&l);
            if p.is_empty() {
                break;
            }
            let remlen = p.len();
            if p.starts_with(';') {
                let txt = &p[1..];
                match last_post {
                    Some(lp) => {
                        let mut m = std::mem::take(&mut self.j.posts[lp].meta);
                        let note = &mut self.j.posts[lp].note;
                        append_note(note, &mut m, txt, true, self.env);
                        self.j.posts[lp].meta = m;
                        self.j.posts[lp].flags |= ITEM_NOTE_ON_NEXT_LINE;
                        let d = parse_tag_dates(txt);
                        if let Some(dd) = d.0 {
                            self.j.posts[lp].date = Some(dd);
                        }
                        if let Some(dd) = d.1 {
                            self.j.posts[lp].aux_date = Some(dd);
                        }
                    }
                    None => {
                        self.xact_append_note(xid, txt, true);
                    }
                }
                if let Some(pos) = &mut self.j.xacts[xid].pos {
                    pos.end_line += 1;
                }
            } else if (remlen > 7 && p.starts_with("assert") && is_space(p.as_bytes()[6])) || (remlen > 6 && p.starts_with("check") && is_space(p.as_bytes()[5])) || (remlen > 5 && p.starts_with("expr") && is_space(p.as_bytes()[4])) {
                // transaction-level assertions are evaluated without item scope here
                let c = p.as_bytes()[0];
                let skip = if c == b'a' { 6 } else if c == b'c' { 5 } else { 4 };
                let ex = skip_ws_str(&p[skip..]);
                let e = Expr::parse(ex)?;
                let v = eval_expr(&e, self.env)?;
                if c != b'e' && !v.to_boolean()? {
                    if c == b'a' {
                        return err(format!("Transaction assertion failed: {}", ex));
                    } else {
                        eprintln!("Warning: {} Transaction check failed: {}", self.location(), ex);
                    }
                }
            } else {
                *reveal = false;
                if last_post.is_none() {
                    if let Some(Some(u)) = self.j.xacts[xid].meta.get("UUID") {
                        if let Some(pay) = self.j.payee_uuid.get(&u.to_string_val()) {
                            self.j.xacts[xid].payee = pay.clone();
                        }
                    }
                }
                let np = self.parse_post(p, xid)?;
                *reveal = true;
                let id = self.j.posts.len();
                self.j.posts.push(np);
                self.j.xacts[xid].posts.push(id);
                last_post = Some(id);
                *reveal = true;
            }
        }
        let curr = self.f.curr_pos;
        let linenum = self.f.linenum;
        if let Some(pos) = &mut self.j.xacts[xid].pos {
            pos.end_pos = curr;
            pos.end_line = linenum;
        }
        // apply tags
        let tags: Vec<String> = self.apply.iter().filter_map(|a| if let Apply::Tag(t) = a { Some(t.clone()) } else { None }).collect();
        for t in tags {
            let mut m = std::mem::take(&mut self.j.xacts[xid].meta);
            parse_metadata_tags(&mut m, &t, false, self.env);
            self.j.xacts[xid].meta = m;
        }
        Ok(())
    }

    fn xact_append_note(&mut self, xid: usize, txt: &str, overwrite: bool) {
        let mut m = std::mem::take(&mut self.j.xacts[xid].meta);
        append_note(&mut self.j.xacts[xid].note, &mut m, txt, overwrite, self.env);
        self.j.xacts[xid].meta = m;
        let d = parse_tag_dates(txt);
        if let Some(dd) = d.0 {
            self.j.xacts[xid].date = dd;
        }
        if let Some(dd) = d.1 {
            self.j.xacts[xid].aux_date = Some(dd);
        }
    }

    fn compute_balance_diff(&self, amt: &Amount, post: &Post, xid: usize, strip: bool) -> Balance {
        let mut real_only = false;
        if !post.has(POST_VIRTUAL) {
            for &p in &self.j.accounts[post.account].posts {
                if !self.j.posts[p].has(POST_VIRTUAL) {
                    real_only = true;
                    break;
                }
            }
        }
        let mut total = Value::Void;
        let cutoff = match post.date {
            Some(d) => d,
            None => self.j.xacts[xid].date,
        };
        let use_file_order = self.j.check_in_file_order;
        if use_file_order {
            for &p in &self.j.accounts[post.account].posts {
                let pp = &self.j.posts[p];
                if real_only && pp.has(POST_VIRTUAL) {
                    continue;
                }
                if !pp.amount.is_null() {
                    let _ = add_or_set(&mut total, &Value::Amount(pp.amount.clone()));
                }
            }
        } else {
            let mut seen: Vec<usize> = vec![];
            for &p in &self.j.accounts[post.account].posts {
                if seen.contains(&p) {
                    continue;
                }
                seen.push(p);
                let pp = &self.j.posts[p];
                if real_only && pp.has(POST_VIRTUAL) {
                    continue;
                }
                if !pp.amount.is_null() && self.j.post_date(p) <= cutoff {
                    let _ = add_or_set(&mut total, &Value::Amount(pp.amount.clone()));
                }
            }
        }
        if strip {
            total = total.strip_annotations(&KeepDetails::default());
        }
        let mut diff = Balance::from_amount(amt);
        match &total {
            Value::Amount(a) => {
                let _ = diff.sub_amount(&a.reduced());
            }
            Value::Balance(b) => {
                let _ = diff.sub_balance(b);
            }
            _ => {}
        }
        for &p in &self.j.xacts[xid].posts {
            let pp = &self.j.posts[p];
            if pp.account == post.account && !pp.amount.is_null() && (!real_only || !pp.has(POST_VIRTUAL)) {
                let pa = if strip { pp.amount.strip_annotations(&KeepDetails::default()) } else { pp.amount.clone() };
                let _ = diff.sub_amount(&pa);
            }
        }
        diff
    }

    fn parse_post(&mut self, line: &str, xid: usize) -> R<Post> {
        let buf = line.to_string();
        let mut beg: usize = 0;
        let len = line.len();
        let r = self.parse_post_inner(line, xid, &mut beg);
        match r {
            Ok(p) => Ok(p),
            Err(e) => {
                add_error_context("While parsing posting:");
                add_error_context(&crate::expr::line_context(&buf, beg, len));
                Err(e)
            }
        }
    }

    fn parse_post_inner(&mut self, line: &str, xid: usize, beg: &mut usize) -> R<Post> {
        let mut post = Post::new(0, Amount::null());
        post.xact = xid;
        let seq = self.j.seq;
        self.j.seq += 1;
        post.pos = Some(Pos { path: self.f.pathrc.clone(), beg_line: self.f.linenum, end_line: self.f.linenum, beg_pos: self.f.line_beg, end_pos: self.f.curr_pos, seq });
        let mut p = skip_ws_str(line);
        match p.as_bytes().first() {
            Some(b'*') => {
                post.state = State::Cleared;
                p = skip_ws_str(&p[1..]);
            }
            Some(b'!') => {
                post.state = State::Pending;
                p = skip_ws_str(&p[1..]);
            }
            _ => {}
        }
        let xstate = self.j.xacts[xid].state;
        if xstate != State::Uncleared && post.state == State::Uncleared {
            post.state = xstate;
        }
        if p.is_empty() || p.starts_with(';') {
            return err("Posting has no account");
        }
        let (acct_part, next) = next_element(p, true);
        let mut name: &str = acct_part.trim_end();
        let nb = name.as_bytes();
        if (nb.first() == Some(&b'[') && nb.last() == Some(&b']')) || (nb.first() == Some(&b'(') && nb.last() == Some(&b')')) {
            post.flags |= POST_VIRTUAL;
            if nb[0] == b'[' {
                post.flags |= POST_MUST_BALANCE;
            }
            name = &name[1..name.len() - 1];
        } else if nb.first() == Some(&b'<') && nb.last() == Some(&b'>') {
            post.flags |= POST_DEFERRED;
            name = &name[1..name.len() - 1];
        }
        let top = self.top_account();
        let payee_for_unknown = self.j.xacts[xid].payee.clone();
        post.account = self.j.register_account(name, Some(&payee_for_unknown), false, true, top)?;
        let line_off = |s: &str| -> usize { s.as_ptr() as usize - line.as_ptr() as usize };
        let mut next: Option<&str> = next;
        if let Some(n) = next {
            if !n.is_empty() && !n.starts_with(';') && !n.starts_with('=') {
                *beg = line_off(n);
                let mut cur = Cursor::new(n);
                if !n.starts_with('(') {
                    match Amount::parse(&mut cur, PARSE_NO_REDUCE)? {
                        Some(a) => post.amount = a,
                        None => return err("No quantity specified for amount"),
                    }
                } else {
                    let rest = &n[..];
                    let (val, used) = self.parse_amount_expr(rest, PARSE_NO_REDUCE)?;
                    post.amount = val;
                    cur.pos = used;
                }
                if !post.amount.is_null() && post.amount.has_commodity() {
                    if post.amount.has_annotation() {
                        post.flags |= POST_AMOUNT_USER_ANNOTATED;
                        if post.amount.annotation().map_or(false, |a| a.date.is_some()) {
                            post.flags |= POST_AMOUNT_USER_DATE;
                        }
                    }
                    if comm_has(post.amount.comm, CS_NO_MIGRATE) && post.amount.precision() > comm_prec(post.amount.comm) {
                        let style = if self.j.commodity_checking != Check::Normal { self.j.commodity_checking } else { self.j.checking };
                        let msg = format!(
                            "Amount for commodity '{}' has {} decimal places but declared format only shows {}",
                            comm_symbol(post.amount.comm),
                            post.amount.precision(),
                            comm_prec(post.amount.comm)
                        );
                        if style == Check::Warning {
                            eprintln!("Warning: {} {}", self.location(), msg);
                        } else if style == Check::Error {
                            return err(msg);
                        }
                    }
                    self.j.register_commodity(post.amount.comm, true)?;
                    if !post.amount.has_annotation() {
                        for a in self.apply.iter() {
                            if let Apply::Fixed(c, price) = a {
                                if *c == post.amount.comm {
                                    let mut ann = Annotation::default();
                                    ann.price = Some(Box::new(price.clone()));
                                    ann.flags |= A_PRICE_FIXATED;
                                    post.amount.annotate(&ann);
                                    break;
                                }
                            }
                        }
                    }
                }
                // after amount
                if cur.eof() {
                    next = None;
                } else {
                    let rest = skip_ws_str(&n[cur.pos..]);
                    next = Some(rest);
                    let rb = rest.as_bytes();
                    if rb.first() == Some(&b'@') || (rb.first() == Some(&b'(') && rb.get(1) == Some(&b'@')) {
                        let mut idx = 0;
                        if rb[0] == b'(' {
                            post.flags |= POST_COST_VIRTUAL;
                            idx = 1;
                        }
                        idx += 1; // skip '@'
                        let mut per_unit = true;
                        if rb.get(idx) == Some(&b'@') {
                            per_unit = false;
                            post.flags |= POST_COST_IN_FULL;
                            idx += 1;
                        }
                        if post.has(POST_COST_VIRTUAL) && rb.get(idx) == Some(&b')') {
                            idx += 1;
                        }
                        let pstr = skip_ws_str(&rest[idx..]);
                        if !pstr.is_empty() {
                            let mut fixed_cost = false;
                            let mut ps = pstr;
                            if ps.starts_with('=') {
                                ps = &ps[1..];
                                fixed_cost = true;
                                if ps.is_empty() {
                                    return err("Posting is missing a cost amount");
                                }
                            }
                            *beg = line_off(ps);
                            let mut cc = Cursor::new(ps);
                            let mut cost: Amount;
                            if !ps.starts_with('(') {
                                match Amount::parse(&mut cc, PARSE_NO_MIGRATE)? {
                                    Some(a) => cost = a,
                                    None => return err("No quantity specified for amount"),
                                }
                            } else {
                                let (v, used) = self.parse_amount_expr(ps, PARSE_NO_MIGRATE)?;
                                cost = v;
                                cc.pos = used;
                            }
                            if cost.sign() < 0 {
                                return err("A posting's cost may not be negative");
                            }
                            cost.in_place_unround();
                            if per_unit {
                                let cc2 = cost.comm;
                                cost.mul(&post.amount)?;
                                cost.comm = cc2;
                            } else if post.amount.sign() < 0 {
                                cost.in_place_negate();
                            }
                            if fixed_cost {
                                post.flags |= POST_COST_FIXATED;
                            }
                            post.given_cost = Some(cost.clone());
                            post.cost = Some(cost);
                            if cc.eof() {
                                next = None;
                            } else {
                                next = Some(skip_ws_str(&ps[cc.pos..]));
                            }
                        } else {
                            return err("Expected a cost amount");
                        }
                    }
                }
            }
        }
        // balance assignment / assertion
        if let Some(n) = next {
            if n.starts_with('=') {
                let after = &n[1..];
                *beg = line_off(after);
                let ps = skip_ws_str(after);
                if !ps.is_empty() {
                    *beg = line_off(ps);
                    let mut cc = Cursor::new(ps);
                    let assigned: Amount;
                    if !ps.starts_with('(') {
                        match Amount::parse(&mut cc, 0)? {
                            Some(a) => assigned = a,
                            None => return err("No quantity specified for amount"),
                        }
                    } else {
                        let (v, used) = self.parse_amount_expr(ps, PARSE_NO_MIGRATE)?;
                        assigned = v;
                        cc.pos = used;
                    }
                    if assigned.is_null() {
                        if post.amount.is_null() {
                            return err("Balance assignment must evaluate to a constant");
                        } else {
                            return err("Balance assertion must evaluate to a constant");
                        }
                    }
                    let amt = assigned.clone();
                    post.assigned = Some(assigned);
                    let strip = !amt.has_annotation();
                    let is_uuid_dup = false;
                    if !is_uuid_dup {
                        let mut diff = self.compute_balance_diff(&amt, &post, xid, strip);
                        if amt.has_commodity() {
                            match diff.commodity_amount(Some(amt.comm))? {
                                None => {
                                    let mut z = amt.clone();
                                    z.sub(&amt)?;
                                    diff = Balance::from_amount(&z);
                                }
                                Some(w) => diff = Balance::from_amount(&w),
                            }
                        }
                        if post.amount.is_null() {
                            if !diff.is_zero() {
                                if strip {
                                    let ann_diff = self.compute_balance_diff(&amt, &post, xid, false);
                                    match balance_to_amount(&ann_diff) {
                                        Ok(a) => post.amount = a,
                                        Err(_) => post.amount = balance_to_amount(&diff)?,
                                    }
                                } else {
                                    match balance_to_amount(&diff) {
                                        Ok(a) => post.amount = a,
                                        Err(_) => post.amount = balance_to_amount(&diff.strip_annotations(&KeepDetails::default()))?,
                                    }
                                }
                            } else {
                                let mut z = amt.clone();
                                z.sub(&amt)?;
                                post.amount = z;
                            }
                            post.flags |= POST_CALCULATED;
                        } else {
                            let post_amt = if strip { post.amount.reduced().strip_annotations(&KeepDetails::default()) } else { post.amount.reduced() };
                            diff.sub_amount(&post_amt)?;
                            if !self.set.no_assertions && !diff.is_zero() {
                                let mut t = diff.negated();
                                t.add_amount(&amt)?;
                                let tot = if strip { t.strip_annotations(&KeepDetails::default()) } else { t };
                                return err(format!("Balance assertion off by {} (expected to see {})", diff.to_display(), tot.to_display()));
                            }
                        }
                    }
                    if cc.eof() {
                        next = None;
                    } else {
                        next = Some(skip_ws_str(&ps[cc.pos..]));
                    }
                } else {
                    return err("Expected an balance assignment/assertion amount");
                }
            }
        }
        if let Some(n) = next {
            if n.starts_with(';') {
                let txt = &n[1..];
                append_note(&mut post.note, &mut post.meta, txt, true, self.env);
                let d = parse_tag_dates(txt);
                if let Some(dd) = d.0 {
                    post.date = Some(dd);
                }
                if let Some(dd) = d.1 {
                    post.aux_date = Some(dd);
                }
                next = None;
            }
        }
        if let Some(n) = next {
            if !n.is_empty() {
                let c = n.chars().next().unwrap();
                return err(format!("Unexpected char '{}' (Note: inline math requires parentheses)", c));
            }
        }
        // payee from tag
        if let Some(Some(v)) = post.meta.get("Payee") {
            let pp = v.to_string_val();
            if !pp.is_empty() {
                post.payee = Some(self.j.validate_payee(&pp)?);
            }
        }
        Ok(post)
    }

    fn parse_amount_expr(&mut self, s: &str, flags: u32) -> R<(Amount, usize)> {
        let fl = PFlags {
            op_context: false,
            single: true,
            partial: true,
            no_assign: true,
            no_migrate: flags & PARSE_NO_MIGRATE != 0,
            no_reduce: flags & PARSE_NO_REDUCE != 0,
        };
        let (e, used) = Expr::parse_prefix(s, fl)?;
        let v = eval_expr(&e, self.env)?;
        match v {
            Value::Int(i) => Ok((Amount::from_i(i), used)),
            Value::Amount(a) => Ok((a, used)),
            _ => err("Amount expressions must result in a simple amount"),
        }
    }
}

fn balance_to_amount(b: &Balance) -> R<Amount> {
    if b.amounts.len() == 1 {
        Ok(b.amounts[0].clone())
    } else if b.amounts.is_empty() {
        Ok(Amount::from_i(0))
    } else {
        err("Cannot convert a balance with multiple commodities to an amount")
    }
}

pub fn append_note(note: &mut Option<String>, meta: &mut Meta, p: &str, overwrite: bool, env: &dyn Env) {
    match note {
        Some(n) => {
            n.push('\n');
            n.push_str(p);
        }
        None => *note = Some(p.to_string()),
    }
    parse_metadata_tags(meta, p, overwrite, env);
}

/// Extract `[date]` / `[=aux]` from a note (item_t::parse_tags).
pub fn parse_tag_dates(p: &str) -> (Option<Date>, Option<Date>) {
    let d = p.trim_start_matches(|c| c == ' ' || c == '\t' || c == ';');
    if let Some(bi) = d.find('[') {
        let rest = &d[bi + 1..];
        let c1 = rest.as_bytes().first().copied();
        if (matches!(c1, Some(c) if c.is_ascii_digit()) || c1 == Some(b'=')) && !d[..bi].contains(':') {
            if let Some(ei) = d[bi..].find(']') {
                let inner = &d[bi + 1..bi + ei];
                if inner.len() < 256 {
                    let mut aux = None;
                    let mut dt = None;
                    let (main, auxs) = match inner.find('=') {
                        Some(i) => (&inner[..i], Some(&inner[i..])),
                        None => (inner, None),
                    };
                    if let Some(a) = auxs {
                        // original passes the string beginning at '='
                        aux = parse_date(&a[1..]).ok().or_else(|| parse_date(a).ok());
                    }
                    if !main.is_empty() {
                        dt = parse_date(main).ok();
                    }
                    return (dt, aux);
                }
            }
        }
    }
    (None, None)
}

pub fn parse_metadata_tags(meta: &mut Meta, p: &str, overwrite: bool, env: &dyn Env) {
    let p = p.trim_start_matches(|c| c == ' ' || c == '\t' || c == ';');
    if !p.contains(':') {
        return;
    }
    let s = p;
    let b = s.as_bytes();
    let mut pos = 0usize;
    let mut first = true;
    while pos < b.len() {
        while pos < b.len() && (b[pos] == b' ' || b[pos] == b'\t') {
            pos += 1;
        }
        if pos >= b.len() {
            break;
        }
        let mut end = pos;
        while end < b.len() && b[end] != b' ' && b[end] != b'\t' {
            end += 1;
        }
        let token = &s[pos..end];
        if token.len() < 2 {
            pos = end;
            continue;
        }
        let tb = token.as_bytes();
        if tb[0] == b':' && tb[tb.len() - 1] == b':' {
            let inner = &token[1..token.len() - 1];
            for name in inner.split(':') {
                if !name.is_empty() {
                    meta.set(name, None, overwrite);
                }
            }
        } else if first && tb[tb.len() - 1] == b':' {
            let mut index = 1;
            let mut by_value = false;
            if tb[tb.len() - 2] == b':' {
                by_value = true;
                index = 2;
            }
            let tag = &token[..token.len() - index];
            let field = s[end..].trim();
            if by_value {
                let v = Expr::parse(field).and_then(|e| eval_expr(&e, env)).unwrap_or(Value::Void);
                meta.set(tag, Some(v), overwrite);
            } else {
                meta.set(tag, Some(Value::Str(field.to_string())), overwrite);
            }
            break;
        }
        first = false;
        pos = end;
    }
}

// ---- price directive ----

pub fn parse_price_directive(line: &str, do_not_add: bool, no_date: bool) -> R<Option<(CommId, Amount)>> {
    let (date_field, rest) = next_element(line, false);
    let time_field = match rest {
        None => return Ok(None),
        Some(t) => t,
    };
    let symbol_and_price: &str;
    let mut symbol = String::new();
    let datetime: DateTime;
    if !no_date && time_field.as_bytes().first().map_or(false, |c| c.is_ascii_digit()) {
        let (tf, sp) = next_element(time_field, false);
        symbol_and_price = match sp {
            None => return Ok(None),
            Some(s) => s,
        };
        datetime = parse_datetime(&format!("{} {}", date_field, tf))?;
    } else if !no_date && date_field.as_bytes().first().map_or(false, |c| c.is_ascii_digit()) {
        symbol_and_price = time_field;
        datetime = parse_date(date_field)? as i64 * 86400;
    } else {
        symbol = date_field.to_string();
        symbol_and_price = time_field;
        datetime = current_time();
    }
    let mut after_symbol = symbol_and_price;
    if symbol.is_empty() {
        let mut cur = Cursor::new(symbol_and_price);
        symbol = parse_symbol(&mut cur)?;
        after_symbol = cur.rest();
    }
    let price_ptr = skip_ws_str(after_symbol);
    let mut cur = Cursor::new(price_ptr);
    let price = match Amount::parse(&mut cur, PARSE_NO_MIGRATE)? {
        Some(a) => a,
        None => return err("No quantity specified for amount"),
    };
    if price.has_commodity() {
        let pc = price.comm;
        if comm_prec(pc) == 0 && !comm_has(pc, C_KNOWN) && !comm_has(pc, CS_NO_MIGRATE) {
            comm_set_prec(pc, price.precision());
            comm_add_flags(pc, C_PRECISION_FROM_PRICE);
        }
    }
    let commodity = comm_find_or_create(&symbol);
    if price.has_commodity() && comm_referent(commodity) == comm_referent(price.comm) {
        return err(format!("A price directive may not use the same commodity for both source and price: {}", symbol));
    }
    if !do_not_add {
        add_price(commodity, datetime, &price, true);
    }
    comm_add_flags(commodity, C_KNOWN);
    Ok(Some((commodity, price)))
}

fn glob_expand(pattern: &str, out: &mut Vec<String>) {
    let comps: Vec<&str> = pattern.split('/').collect();
    let (base, start): (String, usize) = if pattern.starts_with('/') { ("/".to_string(), 1) } else { (".".to_string(), 0) };
    let comps: Vec<&str> = comps[start..].iter().copied().filter(|c| !c.is_empty()).collect();
    fn rec(base: &str, comps: &[&str], idx: usize, out: &mut Vec<String>, prefix: &str) {
        if idx == comps.len() {
            return;
        }
        let comp = comps[idx];
        let has_glob = comp.contains('*') || comp.contains('?') || comp.contains('[');
        let is_last = idx + 1 == comps.len();
        let entries: Vec<String> = if has_glob {
            let mut v: Vec<String> = match std::fs::read_dir(base) {
                Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect(),
                Err(_) => return,
            };
            v.sort();
            let mut pat = String::from("^");
            for ch in comp.chars() {
                match ch {
                    '*' => pat.push_str(".*"),
                    '?' => pat.push('.'),
                    '.' => pat.push_str("\\."),
                    c => pat.push(c),
                }
            }
            pat.push('$');
            match Regex::new(&pat, false) {
                Ok(re) => v.into_iter().filter(|n| re.is_match(n)).collect(),
                Err(_) => vec![],
            }
        } else {
            vec![comp.to_string()]
        };
        for name in entries {
            let full = if base == "." && prefix.is_empty() { name.clone() } else if base == "/" { format!("/{}", name) } else { format!("{}/{}", base, name) };
            let path = std::path::Path::new(&full);
            if is_last {
                if path.is_file() {
                    out.push(full);
                }
            } else if path.is_dir() {
                rec(&full, comps, idx + 1, out, "x");
            }
        }
    }
    rec(&base, &comps, 0, out, "");
}
