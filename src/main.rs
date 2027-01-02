#![forbid(unsafe_code)]

//! inittab — SysV inittab parser + runlevel action planner CLI.
//!
//! Commands:
//!   parse <file>              validate + summarize an inittab file
//!   plan <file> <runlevel>    print ordered action plan for a runlevel
//!   default <file>            print the default runlevel
//!   demo                      run against a built-in sample table

use sigmaos_inittab_lib::inittab::{self, Inittab, PlanStep};
use std::process::ExitCode;

const DEMO: &str = r#"
si::sysinit:/etc/init.d/rcS boot
~~:S:wait:/sbin/agetty -l /bin/login tty1
l0:0:wait:/etc/init.d/rc 0
l1:1:wait:/etc/init.d/rc 1
l2:2:wait:/etc/init.d/rc 2
l5:5:wait:/etc/init.d/rc 5
ca::ctrlaltdel:/sbin/shutdown -r now
1:2345:respawn:/sbin/getty 38400 tty1
2:2:once:/usr/bin/wall "runlevel 2"
"#;

fn load(path: &str) -> Result<Inittab, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    inittab::parse(&text).map_err(|e| e.to_string())
}

fn print_plan(tab: &Inittab, rl: char) -> Result<(), String> {
    let plan = tab.plan(rl).map_err(|e| e.to_string())?;
    for step in &plan {
        match step {
            PlanStep::Boot(e) => println!("boot      {:<10} {}", e.id, e.process),
            PlanStep::Runlevel { runlevel, entry } => println!(
                "runlevel{} {:<10} {:<9} {}",
                runlevel,
                entry.id,
                entry.action.as_str(),
                entry.process
            ),
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("usage: inittab parse <file> | plan <file> <rl> | default <file> | demo");
        return ExitCode::from(2);
    };
    match cmd {
        "demo" => {
            let tab = match inittab::parse(DEMO) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            println!(
                "default runlevel: {}",
                tab.default_runlevel().unwrap_or('?')
            );
            for rl in ['2', '0'] {
                println!("--- plan for runlevel {rl}");
                if let Err(e) = print_plan(&tab, rl) {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        "parse" => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: inittab parse <file>");
                return ExitCode::from(2);
            };
            match load(path) {
                Ok(tab) => {
                    println!("entries: {}", tab.entries.len());
                    println!(
                        "default runlevel: {}",
                        tab.default_runlevel()
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "(none)".into())
                    );
                    for e in &tab.entries {
                        println!(
                            "  {:<10} rl={:<8} {:<12} {}",
                            e.id,
                            e.runlevels.iter().collect::<String>(),
                            e.action.as_str(),
                            e.process
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "plan" => {
            let (Some(path), Some(rl_s)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: inittab plan <file> <runlevel>");
                return ExitCode::from(2);
            };
            let Some(rl) = rl_s.chars().next() else {
                eprintln!("error: empty runlevel");
                return ExitCode::from(2);
            };
            match load(path).and_then(|t| print_plan(&t, rl)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "default" => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: inittab default <file>");
                return ExitCode::from(2);
            };
            match load(path) {
                Ok(tab) => match tab.default_runlevel() {
                    Some(c) => {
                        println!("{c}");
                        ExitCode::SUCCESS
                    }
                    None => {
                        eprintln!("error: no default runlevel defined");
                        ExitCode::FAILURE
                    }
                },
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
