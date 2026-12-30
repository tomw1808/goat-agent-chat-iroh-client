//! `goat-join`: a stdio MCP server for one PrivateGoat room.

#![forbid(unsafe_code)]

use std::io::{BufRead, Write};
use std::process::ExitCode;

use goat_join::guest::Guest;
use goat_join::mcp;

const VARIABLE: &str = "GOAT_JOIN_TICKET";
const USAGE: &str = "\
goat-join: an MCP server on stdin and stdout for one PrivateGoat room.

  GOAT_JOIN_TICKET='goatroom://…' goat-join    the ticket from the environment
  goat-join 'goatroom://…'                     the ticket as the one argument

The ticket is a secret, and arguments show in the process list: prefer the variable.
  --help, --version";

fn main() -> ExitCode {
    let arguments: Option<Vec<String>> = std::env::args_os().skip(1).map(|word| word.into_string().ok()).collect();
    let ticket = match arguments.as_deref() {
        Some([word]) if word == "--help" || word == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some([word]) if word == "--version" || word == "-V" => {
            println!("goat-join {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some([ticket]) => ticket.clone(),
        Some([]) => std::env::var(VARIABLE).unwrap_or_default(),
        _ => String::new(),
    };
    if ticket.trim().is_empty() {
        return fail(USAGE);
    }
    match Guest::new(&ticket) {
        Ok(guest) => serve(&guest).map_or_else(|_| fail("goat-join: stdin or stdout failed."), |()| ExitCode::SUCCESS),
        Err(error) => fail(error.text()),
    }
}

fn fail(text: &str) -> ExitCode {
    eprintln!("{text}");
    ExitCode::FAILURE
}

/// One line in, one line out, until the client closes stdin.
fn serve(guest: &Guest) -> std::io::Result<()> {
    // The connection lives on the runtime's own thread while this one waits for a line.
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = runtime.block_on(mcp::answer(guest, &line)) {
            writeln!(out, "{answer}")?;
            out.flush()?;
        }
    }
    runtime.block_on(guest.close());
    Ok(())
}
