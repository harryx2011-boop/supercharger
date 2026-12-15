//! supercharge-cli: talks to the service over the pipe. Run with no arguments for the usage.
//! `--server-pid <pid>` targets a `supercharge-service console` run. The GPU write subcommands
//! need a High-integrity token (the app starts them through UAC) and write their outcome to `--out`.

use std::io::Write;

use supercharge_cli::args::{self, flag, Command};
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = supercharge_cli::tools::dispatch(&args) {
        std::process::exit(code);
    }
    let server = match flag(&args, "--server-pid") {
        Some(p) => match p.parse() {
            Ok(pid) => Server::Pid(pid),
            Err(_) => fail("--server-pid needs a number"),
        },
        None if args.iter().any(|a| a == "--server-pid") => fail("--server-pid needs a number"),
        None => Server::Service,
    };
    let command = match args::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            // A write the app launched still gets a result file it can show.
            if let Some(out) = flag(&args, "--out") {
                let _ = args::write_out(std::path::Path::new(out), &args::outcome(Err(e.clone())));
            }
            fail(&e)
        }
    };
    match command {
        Command::Ping => match call(server, &Request::Ping) {
            Ok(Response::Pong) => println!("pong"),
            Ok(other) => fail(&format!("unexpected reply: {other:?}")),
            Err(e) => fail(&e),
        },
        Command::Optimize => match call(server, &Request::Optimize) {
            Ok(Response::Optimized { report }) => {
                println!("{} -> {} MB available ({:+} MB)", report.avail_before_mb, report.avail_after_mb, report.freed_mb);
                for s in report.steps {
                    println!("  {} {}: {}", if s.ok { "ok  " } else { "FAIL" }, s.id, s.detail);
                }
            }
            Ok(Response::Cooldown { retry_after_s }) => fail(&format!("cooling down, try again in {retry_after_s} s")),
            Ok(other) => fail(&format!("unexpected reply: {other:?}")),
            Err(e) => fail(&e),
        },
        Command::History(range) => match call(server, &Request::History { range }) {
            Ok(Response::History { buckets }) => println!("{}", serde_json::to_string(&buckets).unwrap_or_default()),
            Ok(other) => fail(&format!("unexpected reply: {other:?}")),
            Err(e) => fail(&e),
        },
        Command::Write { request, out } => {
            let mut file = args::create_out(&out).unwrap_or_else(|e| fail(&e));
            let reply = call(server, &request);
            let applied = matches!(reply, Ok(Response::Applied { .. }));
            let body = args::outcome(reply);
            if let Err(e) = file.write_all(body.as_bytes()) {
                fail(&format!("cannot write {}: {e}", out.display()));
            }
            println!("{body}");
            if !applied {
                std::process::exit(1);
            }
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}
