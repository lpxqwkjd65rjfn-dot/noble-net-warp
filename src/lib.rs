//! Noble-Net Rust Edition (v2.1.0 — 100% Bash Parity + AETHER-Q + 10 Frontier Engines)

pub mod aether;
pub mod cascade;
pub mod cli;
pub mod dash;
pub mod decoy;
pub mod dns;
pub mod frontier_echelon1;
pub mod frontier_echelon2;
pub mod irq;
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
pub mod zram;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PHASE: &str = "v2.1.0 Complete Parity + Frontier (DNS/ZRAM/IRQ + AETHER-Q + 10 Engines)";
