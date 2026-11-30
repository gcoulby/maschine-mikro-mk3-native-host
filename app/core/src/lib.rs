//! mikro-core: Maschine Mikro MK3 native-mode driver and mapping engine.
//! Protocol reference: docs/protocol.md in the repository root.

pub mod config;
pub mod device;
pub mod display;
pub mod font5x7;
pub mod music;
pub mod perform;
pub mod session;
pub mod engine;
pub mod keys;
pub mod midi;
pub mod procs;
pub mod protocol;
pub mod runtime;

pub use config::Config;
pub use runtime::{Emit, Runtime, StatusInfo, UiEvent};
