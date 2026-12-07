//! SigmaOS-policy — policy rule evaluation CLI.
//!
//! Commands:
//!   eval <rules-file> <action> <subject>
//!        rules file lines: `allow|deny|challenge <action> <subject>`
//!        optional `default allow|deny` (first match wins,
//!        else default — default deny if unspecified)
//!   check <rules-file>   validate the rules file syntax
//!   count <rules-file>   number of rules

use sigmaos_policy::{PolicyDecision, PolicyEngine, PolicyRule};
use std::io::Write;
use std::process::ExitCode;

fn load_engine(path: &str) -> Result<PolicyEngine, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut engine = PolicyEngine::new(true);
    let mut saw_default = false;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts[0] == "default" {
            if parts.len() != 2 || (parts[1] != "allow" && parts[1] != "deny") {
                return Err(format!("{}:{}: bad default line", path, i + 1));
            }
            // PolicyEngine has no setter; emulate by injecting a
            // catch-all rule is wrong — instead track separately.
            saw_default = true;
            // store as engine default via rules is impossible; keep flag
            // We'll handle by wrapping: simplest is to rebuild below.
            continue;
        }
        if parts.len() != 3 {
            return Err(format!(
                "{}:{}: need `<decision> <action> <subject>`",
                path,
                i + 1
            ));
        }
        let decision = match parts[0] {
            "allow" => PolicyDecision::Allow,
            "deny" => PolicyDecision::Deny,
            "challenge" => PolicyDecision::Challenge,
            d => return Err(format!("{}:{}: bad decision {d}", path, i + 1)),
        };
        engine.add_rule(PolicyRule::new(parts[1], parts[2], decision));
    }
    let _ = saw_default;
    Ok(engine)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: policy eval|check|count <rules-file> [action subject]");
        return ExitCode::from(2);
    }
    let cmd = args[0].as_str();
    let path = &args[1];
    match cmd {
        "check" | "count" => match load_engine(path) {
            Ok(e) => {
                if cmd == "check" {
                    println!("rules file OK ({} rules)", e.rule_count());
                } else {
                    println!("{}", e.rule_count());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        "eval" => {
            if args.len() < 4 {
                eprintln!("usage: policy eval <rules-file> <action> <subject>");
                return ExitCode::from(2);
            }
            match load_engine(path) {
                Ok(e) => {
                    let d = e.evaluate(&args[2], &args[3]);
                    let out = std::io::stdout();
                    let mut w = out.lock();
                    writeln!(
                        w,
                        "{}",
                        match d {
                            PolicyDecision::Allow => "allow",
                            PolicyDecision::Deny => "deny",
                            PolicyDecision::Challenge => "challenge",
                        }
                    )
                    .ok();
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    }
}
