//! What goes over the encrypted connection.
//!
//! The guest's first stream carries the token alone and is answered [`WELCOME`]. Each further
//! stream is one request: a JSON line `{"method","path"}` and the body, answered by a JSON
//! line `{"status"}` and the body. Methods, paths and statuses are those of the room's HTTP
//! link.

use serde_json::{Value, json};

/// The protocol's name in the TLS handshake.
pub const ALPN: &[u8] = b"privategoat/guest/1";
/// The answer to the right token.
pub const WELCOME: u8 = 0;
/// The longest head line.
pub const MAX_HEAD: usize = 1024;
/// The longest answer this side reads.
pub const MAX_ANSWER: usize = 4 * 1024 * 1024;

pub fn request(method: &str, path: &str, body: &[u8]) -> Vec<u8> {
    let mut bytes = json!({"method": method, "path": path}).to_string().into_bytes();
    bytes.push(b'\n');
    bytes.extend_from_slice(body);
    bytes
}

/// The status and the body; `None` for bytes that are no answer.
pub fn answer(bytes: &[u8]) -> Option<(u16, &[u8])> {
    let end = bytes.iter().take(MAX_HEAD).position(|byte| *byte == b'\n')?;
    let head: Value = serde_json::from_slice(&bytes[..end]).ok()?;
    Some((head["status"].as_u64()?.try_into().ok()?, &bytes[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_a_head_line_and_the_body() {
        assert_eq!(request("POST", "mcp", b"x\ny"), b"{\"method\":\"POST\",\"path\":\"mcp\"}\nx\ny");
        assert_eq!(request("GET", "messages?after=3", b""), b"{\"method\":\"GET\",\"path\":\"messages?after=3\"}\n");
    }

    #[test]
    fn an_answer_is_a_status_and_the_body() {
        assert_eq!(answer(b"{\"status\":200}\nx\ny"), Some((200, b"x\ny".as_slice())));
        assert_eq!(answer(b"{\"status\":401}\n"), Some((401, b"".as_slice())));
        let endless = [b' '; MAX_HEAD + 1];
        for junk in [b"".as_slice(), b"{\"status\":200}", b"x\n", b"{}\n", b"{\"status\":-1}\n", b"{\"status\":70000}\n", &endless] {
            assert_eq!(answer(junk), None);
        }
    }
}
