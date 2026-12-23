// Options, query parsing, expression environments and commands.
use crate::amount::*;
use crate::expr::*;
use crate::journal::*;
use crate::period::Interval;
use crate::times::*;
use crate::util::*;
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;

const ARG_OPTS: &str = "abbrev_len account account_rewrite amount append_format balance_format begin budget_format cleared_format collapse_if columns csv_format csv_separator date_format datetime_format decimal_places depth display display_account display_amount display_total end exchange forecast_while forecast_years format gain_since group_by group_title_format head inject limit lisp_date_format meta meta_width date_width payee_width account_width amount_width total_width now only output pager payee payee_rewrite period period_shift pivot pivot_only plot_amount_format plot_total_format prepend_format prepend_width price_db_x prices_format pricedb_format register_format revalued_total seed sort sort_all sort_xacts start_of_week tail total truncate unrealized_gains unrealized_losses bold_if date_x file getquote hashes input_date_format lot_matching master_account price_exp leeway account_value_expr commodity_value_expr price_db time_round value_expr init_file debug trace script_x date";
const FLAG_OPTS: &str = "actual add_budget align_intervals amount_data anon auto_match average average_lot_prices base basis both_directions budget by_payee cleared collapse collapse_if_zero color count current daily dc deviation dow aux_date empty equity exact flat force_color force_pager gain generated historical ignore_diacritics immediate invert latest lot_dates lot_notes lot_prices lots lots_actual lots_fifo lots_lifo market monthly no_color no_group_by no_pager no_revalued no_rounding no_titles no_total pending percent plopen price primary_date quantity quarterly raw real related related_all revalued revalued_only rich_data round subtotal time_report total_data unbudgeted uncleared unrealized unround values weekly wide yearly group_by_cumulative download check_in_file_order check_payees decimal_comma day_break explicit no_aliases pedantic pedantic_commodity permissive recursive_aliases strict strict_commodity time_colon args_only help options verbose verify verify_memory version";
const ALIASES: &[(&str, &str)] = &[
    ("cost", "basis"), ("ansi", "color"), ("effective", "aux_date"), ("actual_dates", "primary_date"), ("change", "gain"),
    ("value", "market"), ("detail", "rich_data"), ("first", "head"), ("last", "tail"), ("days_of_week", "dow"),
    ("period_sort", "sort_xacts"), ("lot_tags", "lot_notes"), ("forecast", "forecast_while"), ("leeway", "price_exp"),
];
const SHORTS: &[(char, &str)] = &[
    ('%', "percent"), ('A', "average"), ('B', "basis"), ('C', "cleared"), ('D', "daily"), ('E', "empty"), ('F', "format"),
    ('G', "gain"), ('H', "historical"), ('I', "price"), ('J', "total_data"), ('L', "actual"), ('M', "monthly"),
    ('O', "quantity"), ('P', "by_payee"), ('R', "real"), ('S', "sort"), ('T', "total"), ('U', "uncleared"), ('V', "market"),
    ('W', "weekly"), ('X', "exchange"), ('Y', "yearly"), ('a', "account"), ('b', "begin"), ('c', "current"), ('d', "display"),
    ('e', "end"), ('j', "amount_data"), ('l', "limit"), ('n', "collapse"), ('o', "output"), ('p', "period"), ('r', "related"),
    ('s', "subtotal"), ('t', "amount"), ('w', "wide"), ('y', "date_format"), ('f', "file"), ('g', "getquote"), ('Q', "download"),
    ('Z', "price_exp"), ('h', "help"), ('i', "init_file"), ('v', "verbose"),
];

#[derive(Default, Clone)]
pub struct Opt {
    pub handled: bool,
    pub value: String,
}

pub struct RState {
    pub opts: HashMap<String, Opt>,
    pub files: Vec<String>,
    pub flush: bool,
    pub origin: Option<Date>,
}

thread_local! {
    pub static ST: RefCell<RState> = RefCell::new(RState { opts: HashMap::new(), files: vec![], flush: false, origin: None });
}

pub fn handled(k: &str) -> bool {
    ST.with(|s| s.borrow().opts.get(k).map_or(false, |o| o.handled))
}
pub fn optval(k: &str) -> String {
    ST.with(|s| s.borrow().opts.get(k).map(|o| o.value.clone()).unwrap_or_default())
}
pub fn date_format_is_set() -> bool {
    handled("date_format")
}

fn wants_arg(key: &str) -> Option<bool> {
    let k = ALIASES.iter().find(|a| a.0 == key).map(|a| a.1).unwrap_or(key);
    if ARG_OPTS.split(' ').any(|a| a == k) && !FLAG_OPTS.split(' ').any(|a| a == k && k != "cleared") {
        return Some(true);
    }
    if FLAG_OPTS.split(' ').any(|a| a == k) {
        return Some(false);
    }
    None
}

/// Returns (canonical key, wants_arg).
pub fn find_option(name: &str) -> Option<(String, bool)> {
    let n: String = name.chars().map(|c| if c == '-' { '_' } else { c }).collect();
    let key = ALIASES.iter().find(|a| a.0 == n).map(|a| a.1.to_string()).unwrap_or(n);
    // options which only exist with an argument
    let arg_only = ["account", "amount", "begin", "end", "display", "limit", "period", "format", "sort", "total", "file", "exchange", "now", "output", "pager", "payee", "depth", "meta", "head", "tail", "columns", "init_file", "date_format", "group_by", "only", "prepend_format", "prepend_width", "register_format", "balance_format", "csv_format", "pivot", "price_db", "debug", "trace", "script", "decimal_places", "inject", "bold_if", "gain_since", "master_account", "getquote", "hashes", "input_date_format", "lot_matching", "time_round", "value_expr", "account_value_expr", "commodity_value_expr", "price_exp", "start_of_week", "truncate", "date_width", "payee_width", "account_width", "amount_width", "total_width", "meta_width", "abbrev_len", "account_rewrite", "payee_rewrite", "append_format", "csv_separator", "datetime_format", "display_account", "display_amount", "display_total", "forecast_while", "forecast_years", "group_title_format", "lisp_date_format", "period_shift", "pivot_only", "plot_amount_format", "plot_total_format", "prices_format", "pricedb_format", "revalued_total", "seed", "sort_all", "sort_xacts", "unrealized_gains", "unrealized_losses", "budget_format", "cleared_format", "collapse_if", "date"];
    let flag_only = ["actual", "add_budget", "align_intervals", "amount_data", "anon", "auto_match", "average", "average_lot_prices", "base", "basis", "both_directions", "budget", "by_payee", "collapse", "collapse_if_zero", "color", "count", "current", "daily", "dc", "deviation", "dow", "aux_date", "empty", "equity", "exact", "flat", "force_color", "force_pager", "gain", "generated", "historical", "ignore_diacritics", "immediate", "invert", "latest", "lot_dates", "lot_notes", "lot_prices", "lots", "lots_actual", "lots_fifo", "lots_lifo", "market", "monthly", "no_color", "no_group_by", "no_pager", "no_revalued", "no_rounding", "no_titles", "no_total", "pending", "percent", "plopen", "price", "primary_date", "quantity", "quarterly", "raw", "real", "related", "related_all", "revalued", "revalued_only", "rich_data", "round", "subtotal", "time_report", "total_data", "unbudgeted", "uncleared", "unrealized", "unround", "values", "weekly", "wide", "yearly", "group_by_cumulative", "download", "check_in_file_order", "check_payees", "decimal_comma", "day_break", "explicit", "no_aliases", "pedantic", "pedantic_commodity", "permissive", "recursive_aliases", "strict", "strict_commodity", "time_colon", "args_only", "help", "options", "verbose", "verify", "verify_memory", "version", "cleared"];
    if arg_only.contains(&key.as_str()) && key != "cleared" {
        return Some((key, true));
    }
    if flag_only.contains(&key.as_str()) {
        return Some((key, false));
    }
    let _ = wants_arg;
    None
}

fn desc(key: &str) -> String {
    format!("--{}", key.replace('_', "-"))
}

pub fn set_opt(key: &str, arg: Option<&str>, wants: bool) -> R<()> {
    if wants && arg.is_none() {
        return err(format!("No argument provided for {}", desc(key)));
    }
    let a = arg.unwrap_or("").to_string();
    // handler side-effects
    match key {
        "actual" => return set_opt("limit", Some("actual"), true).and_then(|_| mark(key)),
        "cleared" => return set_opt("limit", Some("cleared"), true).and_then(|_| mark(key)),
        "pending" => return set_opt("limit", Some("pending"), true).and_then(|_| mark(key)),
        "real" => return set_opt("limit", Some("real"), true).and_then(|_| mark(key)),
        "uncleared" => return set_opt("limit", Some("uncleared|pending"), true).and_then(|_| mark(key)),
        "current" => {
            let s = format!("date<=[{}]", iso(today()));
            set_opt("limit", Some(&s), true)?;
            return mark(key);
        }
        "daily" => return set_opt("period", Some("daily"), true).and_then(|_| mark(key)),
        "weekly" => return set_opt("period", Some("weekly"), true).and_then(|_| mark(key)),
        "monthly" => return set_opt("period", Some("monthly"), true).and_then(|_| mark(key)),
        "quarterly" => return set_opt("period", Some("quarterly"), true).and_then(|_| mark(key)),
        "yearly" => return set_opt("period", Some("yearly"), true).and_then(|_| mark(key)),
        "depth" => {
            set_opt("display", Some(&format!("depth<={}", a)), true)?;
        }
        "collapse" => {
            set_opt("display", Some("post|depth<=1"), true)?;
        }
        "wide" => {
            set_opt("columns", Some("132"), true)?;
        }
        "related_all" => {
            set_opt("related", None, false)?;
        }
        "begin" => {
            let iv = Interval::parse(&a)?;
            match iv.begin()? {
                Some(d) => {
                    set_opt("limit", Some(&format!("date>=[{}]", iso(d))), true)?;
                    ST.with(|s| {
                        let mut s = s.borrow_mut();
                        if s.origin.map_or(true, |o| d < o) {
                            s.origin = Some(d);
                        }
                    });
                }
                None => return err(format!("Could not determine beginning of period '{}'", a)),
            }
        }
        "end" => {
            let iv = Interval::parse(&a)?;
            match iv.begin()? {
                Some(d) => {
                    set_opt("limit", Some(&format!("date<[{}]", iso(d))), true)?;
                }
                None => return err(format!("Could not determine end of period '{}'", a)),
            }
        }
        "now" => {
            let iv = Interval::parse(&a)?;
            match iv.begin()? {
                Some(d) => set_epoch(Some(d as i64 * 86400)),
                None => return err(format!("Could not determine beginning of period '{}'", a)),
            }
        }
        "file" => {
            ST.with(|s| {
                let mut s = s.borrow_mut();
                if s.flush {
                    s.files.clear();
                    s.flush = false;
                }
                s.files.push(a.clone());
            });
        }
        "revalued_x" => {}
        _ => {}
    }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let o = s.opts.entry(key.to_string()).or_default();
        let comb = matches!(key, "limit" | "display" | "only");
        if comb && o.handled {
            o.value = format!("({})&({})", o.value, a);
        } else if key == "period" && o.handled {
            o.value = format!("{} {}", o.value, a);
        } else {
            o.value = a;
        }
        o.handled = true;
    });
    Ok(())
}

fn mark(key: &str) -> R<()> {
    ST.with(|s| {
        s.borrow_mut().opts.entry(key.to_string()).or_default().handled = true;
    });
    Ok(())
}

pub fn iso(d: Date) -> String {
    strftime("%Y-%m-%d", d, 0)
}

fn process_option(whence: &str, key: &str, wants: bool, arg: Option<&str>, name: &str) -> R<()> {
    let _ = whence;
    set_opt(key, arg, wants).map_err(|e| {
        if name.starts_with('-') {
            add_error_context(&format!("While parsing option '{}'", name));
        } else {
            add_error_context(&format!("While parsing environment variable '{}'", name));
        }
        e
    })
}

pub fn process_arguments(args: &[String]) -> R<Vec<String>> {
    let mut anywhere = true;
    let mut remaining = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let b = a.as_bytes();
        if !anywhere || b.is_empty() || b[0] != b'-' {
            remaining.push(a.clone());
            i += 1;
            continue;
        }
        if b.len() > 1 && b[1] == b'-' {
            if b.len() == 2 {
                anywhere = false;
                i += 1;
                continue;
            }
            let name = &a[2..];
            let (opt_name, mut value) = match name.find('=') {
                Some(p) => (&name[..p], Some(name[p + 1..].to_string())),
                None => (name, None),
            };
            let (key, wants) = match find_option(opt_name) {
                Some(x) => x,
                None => return err(format!("Illegal option --{}", name)),
            };
            if wants && value.is_none() {
                i += 1;
                if i < args.len() {
                    value = Some(args[i].clone());
                }
            }
            process_option("", &key, wants, value.as_deref(), &format!("--{}", name))?;
        } else if b.len() == 1 {
            return err("illegal option -".to_string());
        } else {
            let mut queue: Vec<(String, bool, char)> = vec![];
            for c in a[1..].chars() {
                match SHORTS.iter().find(|s| s.0 == c) {
                    Some(s) => {
                        let wants = find_option(s.1).map_or(false, |x| x.1);
                        queue.push((s.1.to_string(), wants, c));
                    }
                    None => return err(format!("Illegal option -{}", c)),
                }
            }
            for (key, wants, c) in queue {
                let mut value = None;
                if wants {
                    i += 1;
                    if i < args.len() {
                        value = Some(args[i].clone());
                    }
                }
                process_option("", &key, wants, value.as_deref(), &format!("-{}", c))?;
            }
        }
        i += 1;
    }
    Ok(remaining)
}

// ---------------- query ----------------

fn esc_re(s: &str) -> String {
    s.replace('/', "\\/")
}

pub struct Query {
    pub limit: Option<String>,
    pub show: Option<String>,
    pub only: Option<String>,
    pub bold: Option<String>,
    pub for_: Option<String>,
}

pub fn parse_query(args: &[String]) -> R<Query> {
    // Sections: limit (default), then show/only/bold/for/since/until keywords.
    let mut sections: Vec<(String, Vec<String>)> = vec![("limit".into(), vec![])];
    for a in args {
        let lower = a.to_lowercase();
        if matches!(lower.as_str(), "show" | "only" | "bold" | "for" | "since" | "until") {
            sections.push((lower, vec![]));
        } else {
            sections.last_mut().unwrap().1.push(a.clone());
        }
    }
    let mut q = Query { limit: None, show: None, only: None, bold: None, for_: None };
    let mut since: Option<String> = None;
    let mut until: Option<String> = None;
    for (name, terms) in sections {
        if terms.is_empty() {
            continue;
        }
        match name.as_str() {
            "since" => since = Some(terms.join(" ")),
            "until" => until = Some(terms.join(" ")),
            "for" => q.for_ = Some(terms.join(" ")),
            _ => {
                let e = build_pred(&terms)?;
                match name.as_str() {
                    "limit" => q.limit = e,
                    "show" => q.show = e,
                    "only" => q.only = e,
                    "bold" => q.bold = e,
                    _ => {}
                }
            }
        }
    }
    let mut parts = vec![];
    if let Some(s) = since {
        parts.push(format!("since {}", s));
    }
    if let Some(u) = until {
        parts.push(format!("until {}", u));
    }
    if !parts.is_empty() {
        q.for_ = Some(match q.for_.take() {
            Some(f) => format!("{} {}", f, parts.join(" ")),
            None => parts.join(" "),
        });
    }
    Ok(q)
}

pub fn build_pred(terms: &[String]) -> R<Option<String>> {
    // tokens: and/or/not, field keywords, patterns
    #[derive(PartialEq, Clone, Copy)]
    enum Field {
        Account,
        Payee,
        Code,
        Note,
        Tag,
    }
    let mut out: Vec<String> = vec![]; // each item an operand or operator in order
    let mut i = 0;
    let mut field = Field::Account;
    let mut last_was_operand = false;
    let mut pending_not = false;
    let mut expecting_field_value = false;
    let mut tag_name: Option<String> = None;
    let mut ops: Vec<String> = vec![];
    let _ = (&mut ops, &mut tag_name, expecting_field_value);
    while i < terms.len() {
        let t = &terms[i];
        let lt = t.to_lowercase();
        i += 1;
        if lt == "and" || lt == "or" {
            out.push(if lt == "and" { "&".into() } else { "|".into() });
            last_was_operand = false;
            continue;
        }
        if lt == "not" {
            pending_not = !pending_not;
            continue;
        }
        let mut f = field;
        let mut pat = t.clone();
        let mut is_expr = false;
        if lt == "expr" {
            if i < terms.len() {
                pat = terms[i].clone();
                i += 1;
                is_expr = true;
            }
        } else if matches!(lt.as_str(), "payee" | "desc" | "code" | "note" | "tag" | "meta" | "account") {
            f = match lt.as_str() {
                "payee" | "desc" => Field::Payee,
                "code" => Field::Code,
                "note" => Field::Note,
                "tag" | "meta" => Field::Tag,
                _ => Field::Account,
            };
            if i < terms.len() {
                pat = terms[i].clone();
                i += 1;
            }
        } else if let Some(r) = t.strip_prefix('@') {
            f = Field::Payee;
            pat = r.to_string();
        } else if let Some(r) = t.strip_prefix('#') {
            f = Field::Code;
            pat = r.to_string();
        } else if let Some(r) = t.strip_prefix('=') {
            f = Field::Note;
            pat = r.to_string();
        } else if let Some(r) = t.strip_prefix('%') {
            f = Field::Tag;
            pat = r.to_string();
        }
        let _ = &mut field;
        if !is_expr {
            // backslash drops itself and keeps the next character
            let mut u = String::new();
            let mut it = pat.chars();
            while let Some(c) = it.next() {
                if c == '\\' {
                    if let Some(n) = it.next() {
                        u.push(n);
                    }
                } else {
                    u.push(c);
                }
            }
            pat = u;
            if let Err(m) = crate::regex::Regex::new(&pat, true) {
                return err(if m.contains("Unmatched (") { "Missing ')'".to_string() } else { m });
            }
        }
        let mut e = if is_expr {
            format!("({})", pat)
        } else {
            let p = esc_re(&pat);
            match f {
                Field::Account => format!("(account =~ /{}/)", p),
                Field::Payee => format!("(payee =~ /{}/)", p),
                Field::Code => format!("(code =~ /{}/)", p),
                Field::Note => format!("(note =~ /{}/)", p),
                Field::Tag => format!("has_tag(/{}/)", p),
            }
        };
        if pending_not {
            e = format!("!{}", e);
            pending_not = false;
        }
        if last_was_operand {
            out.push("|".into());
        }
        out.push(e);
        last_was_operand = true;
    }
    if out.is_empty() {
        return Ok(None);
    }
    Ok(Some(out.join(" ")))
}

pub fn query_to_options(args: &[String]) -> R<()> {
    if args.is_empty() {
        return Ok(());
    }
    // alias expansion handled by caller via journal
    let q = parse_query(args)?;
    if let Some(l) = q.limit {
        let l = if handled("related_all") { l } else { l };
        set_opt("limit", Some(&l), true)?;
    }
    if let Some(o) = q.only {
        set_opt("only", Some(&o), true)?;
    }
    if let Some(s) = q.show {
        set_opt("display", Some(&s), true)?;
    }
    if let Some(f) = q.for_ {
        set_opt("period", Some(&f), true)?;
        normalize_period()?;
    }
    Ok(())
}

pub fn normalize_period() -> R<()> {
    let iv = Interval::parse(&optval("period"))?;
    let b = iv.begin()?;
    let e = iv.end()?;
    if !handled("begin") {
        if let Some(b) = b {
            set_opt("limit", Some(&format!("date>=[{}]", iso(b))), true)?;
        }
    }
    if !handled("end") {
        if let Some(e) = e {
            set_opt("limit", Some(&format!("date<[{}]", iso(e))), true)?;
        }
    }
    Ok(())
}

// ---------------- environments ----------------

pub fn global_call(name: &str, args: &[Value]) -> R<Option<Value>> {
    let a0 = args.get(0);
    Ok(Some(match name {
        "today" | "date_today" => Value::Date(today()),
        "now" => Value::DateTime(epoch().unwrap_or_else(current_time)),
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "abs" => a0.ok_or_else(|| mkerr("Function abs requires an argument"))?.abs()?,
        "int" => Value::Int(a0.map_or(Ok(0), |v| v.to_long())?),
        "str" | "to_string" => Value::Str(a0.map_or(String::new(), |v| v.to_string_val())),
        "to_date" => Value::Date(a0.ok_or_else(|| mkerr("missing arg"))?.to_date()?),
        "to_datetime" => Value::DateTime(a0.ok_or_else(|| mkerr("missing arg"))?.to_datetime()?),
        "min" | "max" => {
            let mut it = args.iter();
            let mut best = it.next().ok_or_else(|| mkerr("missing arg"))?.clone();
            for v in it {
                let c = v.compare(&best)?;
                if (name == "min" && c == std::cmp::Ordering::Less) || (name == "max" && c == std::cmp::Ordering::Greater) {
                    best = v.clone();
                }
            }
            best
        }
        "quantity" => match a0 {
            Some(Value::Amount(a)) => Value::Amount(a.number()),
            Some(v) => v.clone(),
            None => Value::Void,
        },
        "commodity" => match a0 {
            Some(Value::Amount(a)) => Value::Str(comm_symbol(a.comm)),
            _ => Value::Str(String::new()),
        },
        _ => return Ok(None),
    }))
}

pub struct PostEnv<'a> {
    pub j: &'a Journal,
    pub post: usize,
}

impl<'a> Env for PostEnv<'a> {
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let p = &self.j.posts[self.post];
        let x = &self.j.xacts[p.xact];
        let v = match name {
            "account" => Value::Str(self.j.accounts[p.account].fullname.clone()),
            "account_base" => Value::Str(self.j.accounts[p.account].name.clone()),
            "date" | "d" => Value::Date(self.j.post_date(self.post)),
            "primary_date" => Value::Date(self.j.post_primary_date(self.post)),
            "aux_date" => match self.j.post_aux_date(self.post) {
                Some(d) => Value::Date(d),
                None => Value::Void,
            },
            "payee" => Value::Str(self.j.post_payee(self.post)),
            "code" => Value::Str(x.code.clone().unwrap_or_default()),
            "note" => match &p.note {
                Some(n) => Value::Str(n.clone()),
                None => Value::Void,
            },
            "cleared" | "X" => Value::Bool(p.state == State::Cleared),
            "pending" | "Y" => Value::Bool(p.state == State::Pending),
            "uncleared" => Value::Bool(p.state == State::Uncleared),
            "real" | "R" => Value::Bool(!p.has(POST_VIRTUAL)),
            "virtual" => Value::Bool(p.has(POST_VIRTUAL)),
            "actual" => Value::Bool(!p.has(ITEM_GENERATED)),
            "amount" | "a" => {
                if p.amount.is_null() { Value::Int(0) } else { Value::Amount(p.amount.clone()) }
            }
            "cost" | "b" => Value::Amount(p.cost.clone().unwrap_or_else(|| p.amount.clone())),
            "depth" => Value::Int(self.j.accounts[p.account].depth as i64),
            "post" => Value::Bool(true),
            "has_tag" | "has_meta" => {
                let m = args.get(0);
                let has = match m {
                    Some(Value::Mask(mk)) => p.meta.has_mask(mk, None) || x.meta.has_mask(mk, None),
                    Some(v) => {
                        let s = v.to_string_val();
                        p.meta.has_tag(&s) || x.meta.has_tag(&s)
                    }
                    None => false,
                };
                Value::Bool(has)
            }
            "tag" | "meta" => {
                let s = args.get(0).map(|v| v.to_string_val()).unwrap_or_default();
                match p.meta.get(&s).or_else(|| x.meta.get(&s)) {
                    Some(Some(v)) => v,
                    _ => Value::Void,
                }
            }
            "is_account" => Value::Bool(false),
            _ => return global_call(name, args),
        };
        Ok(Some(v))
    }
}

pub struct AccountEnv<'a> {
    pub j: &'a Journal,
    pub acct: usize,
}
impl<'a> Env for AccountEnv<'a> {
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        let a = &self.j.accounts[self.acct];
        let v = match name {
            "account" => Value::Str(a.fullname.clone()),
            "account_base" => Value::Str(a.name.clone()),
            "depth" => Value::Int(a.depth as i64),
            "is_account" => Value::Bool(true),
            "note" => match &a.note {
                Some(n) => Value::Str(n.clone()),
                None => Value::Void,
            },
            _ => return global_call(name, args),
        };
        Ok(Some(v))
    }
}

pub struct GlobalEnv;
impl Env for GlobalEnv {
    fn call(&self, name: &str, args: &[Value]) -> R<Option<Value>> {
        if let Some(v) = DEFINES.with(|d| d.borrow().get(name).cloned()) {
            return Ok(Some(v));
        }
        global_call(name, args)
    }
    fn set_var(&self, name: &str, v: Value) {
        DEFINES.with(|d| {
            d.borrow_mut().insert(name.to_string(), v);
        });
    }
}
thread_local! {
    static DEFINES: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
}

pub fn predicate(src: &str) -> R<Expr> {
    Expr::parse(src)
}

pub fn post_passes(j: &Journal, e: &Expr, p: usize) -> R<bool> {
    let env = PostEnv { j, post: p };
    eval_expr(e, &env)?.to_boolean()
}

// ---------------- commands ----------------

pub fn limited_posts(j: &Journal) -> R<Vec<usize>> {
    let mut v = vec![];
    let lim = if handled("limit") { Some(predicate(&optval("limit"))?) } else { None };
    for x in &j.xacts {
        for &p in &x.posts {
            if let Some(e) = &lim {
                if !post_passes(j, e, p)? {
                    continue;
                }
            }
            v.push(p);
        }
    }
    Ok(v)
}

pub fn cmd_accounts(j: &Journal, out: &mut String) -> R<()> {
    let posts = limited_posts(j)?;
    let mut map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let lim = if handled("limit") { Some(predicate(&optval("limit"))?) } else { None };
    for (i, a) in j.accounts.iter().enumerate() {
        if a.known && i != 0 {
            let admit = match &lim {
                Some(e) => eval_expr(e, &AccountEnv { j, acct: i })?.to_boolean()?,
                None => true,
            };
            if admit {
                map.entry(a.fullname.clone()).or_insert(0);
            }
        }
    }
    for p in posts {
        *map.entry(j.accounts[j.posts[p].account].fullname.clone()).or_insert(0) += 1;
    }
    for (name, n) in map {
        if handled("count") {
            out.push_str(&format!("{} ", n));
        }
        out.push_str(&name);
        out.push('\n');
    }
    Ok(())
}

pub fn cmd_payees(j: &Journal, out: &mut String) -> R<()> {
    let posts = limited_posts(j)?;
    let mut map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for p in posts {
        *map.entry(j.post_payee(p)).or_insert(0) += 1;
    }
    for (name, n) in map {
        if handled("count") {
            out.push_str(&format!("{} ", n));
        }
        out.push_str(&name);
        out.push('\n');
    }
    Ok(())
}

pub fn cmd_commodities(j: &Journal, out: &mut String) -> R<()> {
    let posts = limited_posts(j)?;
    let keep = KeepDetails::default();
    let mut order: Vec<(String, CommId, usize)> = vec![];
    let mut add = |c: CommId, order: &mut Vec<(String, CommId, usize)>| {
        let name = comm_qualified_full(c);
        if let Some(e) = order.iter_mut().find(|e| e.0 == name) {
            e.2 += 1;
        } else {
            order.push((name, c, 1));
        }
    };
    for p in posts {
        let post = &j.posts[p];
        let t = post.amount.strip_annotations(&keep);
        add(t.comm, &mut order);
        if comm_has_ann(t.comm) {
            if let Some(a) = comm_ann(t.comm) {
                if let Some(pr) = a.price {
                    add(pr.comm, &mut order);
                }
            }
        }
        if let Some(c) = &post.cost {
            let tc = c.strip_annotations(&keep);
            add(tc.comm, &mut order);
        }
    }
    order.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, _, n) in order {
        if handled("count") {
            out.push_str(&format!("{} ", n));
        }
        out.push_str(&name);
        out.push('\n');
    }
    Ok(())
}

pub fn cmd_eval(args: &[String], out: &mut String) -> R<()> {
    let e = Expr::parse(&args.join(" "))?;
    let v = eval_expr(&e, &GlobalEnv)?.strip_annotations(&KeepDetails::default());
    if !v.is_null() {
        out.push_str(&v.print_plain());
        out.push('\n');
    }
    Ok(())
}
