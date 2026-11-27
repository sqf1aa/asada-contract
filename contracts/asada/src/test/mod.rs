//! Integration tests for the ASADA contract, grouped by feature.

mod admin;
mod billing;
mod governance;
mod incidents;
mod integration;
mod pricing;
mod service;
mod subscribers;

use crate::{AsadaContract, AsadaContractClient, Category, Tariff};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, String,
};

pub const START: u64 = 1_795_000_000; // approx. Nov 2026
pub const DAY: u64 = 86_400;

pub struct Setup<'a> {
    pub env: Env,
    pub client: AsadaContractClient<'a>,
    pub token: TokenClient<'a>,
    pub token_admin: StellarAssetClient<'a>,
    pub admin: Address,
    pub reader: Address,
}

pub fn tariff() -> Tariff {
    Tariff {
        base_fee: 1_000,
        tier1_limit: 15,
        tier1_price: 100,
        tier2_limit: 40,
        tier2_price: 200,
        tier3_price: 500,
        commercial_multiplier_bps: 15_000, // 1.5x
        social_discount_bps: 5_000,        // 50%
        late_fee_bps: 1_000,               // 10%
        due_days: 15,
        emergency_limit: 50_000,
        quorum_bps: 3_000, // 30% of active subscribers
    }
}

pub fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = START);

