//! Noble-Net Rust Edition (v4.0.0 Singularity — AI/ML Auto-Apply + 5-Theme Linux TUI + 20 Frontier Engines)

pub mod aether;
pub mod ai_autoapply;
pub mod cascade;
pub mod cli;
pub mod dash;
pub mod decoy;
pub mod dns;
pub mod frontier_echelon1;
pub mod frontier_echelon2;
pub mod frontier_echelon3;
pub mod frontier_echelon4;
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
pub mod theme;
pub mod tui;
pub mod turbo;
pub mod xdp;
pub mod zram;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PHASE: &str = "v4.0.0 Singularity (AI Auto-Apply + 5-Theme Linux TUI + 20 Frontier Engines I-IV)";
