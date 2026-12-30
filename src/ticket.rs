//! A ticket: `goatroom://<endpoint id>?relay=<url>&addr=<ip:port>&token=<32 hex digits>`.
//!
//! The endpoint id is the inviting engine's public key, so nobody else can answer in its
//! place. The token opens the one room. Whoever has the ticket is the guest: it is a secret,
//! and nothing here prints it.
//!
//! An invitation link carries it behind the `#`, percent-encoded: `https://…/#<ticket>` or
//! `https://…/#ticket=<ticket>`.

use std::borrow::Cow;

const SCHEME: &str = "goatroom://";

#[derive(Clone, PartialEq, Eq)]
pub struct Ticket {
    /// The engine's Iroh public key.
    pub endpoint_id: String,
    /// The relays it can be reached through.
    pub relays: Vec<String>,
    /// Its direct addresses.
    pub addrs: Vec<String>,
    /// The invitation's secret.
    pub token: String,
}

impl Ticket {
    /// Reads a ticket, or the one in an invitation link. `None` for anything else. Hints a
    /// later version adds are ignored.
    pub fn decode(text: &str) -> Option<Ticket> {
        let text = in_link(text.trim())?;
        let (id, query) = text.strip_prefix(SCHEME)?.split_once('?')?;
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }
        let (mut relays, mut addrs, mut token) = (Vec::new(), Vec::new(), None);
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (name, value) = pair.split_once('=')?;
            let value = percent_decode(value)?;
            match name {
                "relay" => relays.push(value),
                "addr" => addrs.push(value),
                "token" if token.is_none() => token = Some(value),
                _ => {}
            }
        }
        let token = token.filter(|t| t.len() == 32 && t.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
        Some(Ticket { endpoint_id: id.to_string(), relays, addrs, token })
    }

    pub fn encode(&self) -> String {
        let relays = self.relays.iter().map(|relay| format!("relay={}&", percent_encode(relay)));
        let addrs = self.addrs.iter().map(|addr| format!("addr={}&", percent_encode(addr)));
        let hints: String = relays.chain(addrs).collect();
        format!("{SCHEME}{}?{hints}token={}", self.endpoint_id, self.token)
    }
}

/// Without the token.
impl std::fmt::Debug for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ticket").field("endpoint_id", &self.endpoint_id).field("token", &"<secret>").finish_non_exhaustive()
    }
}

/// What a link has behind its `#`, decoded; anything that is no link stays as it is.
fn in_link(text: &str) -> Option<Cow<'_, str>> {
    if !(text.starts_with("https://") || text.starts_with("http://")) {
        return Some(text.into());
    }
    let (_, fragment) = text.split_once('#')?;
    let ticket = fragment.strip_prefix("ticket=").unwrap_or(fragment);
    // Some apps show a link decoded: its ticket is then readable already.
    if ticket.starts_with(SCHEME) { Some(ticket.into()) } else { percent_decode(ticket).map(Cow::from) }
}

/// Whether a word was meant as a ticket or a link with one, even a broken one.
pub fn is_like_one(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    word.contains("goatroom:") || word.contains("goatroom%3a")
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~:/[]".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn percent_decode(value: &str) -> Option<String> {
    let mut out = Vec::with_capacity(value.len());
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let (high, low) = (bytes.next()? as char, bytes.next()? as char);
            out.push((high.to_digit(16)? * 16 + low.to_digit(16)?) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(relays: &[&str], addrs: &[&str]) -> Ticket {
        let own = |list: &[&str]| list.iter().map(|text| text.to_string()).collect();
        Ticket { endpoint_id: "abc123".into(), relays: own(relays), addrs: own(addrs), token: "5e".repeat(16) }
    }

    #[test]
    fn a_ticket_reads_back() {
        for ticket in [
            ticket(&[], &[]),
            ticket(&["https://relay.example.test./?x=1&y=2"], &["192.0.2.7:4433", "[2001:db8::1]:4433"]),
        ] {
            let text = ticket.encode();
            assert_eq!(Ticket::decode(&format!(" {text}\n")), Some(ticket), "{text}");
        }
    }

    #[test]
    fn an_invitation_link_holds_its_ticket_behind_the_hash() {
        let ticket = ticket(&["https://relay.example.test./?x=1&y=2"], &["[2001:db8::1]:4433"]);
        let raw = ticket.encode();
        // As JavaScript's encodeURIComponent writes it.
        let encoded: String = raw
            .bytes()
            .map(|byte| if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") })
            .collect();
        assert!(encoded.starts_with("goatroom%3A%2F%2Fabc123%3Frelay%3Dhttps"), "{encoded}");
        for fragment in [&encoded, &encoded.to_lowercase(), &raw] {
            for link in ["https://page.example.test/client/#", "https://page.example.test/?a=1#ticket=", "http://localhost:8000/#"] {
                assert_eq!(Ticket::decode(&format!(" {link}{fragment}\n")), Some(ticket.clone()));
                assert!(is_like_one(&format!("{link}{fragment}")));
            }
        }
        let cut = &encoded[..encoded.len() - 1];
        for link in ["https://page.example.test/", "https://page.example.test/#", "https://page.example.test/#ticket="] {
            assert_eq!(Ticket::decode(link), None);
            assert!(!is_like_one(link));
        }
        for link in [
            format!("https://page.example.test/{encoded}"),
            format!("https://page.example.test/#{encoded}%zz"),
            format!("https://page.example.test/#{encoded}%"),
            format!("https://page.example.test/#%FF{encoded}"),
            format!("https://page.example.test/#other={encoded}"),
            format!("https://page.example.test/#{cut}"),
            format!("page.example.test/#{encoded}"),
        ] {
            assert_eq!(Ticket::decode(&link), None);
            assert!(is_like_one(&link));
        }
    }

    #[test]
    fn an_unknown_hint_is_ignored() {
        let text = format!("goatroom://abc123?later=1&token={}", "5e".repeat(16));
        assert_eq!(Ticket::decode(&text), Some(ticket(&[], &[])));
    }

    #[test]
    fn anything_else_is_refused() {
        let token = "5e".repeat(16);
        for text in [
            String::new(),
            "goatroom://abc123".into(),
            "goatroom://abc123?token=5e".into(),
            format!("goatroom://abc123?token={}", "zz".repeat(16)),
            format!("goatroom://?token={token}"),
            format!("goatroom://a b?token={token}"),
            format!("goatd://abc123?token={token}"),
            format!("https://abc123?token={token}"),
            format!("goatroom://abc123?relay&token={token}"),
            format!("goatroom://abc123?addr=%zz&token={token}"),
            format!("goatroom://abc123?addr=%+1&token={token}"),
            format!("goatroom://abc123?addr=%4&token={token}"),
        ] {
            assert_eq!(Ticket::decode(&text), None, "{text}");
        }
    }

    #[test]
    fn debug_hides_the_token() {
        let ticket = ticket(&[], &[]);
        assert!(!format!("{ticket:?}").contains(&ticket.token));
    }
}
