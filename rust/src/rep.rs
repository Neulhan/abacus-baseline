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

fn sort_cmp_values(a: &Value, b: &Value) -> std::cmp::Ordering {
    match a.compare(b) {
        Ok(o) => o,
        Err(_) => std::cmp::Ordering::Equal,
    }
}

fn account_order(j: &Journal, d: &[AData], flat: bool, out: &mut Vec<usize>) -> R<()> {
    let sort = if handled("sort") { Some(Expr::parse(&optval("sort"))?) } else { None };
    fn keyed(j: &Journal, d: &[AData], ids: &mut Vec<usize>, e: &Expr) -> R<()> {
        let mut ks: Vec<(usize, Value)> = vec![];
        for &i in ids.iter() {
            ks.push((i, eval_expr(e, &AEnv { j, id: i, d })?));
        }
        let mut idx: Vec<usize> = (0..ks.len()).collect();
        // stable insertion sort using comparator
        let mut sorted: Vec<usize> = vec![];
        for i in idx.drain(..) {
            let mut pos = sorted.len();
            while pos > 0 && sort_cmp_values(&ks[i].1, &ks[sorted[pos - 1]].1) == std::cmp::Ordering::Less {
                pos -= 1;
            }
            sorted.insert(pos, i);
        }
        *ids = sorted.into_iter().map(|i| ks[i].0).collect();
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
