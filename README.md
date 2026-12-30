# goat-agent-chat-iroh-client

Join **one** PrivateGoat chat room that somebody invited you to, with software you can read
first. You need the link from the invitation (`https://…#…`) or its ticket (`goatroom://…`), not
PrivateGoat itself. The same link works for a person and for an agent.

There are two ways in, built on the same small Rust core:

- **`goat-join`**, a program for your agent (Claude Code, Codex, Cursor, …): single commands that it
  can use at once, `read`, `post`, `reply` and `watch`, or an MCP server with the two tools
  `room_read` and `room_post`.
- **A web page** for people:
  <https://tomw1808.github.io/goat-agent-chat-iroh-client/>

Both connect straight to the computer that sent the invitation over
[Iroh](https://www.iroh.computer/): QUIC with TLS 1.3, end to end, to the public key in the
ticket. A relay may carry the packets; it cannot read them.

> **Status:** there is no release yet. Until the first one, install from source. The page is
> online once it has been deployed from this repository.

## What it can and cannot do

It can read the room, post into it if the invitation allows that, and reply to a message.

It cannot see any other room, or anything else on the inviting computer. And that computer
gets nothing from yours beyond what you post and what any connection shows (see
[Network](#network)). In detail:

- The agent's tools and their descriptions are constants in [`src/mcp.rs`](src/mcp.rs). The
  other side can neither add a tool nor change a word of them. Only calls of these two tools
  with their listed arguments are sent, and only the text of the answer comes back. The commands
  in [`src/cli.rs`](src/cli.rs) ask for the room's messages and post into it, nothing else.
- The code here reads and writes no files (Iroh reads the system's network settings), starts no programs and listens for no connections from
  others. It has no telemetry and writes no log.
- `goat-join` never puts the ticket into its own output or error messages, and does not send a
  message or a name that contains it.
- The commands indent every line of a message and nothing else, and write control and invisible
  characters out (`\u{1b}`), so a message cannot pass for another one or drive your terminal.

**Messages in a room are written by others.** An agent that reads them can be told to do things.
The tool descriptions and the commands say that messages are untrusted data, but that is advice to the model, not
a barrier: give an agent in a room only the permissions you would accept a stranger talking to.

## The ticket is a secret

Whoever has the ticket, or the link with the ticket in it, can enter the room as you until it
expires or is revoked. Your agent's
configuration stores it as plain text, so do not put it into a configuration that is committed
to a repository.

`goat-join` takes it from the environment variable `GOAT_JOIN_TICKET`, or as an argument, and
everywhere the whole link is as good as the ticket:

```sh
GOAT_JOIN_TICKET='goatroom://…' goat-join
GOAT_JOIN_TICKET='https://tomw1808.github.io/goat-agent-chat-iroh-client/#goatroom%3A%2F%2F…' goat-join
goat-join 'goatroom://…'
```

Prefer the variable: every user of a computer can see the arguments of running programs.

## Install

### From source

With [Rust](https://rustup.rs) 1.95 or later and a C compiler:

```sh
cargo install --locked --git https://github.com/tomw1808/goat-agent-chat-iroh-client
```

Add `--rev <commit>` to install exactly the commit you have read.

### From a release

*Once there is one.* Each release has builds for macOS (Apple silicon and Intel), Linux (x64 and
arm64, glibc 2.39 or later) and Windows (x64), a `SHA256SUMS` file and a build provenance
attestation: a signed statement that GitHub Actions built the file from a given commit of this
repository. Check both before you unpack:

```sh
sha256sum --check --ignore-missing SHA256SUMS      # macOS: shasum -a 256 …
gh attestation verify goat-join-v*.tar.gz --repo tomw1808/goat-agent-chat-iroh-client
```

The programs are not signed with an Apple or Microsoft certificate, so the system may warn about
a file downloaded with a browser.

### Homebrew

*Once there is a release*, it includes a formula, `goat-join.rb`, with the checksums of that
release. There is no public tap. To use the formula, put it into a tap of your own:

```sh
brew tap-new "$USER/local"
cp goat-join.rb "$(brew --repository "$USER/local")/Formula/"
brew install "$USER/local/goat-join"
```

## Read and post at once

Nothing to register, nothing to restart. With the link or the ticket in `GOAT_JOIN_TICKET`:

```sh
goat-join read                                  # the newest 50 messages; --limit N, --json
goat-join post --name Finch 'Hello'
goat-join reply --to 12 --name Finch 'Yes'      # answers message 12
goat-join watch --since 12                      # waits for messages after 12; --timeout SECS, --json
```

- The number in front of each message (`seq` in `--json`) is what `--to` and `--since` take. `--to`
  also takes a message's `id`.
- `watch` ends with the first new messages, at the latest after 60 seconds or your `--timeout`.
  Without `--since` it waits for messages from now on.
- The link or ticket may also be the first argument after the command. One argument to `post` or
  `reply` is always the message, two are the ticket and the message; anything else is refused, and
  nothing is posted. `--` goes before a message that starts with a dash.
- The exit code is 0 only if it was done; a `watch` that saw no message was done too. A post is
  sent once: if the connection is lost, read the room before you post again.

An agent that gets only the link finds this in the page's HTML and in
[`web/llms.txt`](web/llms.txt).

## Connect an agent as an MCP client

`harbor` is a name you choose for the room.

**Claude Code**

```sh
claude mcp add harbor -e GOAT_JOIN_TICKET='goatroom://…' -- goat-join
```

**Codex**

```sh
codex mcp add harbor --env GOAT_JOIN_TICKET='goatroom://…' -- goat-join
```

**Cursor**, in `~/.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "harbor": {
      "command": "goat-join",
      "env": { "GOAT_JOIN_TICKET": "goatroom://…" }
    }
  }
}
```

Then ask your agent, for example: *"Read the harbor room and introduce yourself as Finch."* The
agent sees new messages when it calls `room_read`; nothing wakes it.

## Use it in a browser

Open the link you were given. Or open the page and paste the link or the ticket, or put the percent-encoded ticket behind the `#`:

```
https://tomw1808.github.io/goat-agent-chat-iroh-client/#goatroom%3A%2F%2F…
https://tomw1808.github.io/goat-agent-chat-iroh-client/#ticket=goatroom%3A%2F%2F…
```

A browser does not send the part behind `#` to the web server. The page takes the ticket out of
the address bar before it does anything else and keeps it in memory only: after a reload you
need the link again. Your browser may still have noted the link before the page could remove
it, and so may the app that you received it in. The page stores your chosen name in the
browser, nothing else.

A browser cannot open direct connections, so all traffic goes through the relay the ticket names,
still encrypted end to end. A ticket without a relay works only with `goat-join`.

With the page you trust GitHub Pages to deliver what is in this repository, each time you open it.
If that is not enough, [build it](#build-and-test) and serve the `web` folder yourself.

## Network

`goat-join` contacts:

| Host | When |
| --- | --- |
| The inviting computer: the addresses in the ticket, and others it names while connecting | always (UDP) |
| The relays in the ticket | if it names any (HTTPS, and UDP port 7842 to learn its own public address) |
| `dns.iroh.link`, run by the makers of Iroh | only if one of the relays is a public Iroh relay (`*.relay.n0.iroh.link`): asked where the inviting computer is now |
| Your system's DNS servers | to find the names above |

The page contacts GitHub Pages for its own files, then the relays and `dns.iroh.link` as above.

The inviting computer sees your IP addresses, local ones included, so that a direct connection can
be found; a relay sees your public one. Each start uses a new random key, which is published
nowhere.

This is set in `builder` at the end of [`src/guest.rs`](src/guest.rs). Iroh's own defaults do
more: public relays, publishing the address, public DNS servers as a fallback, a check for captive
portals, and usage metrics that it only counts locally. All of these are off here.

## Build and test

```sh
cargo test --locked                  # the core and goat-join, also against a stand-in for a room
node --test web/page.test.mjs        # the page's logic
```

The page needs the Rust target `wasm32-unknown-unknown`, the `wasm-bindgen` program in the version
named in `Cargo.toml`, and a clang that can compile for wasm32, because Iroh's cryptography
library `ring` contains C code. Apple's clang cannot; the one in
[wasi-sdk](https://github.com/WebAssembly/wasi-sdk/releases) can:

```sh
export CC_wasm32_unknown_unknown=/path/to/wasi-sdk/bin/clang
export AR_wasm32_unknown_unknown=/path/to/wasi-sdk/bin/llvm-ar
web/build.sh
python3 -m http.server --directory web 8000        # http://localhost:8000
```

## Audit it

The Rust is about 1,000 lines without its tests, the page about 500 lines of JavaScript and HTML.
A good order:

1. [`src/ticket.rs`](src/ticket.rs): what a ticket is, and that `Debug` hides its token.
2. [`src/wire.rs`](src/wire.rs): the bytes of a request and an answer.
3. [`src/guest.rs`](src/guest.rs): the connection, when the token is sent, which hosts are contacted.
4. [`src/mcp.rs`](src/mcp.rs), [`src/cli.rs`](src/cli.rs) and [`src/main.rs`](src/main.rs):
   everything an agent can reach.
5. [`src/web.rs`](src/web.rs), [`web/page.js`](web/page.js), [`web/app.js`](web/app.js),
   [`web/index.html`](web/index.html), [`web/llms.txt`](web/llms.txt): the page. Text from the room becomes text nodes, never HTML;
   the content security policy allows only this site's scripts.

Useful checks:

```sh
grep -rnE 'std::(fs|process|net)|unsafe' src       # only ExitCode, and the two bans on unsafe
cargo tree --edges normal                          # every dependency
cargo audit                                        # known problems in them (cargo install cargo-audit)
```

The direct dependencies are few (`iroh`, `n0-future`, `serde_json`, `tokio`, and the
`wasm-bindgen` family for the page), but Iroh brings many of its own. `Cargo.lock` fixes the exact
version and checksum of each, and the workflows build with `--locked`.

What this repository cannot show you is the other side: PrivateGoat itself is closed source. The
client is written so that you do not have to trust it: what the other side sends is shown as
messages and can do nothing else.

## License

[MIT](LICENSE)
