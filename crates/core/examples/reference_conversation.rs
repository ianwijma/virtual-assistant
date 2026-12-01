//! Prints the reference conversation, one line per step.
//!
//! Run it with `cargo run -p heem-core --example reference_conversation`.

use futures::executor::block_on;
use heem_core::fakes::reference_conversation;
use heem_protocol::reference::Step;

fn line(arrow: &str, envelope: &heem_protocol::Envelope) -> String {
    let re = envelope
        .re
        .map(|re| format!(" re={}", re.0))
        .unwrap_or_default();
    format!(
        "{arrow} {} id={}{re} {}",
        envelope.kind, envelope.id.0, envelope.body
    )
}

fn main() {
    let run = block_on(reference_conversation()).expect("the reference conversation runs");
    for step in &run.steps {
        match step {
            Step::Device { envelope } => println!("{}", line("→", envelope)),
            Step::Server { envelope } => println!("{}", line("←", envelope)),
            Step::Disconnected => println!("-- disconnected --"),
            Step::Reconnected => println!("-- reconnected --"),
        }
    }
}
