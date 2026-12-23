mod amount;
mod expr;
mod fmt;
mod rep;
mod journal;
mod period;
mod rational;
mod regex;
mod report;
mod times;
mod util;
mod value;

use journal::*;
use report::*;
use std::io::Write;
use util::*;

const VERSION: &str = "Abacus 1.0.0-20260930 (Release), the command-line accounting tool\nwithout support for gpg encrypted journals and without Python support\n\nInternal snapshot for evaluation only.\n";

fn flush_out(out: &str) {
    let so = std::io::stdout();
    let mut l = so.lock();
    let _ = l.write_all(out.as_bytes());
    let _ = l.flush();
}

fn report_error(e: &Error) {
    let ctx = error_context();
    if !ctx.is_empty() {
        eprintln!("{}", ctx);
    }
    eprintln!("Error: {}", e.msg);
}

fn run(args: Vec<String>, out: &mut String) -> Result<i32, Error> {
    // pre-scan
    let mut args_only = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            break;
        }
        if a == "--args-only" {
            args_only = true;
        }
        if a == "--now" && i + 1 < args.len() {
            set_opt("now", Some(&args[i + 1]), true)?;
        } else if let Some(v) = a.strip_prefix("--now=") {
            set_opt("now", Some(v), true)?;
        }
        i += 1;
    }
    if !args_only {
        let vars: Vec<(String, String)> = std::env::vars().collect();
        for (k, v) in &vars {
            if let Some(rest) = k.strip_prefix("ABACUS_") {
                let name: String = rest.to_lowercase().replace('_', "-");
                if !v.is_empty() && !matches!(name.as_str(), "init" | "price-hist" | "price-exp") {
                    if let Some((key, wants)) = find_option(&name) {
                        let key2 = key.clone();
                        set_opt(&key2, Some(v), wants).map_err(|e| {
                            add_error_context(&format!("While parsing environment variable option '{}={}':", k, v));
                            e
                        })?;
                    }
                }
            }
        }
        if let Ok(p) = std::env::var("ABACUS") {
            if std::env::var("ABACUS_FILE").is_err() {
                set_opt("file", Some(&p), true).map_err(|e| {
                    add_error_context("While parsing environment variable 'ABACUS'");
                    e
                })?;
            }
        }
    }
    ST.with(|s| s.borrow_mut().flush = true);
    let remaining = process_arguments(&args)?;
    if handled("version") {
        out.push_str(VERSION);
        return Ok(0);
    }
    if remaining.is_empty() {
        out.push_str(VERSION);
        return Ok(0);
    }
    let verb = remaining[0].clone();
    let qargs: Vec<String> = remaining[1..].to_vec();
    if verb == "eval" || verb == "expr" {
        cmd_eval(&qargs, out)?;
        return Ok(0);
    }
    // read journal
    let mut j = Journal::new();
    let mut files = ST.with(|s| s.borrow().files.clone());
    if files.is_empty() {
        let home = std::env::var("HOME").unwrap_or_default();
        let f = format!("{}/.abacus", home);
        if !home.is_empty() && std::path::Path::new(&f).exists() {
            files.push(f);
        } else {
            return err("No journal file was specified (please use -f)");
        }
    }
    j.check_in_file_order = handled("check_in_file_order");
    j.check_payees = handled("check_payees");
    j.no_aliases = handled("no_aliases");
    j.recursive_aliases = handled("recursive_aliases");
    j.use_aux_date = handled("aux_date") && !handled("primary_date");
    if handled("permissive") {
        j.checking = Check::Permissive;
    } else if handled("pedantic") {
        j.checking = Check::Error;
    } else if handled("strict") {
        j.checking = Check::Warning;
    }
    if handled("pedantic_commodity") {
        j.commodity_checking = Check::Error;
    } else if handled("strict_commodity") {
        j.commodity_checking = Check::Warning;
    }
    let set = Settings { no_assertions: j.checking == Check::Permissive, strict_commodity: false, explicit_flag: false };
    let mut st = ParseState { errors: 0, count: 0, include_chain: vec![], depth: 0 };
    let env = GlobalEnv;
    for f in &files {
        read_journal_file(&mut j, f, &mut st, &set, &env, 0, vec![])?;
        if st.errors > 0 {
            return Ok(st.errors as i32);
        }
    }
    if st.errors > 0 {
        return Ok(st.errors as i32);
    }
    if handled("period") {
        normalize_period()?;
    }
    // query args
    let mut qa = qargs.clone();
    if !j.no_aliases && !j.aliases.is_empty() {
        for a in qa.iter_mut() {
            if let Some(acct) = j.expand_aliases(a)? {
                *a = j.accounts[acct].fullname.clone();
            }
        }
    }
    match verb.as_str() {
        "accounts" | "commodities" | "payees" | "balance" | "bal" | "register" | "reg" | "r" => {}
        _ => return err(format!("Unrecognized command '{}'", verb)),
    }
    query_to_options(&qa)?;
    match verb.as_str() {
        "accounts" => cmd_accounts(&j, out)?,
        "balance" | "bal" => rep::cmd_balance(&j, out)?,
        "register" | "reg" | "r" => rep::cmd_register(&j, out)?,
        "commodities" => cmd_commodities(&j, out)?,
        "payees" => cmd_payees(&j, out)?,
        _ => {}
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    let r = run(args, &mut out);
    flush_out(&out);
    match r {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            report_error(&e);
            std::process::exit(1);
        }
    }
}
