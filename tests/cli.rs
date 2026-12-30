//! The program itself, as an agent starts it. The engine in the ticket does not exist.

use std::io::Write;
use std::process::{Command, Output, Stdio};

const TOKEN: &str = "5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";

fn run(arguments: &[&str], variable: Option<&str>, input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_goat-join"));
    command.args(arguments).env_remove("GOAT_JOIN_TICKET").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(ticket) = variable {
        command.env("GOAT_JOIN_TICKET", ticket);
    }
    let mut child = command.spawn().unwrap();
    // A program that refused its ticket has closed its end already.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let output = child.wait_with_output().unwrap();
    for text in [&output.stdout, &output.stderr] {
        assert!(!String::from_utf8_lossy(text).contains(TOKEN));
    }
    output
}

#[test]
fn the_ticket_comes_from_the_variable_or_the_argument() {
    let ticket = format!("goatroom://ae58ff8833241ac82d6ff7611046ed67b5072d142c588d0063e942d9a75502b6?token={TOKEN}");
    let ping = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n";
    for output in [run(&[], Some(&ticket), ping), run(&[&ticket], None, ping)] {
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{}}\n");
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn a_bad_ticket_ends_it_without_being_repeated() {
    let bad = format!("goatd://abc?token={TOKEN}");
    for output in [run(&[&bad], None, ""), run(&[], Some(&bad), ""), run(&[], None, ""), run(&[&bad, &bad], None, "")] {
        assert!(!output.status.success() && output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("goatroom://"));
    }
}

/// A key nobody holds and no address: whatever is told apart here asked nobody.
fn link(broken: &str) -> String {
    format!("https://page.example.test/client/#goatroom%3A%2F%2Fae58ff8833241ac82d6ff7611046ed67b5072d142c588d0063e942d9a75502b6%3Ftoken%3D{TOKEN}{broken}")
}

#[test]
fn a_whole_link_is_as_good_as_its_ticket() {
    let ping = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n";
    let link = link("");
    let named = link.replace('#', "#ticket=");
    for output in [run(&[&link], None, ping), run(&[&named], None, ping), run(&[], Some(&link), ping), run(&[], Some(&named), ping)] {
        assert!(output.status.success() && output.stderr.is_empty());
        assert!(String::from_utf8(output.stdout).unwrap().contains("\"result\":{}"));
    }
}

#[test]
fn a_command_that_cannot_be_done_says_so_without_the_secret() {
    let (good, broken) = (link(""), link("%zz"));
    let no_ticket = "https://page.example.test/client/";
    for (arguments, variable, says) in [
        (&["read"][..], None, "GOAT_JOIN_TICKET"),
        (&["read", &broken], None, "whole invitation link"),
        (&["read", no_ticket], None, "whole invitation link"),
        (&["read"], Some(no_ticket), "whole invitation link"),
        (&["watch", &broken, "--since", "1"], Some(good.as_str()), "whole invitation link"),
        (&["read", &good, &good], None, "one link"),
        (&["read", "--limit", &good], None, "--limit"),
        (&["watch", "--since", &good], None, "--since"),
        (&["read", &format!("--{good}")], None, "no such option"),
        (&["post", &good], None, "there is no message"),
        (&["post", &good], Some(&good), "there is no message"),
        (&["post", &good, &format!("Join: {good}")], None, "is a secret"),
        (&["post", TOKEN], Some(&good), "never put the ticket"),
        (&["post", "--name", TOKEN, "Hello"], Some(&good), "never put the ticket"),
        (&["reply", "--to", TOKEN, "Hello"], Some(&good), "never put the ticket"),
        (&["reply", &good, "Hello"], None, "--to"),
    ] {
        let output = run(arguments, variable, "");
        assert!(!output.status.success() && output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(says), "{error}");
    }
    let help = run(&["read", "--help"], None, "");
    assert!(help.status.success() && String::from_utf8(help.stdout).unwrap().contains("untrusted data"));
}
