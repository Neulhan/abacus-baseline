// Balance and register reports.
use crate::amount::*;
use crate::expr::*;
use crate::journal::*;
use crate::period::Interval;
use crate::report::*;
use crate::times::*;
use crate::util::*;
use crate::value::*;
use std::collections::BTreeMap;

pub fn chars_len(s: &str) -> usize {
    s.chars().count()
}

fn extract(s: &str, from: usize, n: usize) -> String {
    s.chars().skip(from).take(n).collect()
}

pub fn truncate(s: &str, width: usize, abbrev: usize) -> String {
    let len = chars_len(s);
    if width == 0 || len <= width {
        return s.to_string();
    }
    if width < 3 {
        return extract(s, 0, width);
    }
    let style = if abbrev > 0 && !handled("truncate") { 3 } else { match optval("truncate").as_str() { "leading" => 0, "middle" => 1, _ => 2 } };
    match style {
        0 => format!("..{}", extract(s, len - (width - 2), width - 2)),
        1 => {
            let a = (width - 2) / 2;
            let b = (width - 2) / 2 + (width - 2) % 2;
            format!("{}..{}", extract(s, 0, a), extract(s, len - b, b))
        }
        3 => {
            let parts: Vec<String> = s.split(':').map(|x| x.to_string()).collect();
            let mut lens: Vec<usize> = parts.iter().map(|p| chars_len(p)).collect();
            let mut overflow = len - width;
            let mut iteration = 1usize;
            let len_minus_last = len - *lens.last().unwrap();
            while overflow > 0 {
                let start = overflow;
                let mut counter = lens.len();
                for (idx, l) in lens.iter_mut().enumerate() {
                    counter -= 1;
                    if counter == 0 || overflow == 0 {
                        break;
                    }
                    let mut adjust: usize = if overflow == 1 {
                        1
                    } else {
                        ((overflow as f64) * (((*l + counter * 3) as f64 * iteration as f64) / (len_minus_last as f64 - counter as f64))).ceil() as usize
                    };
                    if adjust == 0 {
                        adjust = 1;
                    } else if adjust > overflow {
                        adjust = overflow;
                    }
                    let slack = *l - (*l).min(abbrev);
                    if adjust > slack {
                        adjust = slack;
                    }
                    if adjust > 0 {
                        let pc: Vec<char> = parts[idx].chars().collect();
                        while adjust < *l && *l >= adjust + 1 && pc.get(*l - adjust - 1).map_or(false, |c| c.is_whitespace()) {
                            adjust += 1;
                        }
                        *l -= adjust;
                        if adjust > overflow {
                            overflow = 0;
                        } else {
                            overflow -= adjust;
                        }
                    }
                }
                if overflow == start {
                    break;
                }
                iteration += 1;
            }
            let mut result = String::new();
            for (i, p) in parts.iter().enumerate() {
                if i + 1 == parts.len() {
                    result.push_str(p);
                    break;
                }
                if chars_len(p) > lens[i] {
                    result.push_str(&extract(p, 0, lens[i]));
                } else {
                    result.push_str(p);
                }
                result.push(':');
            }
            if overflow > 0 {
                let rl = chars_len(&result);
                format!("..{}", extract(&result, rl - (width - 2), width - 2))
            } else {
                result
            }
        }
        _ => format!("{}..", extract(s, 0, width - 2)),
    }
}

pub fn just(s: &str, w: usize, right: bool) -> String {
    let l = str_width(s);
    if l >= w {
        return s.to_string();
    }
    let pad = " ".repeat(w - l);
    if right { format!("{}{}", pad, s) } else { format!("{}{}", s, pad) }
}

pub struct Cols {
    pub date: i64,
    pub payee: i64,
    pub account: i64,
    pub amount: i64,
    pub total: i64,
    pub meta: i64,
    pub prepend: i64,
}

pub fn opt_int(k: &str) -> R<Option<i64>> {
    if handled(k) {
        let v = optval(k);
        match v.trim().parse::<i64>() {
            Ok(n) => Ok(Some(n)),
            Err(_) => err(format!("bad lexical cast: source type value could not be interpreted as target")),
        }
    } else {
        Ok(None)
    }
}

pub fn compute_cols() -> R<Cols> {
    let mut cols: i64 = if handled("columns") {
        optval("columns").trim().parse().map_err(|_| mkerr("bad lexical cast: source type value could not be interpreted as target"))?
    } else if let Ok(c) = std::env::var("COLUMNS") {
        c.trim().parse().map_err(|_| mkerr("bad lexical cast: source type value could not be interpreted as target"))?
    } else {
        80
    };
    let mut meta_width: i64 = -1;
    if !handled("prepend_format") && handled("meta") {
        let m = optval("meta");
        if !handled("meta_width") {
            if let Some(i) = m.find(':') {
                set_opt("meta_width", Some(&m[i + 1..]), true)?;
                set_opt("meta", Some(&m[..i]), true)?;
            }
        }
        if handled("meta_width") {
            meta_width = optval("meta_width").trim().parse().unwrap_or(0);
        }
    }
    if meta_width > 0 {
        cols -= meta_width;
    }
    let date_default = format_date_for_report(today()).chars().count() as i64;
    let mut c = Cols { date: date_default, payee: 0, account: 0, amount: 0, total: 0, meta: 0, prepend: 0 };
    if cols > 0 {
        let date_width = opt_int("date_width")?.unwrap_or(date_default);
        let mut payee_width = match opt_int("payee_width")? {
            Some(v) => v,
            None => {
                if handled("period") { date_width + 3 } else { (cols as f64 * 0.263157) as i64 }
            }
        };
        let mut account_width = opt_int("account_width")?.unwrap_or((cols as f64 * 0.302631) as i64);
        let amount_width = opt_int("amount_width")?.unwrap_or((cols as f64 * 0.157894) as i64);
        let total_width = opt_int("total_width")?.unwrap_or(amount_width);
        if !handled("date_width") && !handled("payee_width") && !handled("account_width") && !handled("amount_width") && !handled("total_width") {
            let mut total = 4 + date_width + payee_width + account_width + amount_width + total_width + if handled("dc") { 1 + amount_width } else { 0 };
            while total > cols && account_width > 5 && payee_width > 5 {
                if total > cols {
                    account_width -= 1;
                    total -= 1;
                    if total > cols {
                        account_width -= 1;
                        total -= 1;
                    }
                }
                if total > cols {
                    payee_width -= 1;
                    total -= 1;
                }
            }
        }
        c = Cols { date: date_width, payee: payee_width, account: account_width, amount: amount_width, total: total_width, meta: if meta_width > 0 { meta_width } else { 0 }, prepend: opt_int("prepend_width")?.unwrap_or(0) };
        let _ = &mut payee_width;
    }
    Ok(c)
}

pub fn format_date_for_report(d: Date) -> String {
    if handled("date_format") {
        strftime(&optval("date_format"), d, 0)
    } else {
        format_date_printed(d)
    }
}

// ---------- values ----------

pub fn market_value(v: &Value, moment: DateTime, target: Option<CommId>) -> R<Value> {
    match v {
        Value::Amount(a) => Ok(match a.value(moment, target) {
            Some(x) => Value::Amount(x),
            None => v.clone(),
        }),
        Value::Balance(b) => {
            let mut res = Value::Void;
            for a in &b.amounts {
                let x = match a.value(moment, target) {
                    Some(x) => x,
                    None => a.clone(),
                };
                add_or_set(&mut res, &Value::Amount(x))?;
            }
            res.simplify();
            Ok(res)
        }
        _ => Ok(v.clone()),
    }
}

fn exchange_target() -> Option<CommId> {
    if handled("exchange") {
        let s = optval("exchange");
        let sym = s.split('=').next().unwrap_or("").to_string();
        let sym = sym.trim().to_string();
        if sym.is_empty() { None } else { Some(comm_find_or_create(&sym)) }
    } else {
        None
    }
}

fn now_moment() -> DateTime {
    epoch().unwrap_or_else(current_time)
}

fn keep() -> KeepDetails {
    KeepDetails::default()
}

fn display_value(v: &Value) -> Value {
    let t = v.strip_annotations(&keep());
    match &t {
        Value::Amount(a) if !(handled("base") || handled("exchange")) => Value::Amount(a.unreduced()),
        Value::Balance(b) if !(handled("base") || handled("exchange")) => {
            let mut nb = Balance::new();
            for a in &b.amounts {
                let _ = nb.add_amount(&a.unreduced());
            }
            Value::Balance(nb)
        }
        _ => t,
    }
}

pub fn print_val(v: &Value, first: i32, latter: i32) -> String {
    let mut flags = PRINT_ELIDE_QUOTES | PRINT_RIGHT_JUSTIFY;
    if handled("empty") {
        flags |= PRINT_SHOW_ZEROS;
    }
    v.print(first, latter, flags)
}

fn post_amount(p: &Post) -> Value {
    if p.amount.is_null() {
        Value::Int(0)
    } else {
        Value::Amount(p.amount.clone())
    }
}

/// Base (amount_) value of a post.
fn post_value(j: &Journal, pid: usize) -> R<Value> {
    let p = &j.posts[pid];
    let mut v = if handled("basis") {
        let c = p.cost.clone().unwrap_or_else(|| p.amount.clone());
        Value::Amount(c.rounded())
    } else if handled("price") {
        post_amount(p)
    } else {
        post_amount(p)
    };
    if handled("historical") {
        let moment = j.post_date(pid) as i64 * 86400;
        v = market_value(&v, moment, exchange_target())?;
    }
    if handled("quantity") {
        v = post_amount(p);
    }
    Ok(v)
}

fn val_add(a: &mut Value, b: &Value) -> R<()> {
    if a.is_null() {
        *a = b.clone();
        Ok(())
    } else {
        a.add(b)
    }
}

// ---------- balance ----------

struct AData {
    amount: Value,
    total: Value,
    visited: bool,
    comms: Vec<CommId>,
    to_display: bool,
    displayed: bool,
}

struct AEnv<'a> {
    j: &'a Journal,
    id: usize,
    d: &'a [AData],
}

impl<'a> Env for AEnv<'a> {
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let d = &self.d[self.id];
        match name {
            "amount" | "display_amount" => Ok(Some(if d.amount.is_null() { Value::Int(0) } else { d.amount.clone() })),
            "total" | "display_total" => Ok(Some(if d.total.is_null() { Value::Int(0) } else { d.total.clone() })),
            "count" => Ok(Some(Value::Int(self.j.accounts[self.id].posts.len() as i64))),
            _ => AccountEnv { j: self.j, acct: self.id }.call(name, args),
        }
    }
}

fn total_of(j: &Journal, d: &mut Vec<AData>, id: usize) -> R<()> {
    let kids: Vec<usize> = j.accounts[id].children.values().copied().collect();
    let mut t = d[id].amount.clone();
    for k in kids {
        total_of(j, d, k)?;
        let kt = d[k].total.clone();
        if !kt.is_null() {
            val_add(&mut t, &kt)?;
        }
    }
    d[id].total = t;
    Ok(())
}

fn disp_total(v: &Value, acct_posts_known: bool) -> R<Value> {
    let _ = acct_posts_known;
    let mut v = if v.is_null() { Value::Int(0) } else { v.clone() };
    if handled("market") || handled("exchange") {
        v = market_value(&v, now_moment(), exchange_target())?;
    }
    if handled("invert") {
        v = v.negated()?;
    }
    Ok(v)
}

fn mark_accounts(
    j: &Journal,
    d: &mut Vec<AData>,
    id: usize,
    flat: bool,
    disp: &Option<Expr>,
) -> R<(usize, usize)> {
    let mut visited = 0;
    let mut to_display = 0;
    let kids: Vec<usize> = j.accounts[id].children.values().copied().collect();
    for k in kids {
        let (v, t) = mark_accounts(j, d, k, flat, disp)?;
        visited += v;
        to_display += t;
    }
    let a = &j.accounts[id];
    let known_empty = handled("empty") && a.known && {
        if handled("limit") {
            let lim = predicate(&optval("limit"))?;
            eval_expr(&lim, &AEnv { j, id, d })?.to_boolean()?
        } else {
            true
        }
    };
    if a.parent.is_some() && (d[id].visited || (!flat && visited > 0) || (flat && visited > 0 && to_display == 0) || known_empty) {
        let dt = disp_total(&d[id].total, true)?;
        let nz = !display_value(&dt).is_zero();
        let dp_ok = match disp {
            Some(e) => eval_expr(e, &AEnv { j, id, d })?.to_boolean()?,
            None => true,
        };
        if (!flat && to_display > 1)
            || (!flat && to_display == 1 && !a.posts.is_empty())
            || ((flat || to_display != 1 || d[id].visited) && (handled("empty") || nz) && dp_ok)
        {
            d[id].to_display = true;
            to_display = 1;
        }
        visited = 1;
    }
    Ok((visited, to_display))
}

fn children_to_display(j: &Journal, d: &[AData], id: usize) -> usize {
    j.accounts[id].children.values().filter(|&&k| d[k].to_display).count()
}

fn partial_name(j: &Journal, d: &[AData], id: usize, flat: bool) -> String {
    let mut p = j.accounts[id].name.clone();
    let mut cur = j.accounts[id].parent;
    while let Some(a) = cur {
        if j.accounts[a].parent.is_none() {
            break;
        }
        if !flat {
            let c = children_to_display(j, d, a);
            if c > 1 || d[a].to_display {
                break;
            }
        }
        p = format!("{}:{}", j.accounts[a].name, p);
        cur = j.accounts[a].parent;
    }
    p
}

fn depth_spacer(j: &Journal, d: &[AData], id: usize) -> String {
    let mut depth = 0;
    let mut cur = j.accounts[id].parent;
    while let Some(a) = cur {
        if j.accounts[a].parent.is_none() {
            break;
        }
        let c = children_to_display(j, d, a);
        if c > 1 || d[a].to_display {
            depth += 1;
        }
        cur = j.accounts[a].parent;
    }
    "  ".repeat(depth)
}

pub fn sort_value_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a, b) {
        (Value::Void, Value::Void) => Equal,
        (Value::Void, _) => Less,
        (_, Value::Void) => Greater,
        (Value::Amount(x), Value::Amount(y)) => {
            if x.comm == y.comm || !x.has_commodity() || !y.has_commodity() {
                x.cmp_val(y)
            } else {
                compare_by_commodity(x, y)
            }
        }
        (Value::Int(x), Value::Amount(y)) => Amount::from_i(*x).cmp_val(y),
        (Value::Amount(x), Value::Int(y)) => x.cmp_val(&Amount::from_i(*y)),
        (Value::Balance(_), _) | (_, Value::Balance(_)) => {
            match (a.to_amount().ok(), b.to_amount().ok()) {
                (Some(x), Some(y)) => sort_value_cmp(&Value::Amount(x), &Value::Amount(y)),
                _ => Equal,
            }
        }
        _ => sort_cmp_values(a, b),
    }
}

pub fn eval_sort_keys(e: &Expr, env: &dyn Env) -> R<Vec<(Value, bool)>> {
    fn walk(n: &NodeP, env: &dyn Env, out: &mut Vec<(Value, bool)>) -> R<()> {
        if n.kind == Kind::Cons {
            let mut cur = Some(n.clone());
            while let Some(c) = cur {
                if c.kind == Kind::Cons {
                    walk(c.left.as_ref().unwrap(), env, out)?;
                    cur = c.right.clone();
                } else {
                    walk(&c, env, out)?;
                    break;
                }
            }
            return Ok(());
        }
        let (node, inv) = if n.kind == Kind::Neg { (n.left.as_ref().unwrap().clone(), true) } else { (n.clone(), false) };
        out.push((eval(&node, env)?, inv));
        Ok(())
    }
    let mut out = vec![];
    if let Some(r) = &e.root {
        walk(r, env, &mut out)?;
    }
    Ok(out)
}

pub fn sort_keys_less(a: &[(Value, bool)], b: &[(Value, bool)]) -> bool {
    use std::cmp::Ordering::*;
    for (x, y) in a.iter().zip(b.iter()) {
        let o = sort_value_cmp(&x.0, &y.0);
        if o == Equal {
            continue;
        }
        return if x.1 { o == Greater } else { o == Less };
    }
    false
}

pub fn stable_sort_by_keys<T: Clone>(items: &[T], keys: &[Vec<(Value, bool)>]) -> Vec<T> {
    let mut order: Vec<usize> = vec![];
    for i in 0..items.len() {
        let mut pos = order.len();
        while pos > 0 && sort_keys_less(&keys[i], &keys[order[pos - 1]]) {
            pos -= 1;
        }
        order.insert(pos, i);
    }
    order.into_iter().map(|i| items[i].clone()).collect()
}

fn sort_cmp_values(a: &Value, b: &Value) -> std::cmp::Ordering {
    match a.compare(b) {
        Ok(o) => o,
        Err(_) => std::cmp::Ordering::Equal,
    }
}

fn account_order(j: &Journal, d: &[AData], flat: bool, out: &mut Vec<usize>) -> R<()> {
    let sort = if handled("sort") { Some(Expr::parse(&optval("sort"))?) } else { None };
    fn keyed(j: &Journal, d: &[AData], ids: &mut Vec<usize>, e: &Expr) -> R<()> {
        struct Redir<'a>(AEnv<'a>);
        impl<'a> Env for Redir<'a> {
            fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
                if name == "amount" { self.0.call("total", args) } else { self.0.call(name, args) }
            }
        }
        let mut ks: Vec<Vec<(Value, bool)>> = vec![];
        for &i in ids.iter() {
            let redirect = d[i].amount.is_null() && !j.accounts[i].children.is_empty();
            let env = AEnv { j, id: i, d };
            let keys = if redirect { eval_sort_keys(e, &Redir(env))? } else { eval_sort_keys(e, &env)? };
            ks.push(keys);
        }
        let items: Vec<usize> = ids.clone();
        *ids = stable_sort_by_keys(&items, &ks);
        Ok(())
    }
    fn walk(j: &Journal, d: &[AData], id: usize, sort: &Option<Expr>, flat: bool, out: &mut Vec<usize>) -> R<()> {
        let mut kids: Vec<usize> = j.accounts[id].children.values().copied().collect();
        if let Some(e) = sort {
            keyed(j, d, &mut kids, e)?;
        }
        for k in kids {
            out.push(k);
            if !flat || sort.is_none() {
                walk(j, d, k, sort, flat, out)?;
            }
        }
        Ok(())
    }
    if flat && sort.is_some() {
        let mut all = vec![];
        fn collect(j: &Journal, id: usize, v: &mut Vec<usize>) {
            for &k in j.accounts[id].children.values() {
                v.push(k);
                collect(j, k, v);
            }
        }
        collect(j, 0, &mut all);
        keyed(j, d, &mut all, sort.as_ref().unwrap())?;
        out.extend(all);
    } else {
        walk(j, d, 0, &sort, flat, out)?;
    }
    Ok(())
}

pub fn cmd_balance(j: &Journal, out: &mut String) -> R<()> {
    let cols = compute_cols()?;
    let flat = handled("flat");
    let mut d: Vec<AData> = (0..j.accounts.len()).map(|_| AData { amount: Value::Void, total: Value::Void, visited: false, comms: vec![], to_display: false, displayed: false }).collect();
    let posts = if handled("budget") && !handled("unbudgeted") { vec![] } else { limited_posts(j)? };
    for p in posts {
        let v = post_value(j, p)?;
        let a = j.posts[p].account;
        d[a].visited = true;
        if !j.posts[p].amount.is_null() {
            let st = j.posts[p].amount.strip_annotations(&keep());
            if st.has_commodity() && !d[a].comms.contains(&st.comm) {
                d[a].comms.push(st.comm);
            }
        }
        val_add(&mut d[a].amount, &v)?;
    }
    total_of(j, &mut d, 0)?;
    // total expression option -T is an error handled elsewhere; display predicate
    let disp = if handled("display") { Some(predicate(&optval("display"))?) } else { None };
    mark_accounts(j, &mut d, 0, flat, &disp)?;
    let mut order = vec![];
    account_order(j, &d, flat, &mut order)?;
    let width = std::cmp::max(if handled("amount_width") { opt_int("amount_width")?.unwrap_or(0) } else { cols.amount }, 20) as i32;
    let custom = if handled("format") { Some(optval("format")) } else { None };
    let mut displayed = 0;
    let mut lines = String::new();
    // post_account semantic: parents first
    fn post_account(j: &Journal, d: &mut Vec<AData>, id: usize, flat: bool, order_out: &mut Vec<usize>) {
        if !flat {
            if let Some(p) = j.accounts[id].parent {
                post_account(j, d, p, flat, order_out);
            }
        }
        if d[id].to_display && !d[id].displayed {
            d[id].displayed = true;
            order_out.push(id);
        }
    }
    let mut shown = vec![];
    for id in order {
        post_account(j, &mut d, id, flat, &mut shown);
    }
    let prepend = if handled("prepend_format") { Some(optval("prepend_format")) } else { None };
    for id in shown {
        displayed += 1;
        let t = disp_total(&d[id].total, true)?;
        let t = scrub_acct(&display_value(&t), &d[id].comms)?;
        if let Some(p) = &prepend {
            lines.push_str(&just(p, cols.prepend as usize, false));
        }
        match &custom {
            Some(f) => {
                let env = AEnv { j, id, d: &d };
                lines.push_str(&crate::fmt::format_account_line(f, &env, j, id, &t, &d_names(j, &d, id, flat))?);
            }
            None => {
                let s = print_val(&t, width, width);
                lines.push_str(&s);
                lines.push_str("  ");
                if !flat {
                    lines.push_str(&depth_spacer(j, &d, id));
                }
                lines.push_str(&partial_name(j, &d, id, flat));
                lines.push('\n');
            }
        }
    }
    out.push_str(&lines);
    if displayed > 1 && !handled("no_total") && !handled("percent") {
        let t = disp_total(&d[0].total, true)?;
        let t = scrub_acct(&display_value(&t), &[])?;
        match &custom {
            Some(f) => {
                let env = AEnv { j, id: 0, d: &d };
                out.push_str(&crate::fmt::format_account_line(f, &env, j, 0, &t, &("".to_string(), "".to_string()))?);
            }
            None => {
                if let Some(p) = &prepend {
                    out.push_str(&just(p, cols.prepend as usize, false));
                } else if cols.prepend > 0 {
                    out.push_str(&" ".repeat(cols.prepend as usize));
                }
                out.push_str(&"-".repeat(width as usize));
                out.push('\n');
                if let Some(p) = &prepend {
                    out.push_str(&just(p, cols.prepend as usize, false));
                }
                out.push_str(&print_val(&t, width, width));
                out.push('\n');
            }
        }
    }
    Ok(())
}

fn scrub_acct(v: &Value, comms: &[CommId]) -> R<Value> {
    if !handled("empty") || handled("exchange") || handled("market") {
        return Ok(v.clone());
    }
    let mut bal = Balance::new();
    match v {
        Value::Balance(b) => bal = b.clone(),
        Value::Amount(a) => {
            if !a.is_null() {
                bal.add_amount(a)?;
            }
        }
        _ => {}
    }
    for &c in comms {
        if !bal.amounts.iter().any(|a| a.comm == c) {
            let mut z = Amount::from_i(0);
            z.comm = c;
            bal.amounts.push(z);
        }
    }
    if !bal.is_empty() && matches!(v, Value::Balance(_) | Value::Amount(_) | Value::Void | Value::Int(_)) {
        return Ok(Value::Balance(bal));
    }
    Ok(v.clone())
}

fn d_names(j: &Journal, d: &[AData], id: usize, flat: bool) -> (String, String) {
    (j.accounts[id].fullname.clone(), format!("{}{}", if flat { String::new() } else { depth_spacer(j, d, id) }, partial_name(j, d, id, flat)))
}

// ---------- register ----------

#[derive(Clone)]
struct RPost {
    post: Option<usize>,
    xkey: usize,
    date: Date,
    payee: String,
    account: String,
    acct_id: Option<usize>,
    amount: Value,
    total: Value,
    virt: bool,
    must_balance: bool,
    payee_changed: bool,
    depth: i64,
    generated: bool,
}

struct RowEnv<'a> {
    j: &'a Journal,
    r: &'a RPost,
}

impl<'a> Env for RowEnv<'a> {
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let r = self.r;
        let disp_acct = if r.virt {
            if r.must_balance { format!("[{}]", r.account) } else { format!("({})", r.account) }
        } else {
            r.account.clone()
        };
        let v = match name {
            "date" | "d" => Value::Date(r.date),
            "payee" => Value::Str(r.payee.clone()),
            "account" => Value::Str(r.account.clone()),
            "display_account" => Value::Str(disp_acct),
            "amount" | "display_amount" | "a" => r.amount.clone(),
            "total" | "display_total" | "t" => r.total.clone(),
            "depth" => Value::Int(r.depth),
            "post" => Value::Bool(true),
            "payee_changed" => Value::Bool(r.payee_changed),
            "scrub" => display_value(args.get(0).unwrap_or(&Value::Void)),
            "format_date" => Value::Str(match args.get(0) {
                Some(v) => {
                    let d = v.to_date()?;
                    match args.get(1) {
                        Some(f) => strftime(&f.to_string_val(), d, 0),
                        None => format_date_for_report(d),
                    }
                }
                None => String::new(),
            }),
            "quantity" => match args.get(0) {
                Some(Value::Amount(a)) => Value::Amount(a.number()),
                Some(v) => v.clone(),
                None => Value::Void,
            },
            _ => {
                if let Some(p) = r.post {
                    return PostEnv { j: self.j, post: p }.call(name, args);
                }
                return global_call(name, args);
            }
        };
        Ok(Some(v))
    }
}

fn row_text(r: &RPost, c: &Cols, first_line: bool, prev_payee_cols: bool) -> String {
    let _ = prev_payee_cols;
    let a_latter = (3 + c.meta + c.date + c.payee + c.account + c.amount + c.prepend) as i32;
    let t_latter = (4 + c.meta + c.date + c.payee + c.account + c.amount + c.total + c.prepend) as i32;
    let acct = if r.virt {
        if r.must_balance { format!("[{}]", r.account) } else { format!("({})", r.account) }
    } else {
        r.account.clone()
    };
    let mut s = String::new();
    if first_line {
        s.push_str(&just(&format_date_for_report(r.date), c.date as usize, false));
        s.push(' ');
        s.push_str(&just(&truncate(&r.payee, c.payee as usize, 0), c.payee as usize, false));
    } else {
        s.push_str(&just(" ", c.date as usize, false));
        s.push(' ');
        let p = if r.payee_changed { r.payee.clone() } else { " ".to_string() };
        s.push_str(&just(&truncate(&p, c.payee as usize, 0), c.payee as usize, false));
    }
    s.push(' ');
    let ab = if handled("abbrev_len") { optval("abbrev_len").trim().parse::<usize>().unwrap_or(2) } else { 2 };
    s.push_str(&just(&truncate(&acct, c.account as usize, ab), c.account as usize, false));
    s.push(' ');
    if handled("dc") {
        let (d, cr) = match &r.amount {
            Value::Amount(a) if a.sign() > 0 => (Value::Amount(a.clone()), Value::Int(0)),
            Value::Amount(a) if a.sign() < 0 => (Value::Int(0), Value::Amount(a.abs())),
            _ => (Value::Int(0), Value::Int(0)),
        };
        let lc = (4 + c.meta + c.date + c.payee + c.account + c.amount + c.amount + c.prepend) as i32;
        let lt = (5 + c.meta + c.date + c.payee + c.account + c.amount + c.amount + c.total + c.prepend) as i32;
        s.push_str(&print_val(&display_value(&d), c.amount as i32, a_latter));
        s.push(' ');
        s.push_str(&print_val(&display_value(&cr), c.amount as i32, lc));
        s.push(' ');
        s.push_str(&print_val(&display_value(&r.total), c.total as i32, lt));
        s.push('\n');
        return s;
    }
    let amt = display_value(&r.amount);
    s.push_str(&print_val(&amt, c.amount as i32, a_latter));
    s.push(' ');
    let tot = display_value(&r.total);
    s.push_str(&print_val(&tot, c.total as i32, t_latter));
    s.push('\n');
    s
}

pub fn cmd_register(j: &Journal, out: &mut String) -> R<()> {
    let c = compute_cols()?;
    let mut matched = limited_posts(j)?;
    let related_all = handled("related_all");
    if handled("related") {
        let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let m: std::collections::HashSet<usize> = matched.iter().copied().collect();
        let mut res = vec![];
        for &p in &matched {
            let x = j.posts[p].xact;
            for &rp in &j.xacts[x].posts {
                if !seen.contains(&rp) && (!m.contains(&rp) || related_all) {
                    seen.insert(rp);
                    res.push(rp);
                }
            }
        }
        matched = res;
    }
    let mk_row = |p: usize| -> R<RPost> {
        let post = &j.posts[p];
        Ok(RPost {
            post: Some(p),
            xkey: post.xact,
            date: j.post_date(p),
            payee: j.xacts[post.xact].payee.clone(),
            account: j.accounts[post.account].fullname.clone(),
            acct_id: Some(post.account),
            amount: post_value(j, p)?,
            total: Value::Void,
            virt: post.has(POST_VIRTUAL),
            must_balance: post.has(POST_MUST_BALANCE),
            payee_changed: j.post_payee(p) != j.xacts[post.xact].payee,
            depth: j.accounts[post.account].depth as i64,
            generated: post.has(ITEM_GENERATED),
        })
    };
    let mut rows: Vec<RPost> = vec![];
    // interval
    let mut interval: Option<Interval> = None;
    if handled("period") {
        let iv = Interval::parse(&optval("period"))?;
        if iv.duration.is_some() {
            interval = Some(iv);
        }
    }
    let sort_expr = if handled("sort") { Some(Expr::parse(&optval("sort"))?) } else { None };
    let mut sorted_posts = matched.clone();
    if let Some(e) = &sort_expr {
        let mut ks: Vec<Vec<(Value, bool)>> = vec![];
        for &p in &sorted_posts {
            let r = mk_row(p)?;
            ks.push(eval_sort_keys(e, &RowEnv { j, r: &r })?);
        }
        sorted_posts = stable_sort_by_keys(&sorted_posts, &ks);
    }
    if let Some(mut iv) = interval {
        let mut all = sorted_posts.clone();
        all.sort_by_key(|&p| j.post_date(p));
        if !all.is_empty() {
            let first = j.post_date(all[0]);
            let ok = match iv.begin()? {
                Some(b) => iv.find_period(b, handled("align_intervals"), true)?,
                None => false,
            };
            if !ok {
                iv.find_period(first, handled("align_intervals"), true)?;
            }
            let mut vals: BTreeMap<String, (Value, bool, bool, Option<usize>, String)> = BTreeMap::new();
            let mut comp: Vec<usize> = vec![];
            let mut xk = 1_000_000usize;
            let mut flush = |iv: &Interval, vals: &mut BTreeMap<String, (Value, bool, bool, Option<usize>, String)>, comp: &mut Vec<usize>, rows: &mut Vec<RPost>, xk: &mut usize| {
                if comp.is_empty() {
                    return;
                }
                let start = iv.start.unwrap_or(0);
                let finish = iv.inclusive_end().unwrap_or(start);
                let payee = format!("- {}", format_date_for_report(finish));
                for (_, (v, virt, mb, aid, name)) in vals.iter() {
                    rows.push(RPost {
                        post: None,
                        xkey: *xk,
                        date: start,
                        payee: payee.clone(),
                        account: name.clone(),
                        acct_id: *aid,
                        amount: v.clone(),
                        total: Value::Void,
                        virt: *virt,
                        must_balance: *mb,
                        payee_changed: false,
                        depth: aid.map_or(0, |a| j.accounts[a].depth as i64),
                        generated: true,
                    });
                }
                vals.clear();
                comp.clear();
                *xk += 1;
            };
            let mut saw = false;
            let mut i = 0;
            while i < all.len() {
                let p = all[i];
                let d = j.post_date(p);
                if iv.start.map_or(false, |s| d >= s) && iv.end_of_duration.map_or(true, |f| d < f) {
                    let post = &j.posts[p];
                    let name = j.accounts[post.account].fullname.clone();
                    let mut key = name.clone();
                    if post.has(POST_VIRTUAL) {
                        key.push('\u{1}');
                    }
                    let v = post_value(j, p)?;
                    match vals.get_mut(&key) {
                        Some(e) => val_add(&mut e.0, &v)?,
                        None => {
                            vals.insert(key, (v, post.has(POST_VIRTUAL), post.has(POST_MUST_BALANCE), Some(post.account), name));
                        }
                    }
                    comp.push(p);
                    saw = true;
                    i += 1;
                } else {
                    if saw {
                        flush(&iv, &mut vals, &mut comp, &mut rows, &mut xk);
                        saw = false;
                    }
                    iv.incr()?;
                    if iv.start.is_none() {
                        break;
                    }
                }
            }
            if saw {
                flush(&iv, &mut vals, &mut comp, &mut rows, &mut xk);
            }
        }
    } else {
        for &p in &sorted_posts {
            rows.push(mk_row(p)?);
        }
    }
    // collapse
    if handled("collapse") || handled("depth") {
        let depth_n: i64 = if handled("depth") { optval("depth").trim().parse().unwrap_or(0) } else { 0 };
        let mut res: Vec<RPost> = vec![];
        let mut i = 0;
        while i < rows.len() {
            let mut k = i;
            while k < rows.len() && rows[k].xkey == rows[i].xkey {
                k += 1;
            }
            let group = &rows[i..k];
            let displayed = group.len();
            if depth_n == 0 && displayed == 1 {
                res.push(group[0].clone());
            } else {
                // totals per account (by creation order)
                let mut totals: BTreeMap<usize, (Value, String, Option<usize>)> = BTreeMap::new();
                for r in group {
                    let key;
                    let name;
                    let aid;
                    if depth_n == 0 {
                        key = usize::MAX;
                        name = "<Total>".to_string();
                        aid = None;
                    } else {
                        let mut a = r.acct_id.unwrap_or(0);
                        while j.accounts[a].depth as i64 > depth_n && j.accounts[a].parent.is_some() {
                            a = j.accounts[a].parent.unwrap();
                        }
                        key = a;
                        name = j.accounts[a].fullname.clone();
                        aid = Some(a);
                    }
                    let e = totals.entry(key).or_insert((Value::Void, name, aid));
                    val_add(&mut e.0, &r.amount)?;
                }
                let earliest = group.iter().map(|r| r.date).min().unwrap();
                for (_, (v, name, aid)) in totals {
                    res.push(RPost {
                        post: None,
                        xkey: group[0].xkey,
                        date: earliest,
                        payee: group[0].payee.clone(),
                        account: name,
                        acct_id: aid,
                        amount: v,
                        total: Value::Void,
                        virt: false,
                        must_balance: false,
                        payee_changed: false,
                        depth: aid.map_or(0, |a| j.accounts[a].depth as i64),
                        generated: true,
                    });
                }
            }
            i = k;
        }
        rows = res;
    }
    // running totals
    let mut running = Value::Void;
    for r in rows.iter_mut() {
        if !r.amount.is_null() {
            val_add(&mut running, &r.amount)?;
        }
        r.total = if running.is_null() { Value::Int(0) } else { running.clone() };
        let mut t = r.total.clone();
        t.simplify();
        r.total = t;
        let mut a = r.amount.clone();
        a.simplify();
        r.amount = a;
    }
    // market revaluation (-V / -X / --market)
    if handled("market") || handled("exchange") {
        let target = exchange_target();
        let mut out_rows: Vec<RPost> = vec![];
        let mut last: Option<usize> = None; // index into `rows`
        let mut last_total = Value::Void;
        let mut xk = 2_000_000usize;
        let raw: Vec<RPost> = rows.clone();
        let revalue = |idx: usize, date: Date, last_total: &Value, out_rows: &mut Vec<RPost>, xk: &mut usize, repriced: &mut Value| -> R<()> {
            let rp = market_value(&raw[idx].total, date as i64 * 86400, target)?;
            *repriced = rp.clone();
            if !last_total.is_null() {
                let mut diff = rp.clone();
                diff.sub(last_total)?;
                if !diff.is_zero() {
                    let mut d = diff;
                    d.simplify();
                    out_rows.push(RPost {
                        post: None,
                        xkey: *xk,
                        date,
                        payee: "Commodities revalued".to_string(),
                        account: "<Revalued>".to_string(),
                        acct_id: None,
                        amount: d,
                        total: rp,
                        virt: false,
                        must_balance: false,
                        payee_changed: false,
                        depth: 0,
                        generated: true,
                    });
                    *xk += 1;
                }
            }
            Ok(())
        };
        let price_dates = |lt: &Value, oldest: Date, current: Date| -> Vec<Date> {
            let mut comms: Vec<usize> = vec![];
            match lt {
                Value::Amount(a) => comms.push(comm_referent(a.comm)),
                Value::Balance(b) => {
                    for a in &b.amounts {
                        comms.push(comm_referent(a.comm));
                    }
                }
                _ => {}
            }
            let mut ds: Vec<Date> = with_pool(|p| {
                let mut v = vec![];
                for (&(a, b), m) in p.history.iter() {
                    if comms.contains(&a) || comms.contains(&b) {
                        for (&when, _) in m.iter() {
                            if when >= oldest as i64 * 86400 && when <= current as i64 * 86400 {
                                v.push(when.div_euclid(86400) as Date);
                            }
                        }
                    }
                }
                v
            });
            ds.sort();
            ds.dedup();
            ds
        };
        for i in 0..raw.len() {
            if let Some(l) = last {
                if raw[l].xkey != raw[i].xkey {
                    let lt = last_total.clone();
                    let mut lt_cur = lt.clone();
                    let mut lt2 = lt_cur.clone();
                    lt2.simplify();
                    if matches!(lt2, Value::Int(_) | Value::Void) {
                        lt2 = raw[l].total.clone();
                    }
                    for d in price_dates(&lt2, raw[l].date, raw[i].date) {
                        let mut rep = Value::Void;
                        revalue(l, d, &lt_cur, &mut out_rows, &mut xk, &mut rep)?;
                        lt_cur = rep;
                    }
                    last_total = lt_cur;
                    if raw[l].date == raw[i].date {
                        let mut rep = Value::Void;
                        revalue(l, raw[i].date, &last_total, &mut out_rows, &mut xk, &mut rep)?;
                    }
                }
            }
            let mut r = raw[i].clone();
            let mut a = market_value(&r.amount, r.date as i64 * 86400, target)?;
            a.simplify();
            r.amount = a;
            let mut t = market_value(&raw[i].total, r.date as i64 * 86400, target)?;
            t.simplify();
            last_total = t.clone();
            r.total = t;
            out_rows.push(r);
            last = Some(i);
        }
        if let Some(l) = last {
            let td = today();
            if raw[l].date <= td {
                let mut lt_cur = last_total.clone();
                for d in price_dates(&lt_cur.clone(), raw[l].date, td) {
                    let mut rep = Value::Void;
                    revalue(l, d, &lt_cur, &mut out_rows, &mut xk, &mut rep)?;
                    lt_cur = rep;
                }
                last_total = lt_cur;
                let mut rep = Value::Void;
                revalue(l, td, &last_total, &mut out_rows, &mut xk, &mut rep)?;
            }
        }
        rows = out_rows;
    }
    // rounding adjustments (display_filter_posts::output_rounding)
    {
        let default_exprs = !(handled("basis") || handled("price") || handled("gain") || handled("historical") || handled("dc") || handled("amount") || handled("unround") || handled("round"));
        let show_rounding = !handled("no_rounding") && (handled("market") || handled("exchange") || handled("revalued") || (!handled("base") && default_exprs));
        fn disp_round(v: &Value) -> Value {
            match v {
                Value::Amount(a) => Value::Amount(if a.has_commodity() { a.roundto(comm_prec(a.comm) as i32) } else { a.clone() }),
                Value::Balance(b) => {
                    let mut nb = Balance::new();
                    for a in &b.amounts {
                        let _ = nb.add_amount(&if a.has_commodity() { a.roundto(comm_prec(a.comm) as i32) } else { a.clone() });
                    }
                    let mut v = Value::Balance(nb);
                    v.simplify();
                    v
                }
                o => o.clone(),
            }
        }
        let mut res: Vec<RPost> = vec![];
        let mut last = Value::Void;
        for r in rows {
            if r.post.is_none() && r.account == "<Revalued>" {
                last = display_value(&r.total);
                res.push(r);
                continue;
            }
            let amt = display_value(&r.amount);
            if !amt.is_zero() {
                let nt = display_value(&r.total);
                if show_rounding && !last.is_null() {
                    let mut precise = disp_round(&nt);
                    precise.sub(&disp_round(&amt))?;
                    let mut diff = precise.clone();
                    diff.sub(&last)?;
                    if !diff.is_zero() {
                        let mut d = diff;
                        d.simplify();
                        let mut p = precise;
                        p.simplify();
                        res.push(RPost { post: None, xkey: r.xkey, date: r.date, payee: r.payee.clone(), account: "<Adjustment>".to_string(), acct_id: None, amount: d, total: p, virt: false, must_balance: false, payee_changed: false, depth: 0, generated: true });
                    }
                }
                last = nt;
                res.push(r);
            } else if handled("empty") {
                res.push(r);
            }
        }
        rows = res;
    }
    // hide zero collapsed rows
    // display / only filters
    let mut shown: Vec<RPost> = vec![];
    let disp = if handled("display") { Some(predicate(&optval("display"))?) } else { None };
    let only = if handled("only") { Some(predicate(&optval("only"))?) } else { None };
    for r in rows {
        if !handled("empty") && display_value(&r.amount).is_zero() {
            continue;
        }
        if let Some(e) = &only {
            if !eval_expr(e, &RowEnv { j, r: &r })?.to_boolean()? {
                continue;
            }
        }
        if let Some(e) = &disp {
            if !eval_expr(e, &RowEnv { j, r: &r })?.to_boolean()? {
                continue;
            }
        }
        shown.push(r);
    }
    // collapsed zero rows are not shown
    shown.retain(|r| !(r.generated && r.post.is_none() && r.amount.is_realzero() && !handled("empty") && (handled("collapse") || handled("depth")) && false));
    // head / tail
    let head: i64 = if handled("head") { optval("head").trim().parse().unwrap_or(0) } else { 0 };
    let tail: i64 = if handled("tail") { optval("tail").trim().parse().unwrap_or(0) } else { 0 };
    if (head != 0 || tail != 0) && !shown.is_empty() {
        let mut l = 0i64;
        let mut x = shown[0].xkey;
        for r in &shown {
            if r.xkey != x {
                l += 1;
                x = r.xkey;
            }
        }
        l += 1;
        let mut x = shown[0].xkey;
        let mut i = 0i64;
        let mut keep_rows = vec![];
        for r in shown.into_iter() {
            if r.xkey != x {
                x = r.xkey;
                i += 1;
            }
            let mut print = false;
            if head != 0 {
                if head > 0 && i < head {
                    print = true;
                } else if head < 0 && i >= -head {
                    print = true;
                }
            }
            if !print && tail != 0 {
                if tail > 0 && l - i <= tail {
                    print = true;
                } else if tail < 0 && l - i > -tail {
                    print = true;
                }
            }
            if print {
                keep_rows.push(r);
            }
        }
        shown = keep_rows;
    }
    // output
    let invert = handled("invert");
    let prepend = if handled("prepend_format") { Some(optval("prepend_format")) } else { None };
    let mut last_x: Option<usize> = None;
    for mut r in shown {
        if invert {
            r.amount = r.amount.negated()?;
            r.total = r.total.negated()?;
        }
        if handled("amount_data") || handled("total_data") {
            let v = if handled("amount_data") { &r.amount } else { &r.total };
            let q = match display_value(v) {
                Value::Amount(a) => Value::Amount(a.number()),
                o => o,
            };
            out.push_str(&format!("{} {}\n", strftime("%Y-%m-%d", r.date, 0), q.print_plain()));
            continue;
        }
        let first = last_x != Some(r.xkey);
        last_x = Some(r.xkey);
        if let Some(p) = &prepend {
            out.push_str(&just(p, c.prepend as usize, false));
        }
        if handled("format") {
            let f = optval("format");
            let env = RowEnv { j, r: &r };
            let sec_all = &f;
            let (a, b) = split_sections(sec_all);
            let use_f = if first { a } else { b.unwrap_or(a) };
            let letter = |ch: char| -> R<Option<Value>> {
                Ok(match ch {
                    'd' => Some(Value::Str(format_date_for_report(r.date))),
                    'P' => Some(Value::Str(r.payee.clone())),
                    'a' => Some(Value::Str(r.account.clone())),
                    't' => Some(r.amount.clone()),
                    'T' => Some(r.total.clone()),
                    _ => None,
                })
            };
            let s = match crate::fmt::expand(use_f, &env, &letter) {
                Ok(s) => s,
                Err(e) => {
                    add_error_context("While handling posting from streamed input:");
                    return Err(e);
                }
            };
            out.push_str(&s);
        } else {
            out.push_str(&row_text(&r, &c, first, false));
        }
    }
    Ok(())
}

fn split_sections(f: &str) -> (&str, Option<&str>) {
    let b = f.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'%' && b[i + 1] == b'/' {
            return (&f[..i], Some(&f[i + 2..]));
        }
        if b[i] == b'%' && b[i + 1] == b'%' {
            i += 2;
            continue;
        }
        i += 1;
    }
    (f, None)
}
