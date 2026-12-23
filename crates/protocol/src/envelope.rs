//! The envelope every control message travels in.
//!
//! On the wire a message is one JSON object:
//! `{"type":"session.hello","id":7,"re":3,"body":{...}}`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A number the sender counts up on its connection, to name a message.
///
/// A newtype struct is plain JSON number on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct MessageId(pub u32);

/// Hands out message ids for one connection. The first id is 1.
///
/// It cannot be cloned: every sender on a connection shares the one
/// counter, so that no id is given out twice.
#[derive(Debug, Default)]
pub struct MessageIds {
    last: u32,
}

impl MessageIds {
    /// A counter that has not given out any id yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The next id. After the largest id it wraps around to 1 again.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> MessageId {
        self.last = self.last.checked_add(1).unwrap_or(1);
        MessageId(self.last)
    }
}

/// A message body that names its own `type`.
///
/// There is no central list of messages. Each area adds its messages in
/// its own file. Bodies ignore unknown fields.
pub trait Message: Serialize + DeserializeOwned {
    /// The message name: group and message joined by a dot.
    const TYPE: &'static str;
}

/// One control message: who it is, what it answers, and its own fields.
///
/// Its `Debug` form gives the body's size only, never what is in it, so what
/// a person entered can never reach a log.
#[derive(Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Envelope {
    /// The message name, for example `session.hello`.
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub kind: String,
    /// The id the sender gave this message.
    pub id: MessageId,
    /// The id of the message this one answers. Left out when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub re: Option<MessageId>,
    /// The message's own fields. Their shape depends on `type`.
    #[ts(type = "unknown")]
    pub body: serde_json::Value,
}

impl std::fmt::Debug for Envelope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Envelope")
            .field("kind", &self.kind)
            .field("id", &self.id)
            .field("re", &self.re)
            .field("body_bytes", &self.body.to_string().len())
            .finish()
    }
}

impl Envelope {
    /// Wrap a message in an envelope.
    pub fn new<M: Message>(id: MessageId, message: &M) -> Result<Self, serde_json::Error> {
        Ok(Self {
            kind: M::TYPE.to_owned(),
            id,
            re: None,
            body: serde_json::to_value(message)?,
        })
    }

    /// Wrap a message that answers the message with id `re`.
    pub fn reply<M: Message>(
        id: MessageId,
        re: MessageId,
        message: &M,
    ) -> Result<Self, serde_json::Error> {
        let mut envelope = Self::new(id, message)?;
        envelope.re = Some(re);
        Ok(envelope)
    }

    /// Whether this envelope carries a message of type `M`.
    pub fn is<M: Message>(&self) -> bool {
        self.kind == M::TYPE
    }

    /// Read the body as `M`.
    ///
    /// Gives `None` when the type differs, and `Some(Err(..))` when the
    /// type matches but the body does not fit.
    pub fn decode<M: Message>(&self) -> Option<Result<M, serde_json::Error>> {
        self.is::<M>().then(|| M::deserialize(&self.body))
    }

    /// The envelope as JSON text.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Read an envelope from JSON text. Unknown fields are ignored.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Ping {
        text: String,
    }

    impl Message for Ping {
        const TYPE: &'static str = "test.ping";
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Other {}

    impl Message for Other {
        const TYPE: &'static str = "test.other";
    }

    fn ping() -> Ping {
        Ping { text: "hi".into() }
    }

    #[test]
    fn round_trip() {
        let mut ids = MessageIds::new();
        let plain = Envelope::new(ids.next(), &ping()).unwrap();
        assert_eq!(
            plain.to_json().unwrap(),
            r#"{"type":"test.ping","id":1,"body":{"text":"hi"}}"#
        );

        let answer = Envelope::reply(ids.next(), MessageId(1), &ping()).unwrap();
        let json = answer.to_json().unwrap();
        assert_eq!(
            json,
            r#"{"type":"test.ping","id":2,"re":1,"body":{"text":"hi"}}"#
        );
        let back = Envelope::from_json(&json).unwrap();
        assert_eq!(back, answer);
        assert_eq!(back.decode::<Ping>().unwrap().unwrap(), ping());
    }

    #[test]
    fn unknown_things_are_ignored() {
        let text = r#"{"type":"future.thing","id":9,"extra":true,"body":{"a":1}}"#;
        let envelope = Envelope::from_json(text).unwrap();
        assert_eq!(envelope.kind, "future.thing");
        assert!(envelope.decode::<Ping>().is_none());

        let text = r#"{"type":"test.ping","id":3,"extra":1,"body":{"text":"hi","more":2}}"#;
        let envelope = Envelope::from_json(text).unwrap();
        assert_eq!(envelope.decode::<Ping>().unwrap().unwrap(), ping());
        assert!(envelope.decode::<Other>().is_none());
    }
}
