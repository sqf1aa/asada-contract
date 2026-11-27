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

    // ------------------------------------------------------------------
    // Administration
    // ------------------------------------------------------------------

    /// Step 1 of the admin handover: the current board nominates a new admin.
    pub fn propose_admin(env: Env, new_admin: Address) {
        let current = storage::require_admin(&env);
        storage::set_pending_admin(&env, &new_admin);
        AdminTransferProposed {
            current,
            pending: new_admin,
        }
        .publish(&env);
    }

    /// Step 2 of the admin handover: the nominee accepts. Prevents handing the
    /// contract to a mistyped or inaccessible address.
    pub fn accept_admin(env: Env) -> Result<(), Error> {
        let pending = storage::pending_admin(&env).ok_or(Error::NoPendingAdmin)?;
        pending.require_auth();
        storage::set_admin(&env, &pending);
        storage::clear_pending_admin(&env);
        AdminTransferred { new_admin: pending }.publish(&env);
        Ok(())
    }

    /// Emergency stop for all token movements (payments, donations, expenses).
    pub fn set_paused(env: Env, paused: bool) {
        storage::require_admin(&env);
        storage::set_paused(&env, paused);
        PauseChanged { paused }.publish(&env);
    }

    /// Replaces the contract code while keeping its storage and address.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        storage::require_admin(&env);
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(new_wasm_hash.clone()));
        Upgraded {
            wasm_hash: new_wasm_hash,
        }
        .publish(&env);
    }

    /// Updates the tariff (e.g. after approval by ARESEP, the national regulator).
    /// Existing bills keep the conditions they were issued with.
    pub fn update_tariff(env: Env, tariff: Tariff) -> Result<(), Error> {
        storage::require_admin(&env);
        tariff::validate_tariff(&tariff)?;
        storage::set_tariff(&env, &tariff);
        TariffUpdated {
            base_fee: tariff.base_fee,
        }
        .publish(&env);
        Ok(())
    }

    /// Authorizes a plumber / meter reader.
    pub fn add_reader(env: Env, reader: Address) {
        storage::require_admin(&env);
        storage::write(&env, &DataKey::Reader(reader.clone()), &true);
        ReaderUpdated {
            reader,
            authorized: true,
        }
        .publish(&env);
    }

    /// Revokes a plumber / meter reader.
    pub fn remove_reader(env: Env, reader: Address) {
        storage::require_admin(&env);
        storage::remove(&env, &DataKey::Reader(reader.clone()));
        ReaderUpdated {
            reader,
            authorized: false,
        }
        .publish(&env);
    }

    // ------------------------------------------------------------------
    // Subscribers
    // ------------------------------------------------------------------

    /// Registers a new subscriber with a unique meter id and initial reading.
    pub fn register_subscriber(
        env: Env,
        account: Address,
        meter_id: String,
        category: Category,
        initial_reading: u32,
    ) -> Result<(), Error> {
        storage::require_admin(&env);
        if storage::has(&env, &DataKey::Subscriber(account.clone())) {
            return Err(Error::SubscriberAlreadyExists);
        }
        if meter_id.is_empty() {
            return Err(Error::EmptyMeterId);
        }
        let meter_key = DataKey::Meter(meter_id.clone());
        if storage::has(&env, &meter_key) {
            return Err(Error::MeterAlreadyRegistered);
        }

