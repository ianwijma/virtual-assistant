//! When a personal web app hears the wake word, as its person chose.

use heem_bridge::relay::DeviceCopyReply;
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceWebAppListening, DeviceWebAppListeningChoose, DeviceWebAppListeningRead,
};

use super::read_failed;
use crate::once_stored;
use crate::storage::{DeviceStore, now};

/// The answer to a message about it. None: it is another message.
pub(super) async fn answer(
    store: &DeviceStore,
    message: &Envelope,
) -> Option<Option<DeviceCopyReply>> {
    let kept = if let Some(Ok(choice)) = message.decode::<DeviceWebAppListeningChoose>() {
        let kept = store.keep_web_app_listens_in_view(choice.while_page_in_view, now());
        once_stored(store, kept).await
    } else if message.is::<DeviceWebAppListeningRead>() {
        Ok(())
    } else {
        return None;
    };
    Some(match kept.and_then(|()| store.web_app_listens_in_view()) {
        Ok(while_page_in_view) => {
            DeviceCopyReply::of(&DeviceWebAppListening { while_page_in_view })
        }
        Err(error) => read_failed(&error),
    })
}
