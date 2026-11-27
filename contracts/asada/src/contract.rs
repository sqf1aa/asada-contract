use soroban_sdk::{
    contract, contractimpl, panic_with_error, token, Address, BytesN, ContractExecutable, Env,
    String, Vec,
};

use crate::{
    errors::Error,
    events::*,
    storage::{self, DataKey},
    tariff,
    types::*,
};

/// Number of unpaid bills from which service can be suspended.
pub const MAX_UNPAID_BILLS: u32 = 2;
/// Maximum number of bills that can be paid in one `pay_bills` call.
pub const MAX_BATCH: u32 = 12;
/// Maximum page size for list queries.
pub const MAX_PAGE: u32 = 50;
/// Maximum voting window for a proposal, in days.
pub const MAX_VOTING_DAYS: u64 = 60;
/// Seconds per day.
pub const DAY: u64 = 86_400;

#[contract]
pub struct AsadaContract;

#[contractimpl]
impl AsadaContract {
    /// Creates the ASADA with its board (admin), the billing token and the initial tariff.
    pub fn __constructor(env: Env, admin: Address, token: Address, tariff: Tariff) {
        if let Err(e) = tariff::validate_tariff(&tariff) {
            panic_with_error!(&env, e);
        }
        storage::set_admin(&env, &admin);
        storage::set_token(&env, &token);
        storage::set_tariff(&env, &tariff);
        storage::set_stats(&env, &Stats::default());
        storage::set_paused(&env, false);
    }

