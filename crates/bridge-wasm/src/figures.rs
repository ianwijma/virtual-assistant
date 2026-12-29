//! The figures of the assistants in the web app. The work itself is
//! `heem_device_copy::figure_updates`, which says why a download that stalls
//! holds nothing up. Here it gets the browser's own `fetch`: a download that is
//! dropped ends its request.

use std::sync::Arc;

use heem_device_copy::{DeviceCopy, FigureQueue, figure_updates};
use heem_device_store::DeviceStore;

use crate::home_fetch::FetchedFiles;

/// Start the work. Give the queue every message of home.
pub fn start(store: &DeviceStore, copy: &DeviceCopy) -> Arc<FigureQueue> {
    let (queue, work) = figure_updates(store, copy.figure_notice(), {
        let store = store.clone();
        move |sign_in| FetchedFiles::new(store.clone(), sign_in.clone())
    });
    wasm_bindgen_futures::spawn_local(work);
    // The browser has no threads, so `Send` and `Sync` do not matter.
    #[allow(clippy::arc_with_non_send_sync)]
    let queue = Arc::new(queue);
    copy.signed_in_notice().set({
        let queue = queue.clone();
        move |()| queue.on_sign_in_kept()
    });
    queue
}
