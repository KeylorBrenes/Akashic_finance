mod file_token;
mod runner;
mod window;

use finanzas_ui::config::api_url_from;
use finanzas_ui_driver::{Cli, step::Step};
use runner::Runner;
use std::{env, io, process::ExitCode};

fn report(line: &str, result: Result<String, String>) -> bool {
    match result {
        Ok(extra) => println!("ok {line}{extra}"),
        Err(reason) => {
            println!("FAIL {line}: {reason}");
            return false;
        }
    }
    true
}

fn execute(runner: &mut Runner, words: &[&str]) -> Result<String, String> {
    runner.run(Step::parse(words)?)
}

fn main() -> ExitCode {
    let argv: Vec<_> = env::args().collect();
    let [_, args @ ..] = argv.as_slice() else {
        return ExitCode::FAILURE;
    };
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let cli = match Cli::parse(&words) {
        Ok(cli) => cli,
        Err(reason) => {
            println!("FAIL argumentos: {reason}");
            return ExitCode::FAILURE;
        }
    };
    let lookup = |k: &str| env::var(k).ok();
    let url = api_url_from(lookup);
    let path = lookup("FINANZAS_UI_TOKEN_FILE").map(Into::into);
    let timeout = env::var("AES_EXPECT_TIMEOUT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5000);
    let mut runner = Runner::new(url, cli.width, timeout, path);
    let mut failed = false;
    if cli.steps.is_empty() {
        for line in io::stdin().lines() {
            let Ok(line) = line else {
                return ExitCode::FAILURE;
            };
            let result = finanzas_ui_driver::split(&line)
                .map_err(String::from)
                .and_then(|args| {
                    execute(
                        &mut runner,
                        &args.iter().map(String::as_str).collect::<Vec<_>>(),
                    )
                });
            failed |= !report(&line, result);
        }
    } else {
        let mut rest = cli.steps;
        while let Some(cmd) = rest.first() {
            let len = if matches!(*cmd, "fill" | "select") {
                3
            } else {
                2
            };
            let (step, tail) = rest.split_at(len.min(rest.len()));
            if !report(&step.join(" "), execute(&mut runner, step)) {
                return ExitCode::FAILURE;
            }
            rest = tail;
        }
    }
    ExitCode::from(u8::from(failed))
}
