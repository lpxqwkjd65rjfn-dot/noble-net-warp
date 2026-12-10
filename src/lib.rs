//! Noble-Net Rust Edition (v2.0.0 — Full VPS Optimizer + 10 Frontier Engines Echelon I & II)

pub mod aether;
pub mod cascade;
pub mod cli;
pub mod dash;
pub mod decoy;
pub mod frontier_echelon1;
pub mod frontier_echelon2;
pub mod json;
pub mod metrics;
pub mod mtu;
pub mod noise;
pub mod ping;
pub mod redteam;
pub mod stealth;
pub mod sys;
pub mod sysctl_tune;
pub mod tui;
pub mod turbo;
pub mod xdp;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PHASE: &str = "v2.0.0 Transcendent Frontier (Echelon I + II, 10 Engines)";
