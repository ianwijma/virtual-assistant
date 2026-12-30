//! The cards about the voice that a person closed on this device.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::PortError;
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceCardClose, DeviceClosedCards, DeviceClosedCardsRead, DeviceWakeWordCardClose,
};

use super::read_failed;
use crate::once_stored;
use crate::storage::{DeviceStore, now};

/// The answer to a message about the closed cards. None: it is another message.
pub(super) async fn answer(
    store: &DeviceStore,
    message: &Envelope,
) -> Option<Option<DeviceCopyReply>> {
    let closed = if let Some(Ok(close)) = message.decode::<DeviceCardClose>() {
        once_stored(store, store.close_card(&close.card_name, now())).await
    } else if let Some(Ok(close)) = message.decode::<DeviceWakeWordCardClose>() {
        let closed = store.close_wake_word_card(&close.wake_word_phrase, now());
        once_stored(store, closed).await
    } else if message.is::<DeviceClosedCardsRead>() {
        Ok(())
    } else {
        return None;
    };
    Some(match closed.and_then(|()| closed_cards(store)) {
        Ok(cards) => DeviceCopyReply::of(&cards),
        Err(error) => read_failed(&error),
    })
}

fn closed_cards(store: &DeviceStore) -> Result<DeviceClosedCards, PortError> {
    Ok(DeviceClosedCards {
        card_names: store.closed_card_names()?,
        wake_word_phrases: store.closed_wake_word_phrases()?,
    })
}
