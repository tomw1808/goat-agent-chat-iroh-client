//! The connection to the engine that sent the invitation, over Iroh: QUIC with TLS 1.3 to
//! the public key in the ticket. It dials and never listens for others.

use iroh::address_lookup::PkarrResolver;
use iroh::endpoint::{Connection, ConnectionError, NetReportConfig, presets};
use iroh::{Endpoint, EndpointAddr, RelayMap, RelayMode, RelayUrl};
use n0_future::time::{Duration, timeout};
use tokio::sync::Mutex;

use crate::ticket::Ticket;
use crate::wire;

/// For finding the engine and showing the token.
const CONNECT: Duration = Duration::from_secs(30);
/// For an answer: longer than the longest wait (30 s) a guest can ask for.
const ANSWER: Duration = Duration::from_secs(60);

/// What can go wrong, in words that never repeat the ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NoTicket,
    /// A browser needs a relay.
    NoRelay,
    Unreachable,
    /// Unknown, expired or revoked: the engine does not say which.
    Refused,
    Busy,
    /// The connection ended under a request, which may have been carried out.
    Lost,
    ReadOnly,
    TooLong,
    TooFast,
    NoOriginal,
    Invalid,
}

impl Error {
    /// The text for a person or an agent.
    pub fn text(self) -> &'static str {
        match self {
            Error::NoTicket => "That is not a room ticket. Give the whole invitation link, with everything behind its #, or the ticket itself, which starts with goatroom://.",
            Error::NoRelay => "This ticket names no relay, and a browser can only connect through one. Ask for a ticket made while the engine is connected to its relay, or use the goat-join program.",
            Error::Unreachable => "The engine that invited you did not answer. It may be closed, or remote access may be off there. Try again later.",
            Error::Refused => "This invitation has expired, was revoked, or is not known there. Ask for a new one.",
            Error::Busy => "The room takes no more connections right now. Try again in a moment.",
            Error::Lost => "The connection ended before the answer came. Read the room before you send again: your message may have arrived.",
            Error::ReadOnly => "This invitation is read-only: posting is not allowed.",
            Error::TooLong => "That message is too long for this room.",
            Error::TooFast => "Too many messages in a minute. Wait a little.",
            Error::NoOriginal => "The message you reply to is not in this room.",
            Error::Invalid => "Not accepted: give a one-line name of at most 80 bytes and a message, and never put the ticket in either.",
        }
    }

    fn of_status(status: u16) -> Error {
        match status {
            401 => Error::Refused,
            403 => Error::ReadOnly,
            413 => Error::TooLong,
            422 => Error::NoOriginal,
            429 => Error::TooFast,
            503 => Error::Busy,
            _ => Error::Invalid,
        }
    }

    /// What the engine said when it closed the connection, else `otherwise`.
    fn of_close(connection: &Connection, otherwise: Error) -> Error {
        match connection.close_reason() {
            Some(ConnectionError::ApplicationClosed(close)) if close.error_code == 1u32.into() => Error::Refused,
            Some(ConnectionError::ApplicationClosed(close)) if close.error_code == 2u32.into() => Error::Busy,
            _ => otherwise,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

impl std::error::Error for Error {}

/// A guest of one room. It dials with the first request, and again after the connection
/// ended (the engine drops an idle one after five minutes).
pub struct Guest {
    ticket: Ticket,
    address: EndpointAddr,
    relays: Vec<RelayUrl>,
    line: Mutex<Option<Line>>,
}

#[derive(Clone)]
struct Line {
    endpoint: Endpoint,
    connection: Connection,
}

impl Guest {
    /// Reads the ticket; nothing is dialled yet.
    pub fn new(ticket: &str) -> Result<Guest, Error> {
        let ticket = Ticket::decode(ticket).ok_or(Error::NoTicket)?;
        let mut address = EndpointAddr::new(ticket.endpoint_id.parse().map_err(|_| Error::NoTicket)?);
        let mut relays = Vec::new();
        for relay in &ticket.relays {
            let relay: RelayUrl = relay.parse().map_err(|_| Error::NoTicket)?;
            address = address.with_relay_url(relay.clone());
            relays.push(relay);
        }
        for addr in ticket.addrs.iter().filter_map(|addr| addr.parse().ok()) {
            address = address.with_ip_addr(addr);
        }
        if cfg!(target_arch = "wasm32") && relays.is_empty() {
            return Err(Error::NoRelay);
        }
        Ok(Guest { ticket, address, relays, line: Mutex::default() })
    }

    /// Whether `text` would give the invitation away.
    pub fn reveals_ticket(&self, text: &str) -> bool {
        text.contains(&self.ticket.token)
    }

    /// `text` without the invitation's secret.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn hidden(&self, text: &str) -> String {
        text.replace(&self.ticket.token, "<secret>")
    }

    /// One request and the body of its answer. It is sent once: after [`Error::Lost`] the
    /// caller decides whether sending again is safe.
    pub async fn ask(&self, method: &str, path: &str, body: &[u8]) -> Result<String, Error> {
        let connection = self.connection().await?;
        let request = wire::request(method, path, body);
        let lost = |()| Error::of_close(&connection, Error::Lost);
        let answered = timeout(ANSWER, exchange(&connection, &request, wire::MAX_ANSWER)).await;
        let bytes = answered.map_err(|_| Error::Lost)?.map_err(lost)?;
        match wire::answer(&bytes).ok_or(Error::Lost)? {
            (200, body) => String::from_utf8(body.to_vec()).map_err(|_| Error::Lost),
            (status, _) => Err(Error::of_status(status)),
        }
    }

    async fn connection(&self) -> Result<Connection, Error> {
        let mut line = self.line.lock().await;
        if let Some(line) = line.as_ref().filter(|line| line.connection.close_reason().is_none()) {
            return Ok(line.connection.clone());
        }
        if let Some(ended) = line.take() {
            ended.endpoint.close().await;
        }
        let endpoint = builder(&self.relays).bind().await.map_err(|_| Error::Unreachable)?;
        match timeout(CONNECT, self.dial(&endpoint)).await.unwrap_or(Err(Error::Unreachable)) {
            Ok(connection) => {
                *line = Some(Line { endpoint, connection: connection.clone() });
                Ok(connection)
            }
            Err(error) => {
                endpoint.close().await;
                Err(error)
            }
        }
    }

    /// Connects and shows the token, which leaves this side only after TLS has proven that
    /// the other one holds the ticket's key.
    async fn dial(&self, endpoint: &Endpoint) -> Result<Connection, Error> {
        let connection = endpoint.connect(self.address.clone(), wire::ALPN).await.map_err(|_| Error::Unreachable)?;
        match exchange(&connection, self.ticket.token.as_bytes(), 1).await {
            Ok(answer) if answer == [wire::WELCOME] => Ok(connection),
            _ => Err(Error::of_close(&connection, Error::Unreachable)),
        }
    }

    pub async fn close(&self) {
        if let Some(line) = self.line.lock().await.take() {
            line.connection.close(0u32.into(), b"bye");
            line.endpoint.close().await;
        }
    }
}

/// One stream: `bytes` out, at most `limit` bytes back.
async fn exchange(connection: &Connection, bytes: &[u8], limit: usize) -> Result<Vec<u8>, ()> {
    let (mut send, mut recv) = connection.open_bi().await.map_err(|_| ())?;
    send.write_all(bytes).await.map_err(|_| ())?;
    send.finish().map_err(|_| ())?;
    recv.read_to_end(limit).await.map_err(|_| ())
}

/// An endpoint with a fresh key, forgotten at the end, that contacts only what the ticket
/// names: the engine's addresses and its relays. For Number 0's public relays there is one
/// more: their lookup server, asked where the engine is now, in case it changed its relay.
/// The preset adds nothing but the cryptography, so nothing about this guest is published.
fn builder(relays: &[RelayUrl]) -> iroh::endpoint::Builder {
    let mut checks = NetReportConfig::default();
    checks.captive_portal_check = false; // a request over plain http
    let builder = Endpoint::builder(presets::Minimal).net_report_config(checks);
    // The system's DNS servers only: Iroh would fall back to public ones.
    #[cfg(not(target_arch = "wasm32"))]
    let builder = builder.dns_resolver(iroh::dns::DnsResolver::builder().with_system_defaults().disable_fallback().build());
    if relays.is_empty() {
        return builder.relay_mode(RelayMode::Disabled);
    }
    let builder = builder.relay_mode(RelayMode::Custom(RelayMap::from_iter(relays.iter().cloned())));
    if relays.iter().any(is_public) { builder.address_lookup(PkarrResolver::n0_dns()) } else { builder }
}

/// One of the public relays that Number 0, the makers of Iroh, run.
fn is_public(relay: &RelayUrl) -> bool {
    relay.host_str().is_some_and(|host| host.trim_end_matches('.').ends_with(".relay.n0.iroh.link"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "ae58ff8833241ac82d6ff7611046ed67b5072d142c588d0063e942d9a75502b6";

    #[test]
    fn a_ticket_must_name_a_key_and_its_relays_must_be_urls() {
        let token = "5e".repeat(16);
        assert!(Guest::new(&format!("goatroom://{ID}?relay=https://relay.example.test&token={token}")).is_ok());
        for text in [format!("goatroom://abc?token={token}"), format!("goatroom://{ID}?relay=nowhere&token={token}")] {
            assert_eq!(Guest::new(&text).err(), Some(Error::NoTicket));
        }
    }

    #[test]
    fn only_number_0s_own_relays_bring_in_its_lookup_server() {
        for (url, public) in [
            ("https://euc1-1.relay.n0.iroh.link./", true),
            ("https://euc1-1.relay.n0.iroh.link/", true),
            ("https://relay.example.test/", false),
            ("https://relay.n0.iroh.link.example.test/", false),
            ("https://evilrelay.n0.iroh.link/", false),
        ] {
            assert_eq!(is_public(&url.parse().unwrap()), public, "{url}");
        }
    }
}
