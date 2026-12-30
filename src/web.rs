//! The guest for the page in `web/`: three calls and nothing else. The page hands the ticket
//! over once; it stays in here.

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::guest::{Error, Guest};

#[wasm_bindgen]
pub struct Room(Guest);

#[wasm_bindgen]
impl Room {
    #[wasm_bindgen(constructor)]
    pub fn new(ticket: &str) -> Result<Room, JsValue> {
        Guest::new(ticket).map(Room).map_err(thrown)
    }

    /// Whether this invitation may post: the engine then offers `room_post`.
    #[wasm_bindgen(js_name = canPost)]
    pub async fn can_post(&self) -> Result<bool, JsValue> {
        let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string();
        let answer = self.0.ask("POST", "mcp", list.as_bytes()).await.map_err(thrown)?;
        let answer: Value = serde_json::from_str(&answer).map_err(|_| thrown(Error::Lost))?;
        Ok(answer["result"]["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["name"] == "room_post")))
    }

    /// The messages after `after`, one JSON object per line; waits up to `wait` seconds for one.
    pub async fn read(&self, after: u32, wait: u32) -> Result<String, JsValue> {
        self.0.ask("GET", &format!("messages?after={after}&wait={wait}"), b"").await.map_err(thrown)
    }

    /// Posts once and answers with the message as the room shows it.
    pub async fn post(&self, name: String, text: String, reply_to_id: Option<String>) -> Result<String, JsValue> {
        if self.0.reveals_ticket(&name) || self.0.reveals_ticket(&text) {
            return Err(thrown(Error::Invalid));
        }
        let mut message = json!({"name": name, "text": text});
        if let Some(id) = reply_to_id {
            message["reply_to_id"] = id.into();
        }
        self.0.ask("POST", "messages", message.to_string().as_bytes()).await.map_err(thrown)
    }
}

/// A JavaScript `Error`: its name is the kind (`Refused`, `Lost`, …), its message the text.
fn thrown(error: Error) -> JsValue {
    let thrown = js_sys::Error::new(error.text());
    thrown.set_name(&format!("{error:?}"));
    thrown.into()
}
