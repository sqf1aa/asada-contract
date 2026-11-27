//! # ASADA Transparente
//!
//! Smart contract for the transparent management of an ASADA
//! (community-run rural water association) in Costa Rica.
//!
//! ## Features
//! - Subscriber registry with unique meters (residential, commercial, social tariff).
//! - Meter readings submitted by authorized meter readers.
//! - Automatic billing with an increasing block (tiered) tariff.
//! - Single and batch bill payments in a token (XLM / USDC) with late fees.
//! - Rule-based service suspension and reconnection (no favoritism).
//! - Public incident reports (leaks, outages, water quality).
//! - Community fund expenses approved by subscriber vote (with voter snapshot and quorum).
//! - Capped emergency expenses tied to an open incident.
//! - Donations to the community fund (e.g. municipal grants).
//! - Public stats: total billed, collected, donated and spent.
//!
//! ## Security
//! - Typed errors (`Result<_, Error>`) for every failure path.
//! - Two-step admin transfer, emergency pause and upgradeable WASM.
//! - Checked arithmetic and checks-effects-interactions on token transfers.
//! - Bounded storage: lists are stored as indexed entries and read with pagination.
#![no_std]

mod contract;
mod errors;
mod events;
mod storage;
mod tariff;
mod types;

pub use contract::{AsadaContract, AsadaContractClient};
pub use errors::Error;
pub use types::*;

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod test;
