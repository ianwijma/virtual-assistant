//! The device's sink, shared by the voice session and the tags.

use std::sync::{Arc, Mutex};

use heem_core::character::ReplyTag;
use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::{Envelope, Message, MessageIds};

use crate::voice::VoiceSink;

/// Wraps the device's sink. Everything sent through it gets its id from one counter, so
/// that the messages of the voice session and the tag events never share an id.
pub struct TagSink {
    /// The device's connection.
    device: Arc<dyn VoiceSink>,
    /// One counter for the connection's messages from here.
    message_ids: Mutex<MessageIds>,
}

impl TagSink {
    /// Wrap the device's sink.
    pub fn new(device: Arc<dyn VoiceSink>) -> Self {
        Self {
            device,
            message_ids: Mutex::new(MessageIds::new()),
        }
    }

    /// Send a message with the next id.
    pub fn send_message<M: Message>(&self, message: &M) {
        let id = self.message_ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::new(id, message) {
            self.device.send(envelope);
        }
    }
}

impl TagSink {
    /// Tell the device to fire a tag at a moment.
    pub fn send_tag(&self, tag: &ReplyTag, moment: TagMoment) {
        self.send_message(&TagEvent {
            tag: tag.name.clone(),
            value: tag.value.clone(),
            moment,
        });
    }
}

impl VoiceSink for TagSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        self.device.send_binary(bytes);
    }

    fn send(&self, mut envelope: Envelope) {
        envelope.id = self.message_ids.lock().unwrap().next();
        self.device.send(envelope);
    }
}
