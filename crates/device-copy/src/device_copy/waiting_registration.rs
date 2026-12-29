//! The registration of a household device that waits for an admin. The page
//! announces the device again with it; the core only keeps it.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::PortError;
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceWaitingRegistration, DeviceWaitingRegistrationForget, DeviceWaitingRegistrationRead,
    DeviceWaitingRegistrationSave, WaitingRegistration,
};

use super::read_failed;
use crate::storage::DeviceStore;

/// The answer to a message about the registration that waits. None: it is
/// another message. It is the same on a device that is not signed in, and on one
/// that home removed.
pub(super) async fn answer(
    store: &DeviceStore,
    message: &Envelope,
) -> Option<Option<DeviceCopyReply>> {
    let kept = if let Some(Ok(save)) = message.decode::<DeviceWaitingRegistrationSave>() {
        let registration = WaitingRegistration {
            waiting_token: save.waiting_token,
            device_name: save.device_name,
            room_name: save.room_name,
        };
        let kept = store.keep_waiting_registration(&registration).await;
        kept.map(|()| Some(registration))
    } else if message.is::<DeviceWaitingRegistrationForget>() {
        store.forget_waiting_registration().await.map(|()| None)
    } else if message.is::<DeviceWaitingRegistrationRead>() {
        store.waiting_registration()
    } else {
        return None;
    };
    Some(reply(kept))
}

fn reply(kept: Result<Option<WaitingRegistration>, PortError>) -> Option<DeviceCopyReply> {
    match kept {
        Ok(registration) => DeviceCopyReply::of(&DeviceWaitingRegistration { registration }),
        Err(error) => read_failed(&error),
    }
}
