//! Echo cancelling. The canceller lives in the `heem-echo` crate, which the
//! phone builds too; the tests stay here, next to the speech models they use.

pub use heem_echo::*;

#[cfg(test)]
mod tests;
