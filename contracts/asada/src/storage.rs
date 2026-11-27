//! Storage layout and typed accessors.
//!
//! - **Instance** storage holds small, global config and counters.
//! - **Persistent** storage holds per-entity records. Lists are stored as
//!   indexed entries (`SubscriberAt(i)`, `BillPeriodAt(account, i)`) instead of
//!   a single growing `Vec`, so no entry grows without bound.

use soroban_sdk::{contracttype, Address, Env, IntoVal, String, TryFromVal, Val};

use crate::{
    errors::Error,
    types::{Bill, Incident, Proposal, Stats, Subscriber, Tariff},
};

const DAY_IN_LEDGERS: u32 = 17_280;
const INSTANCE_TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const INSTANCE_TTL_EXTEND: u32 = 120 * DAY_IN_LEDGERS;
const PERSISTENT_TTL_THRESHOLD: u32 = 60 * DAY_IN_LEDGERS;
const PERSISTENT_TTL_EXTEND: u32 = 365 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    // Instance
    Admin,
    PendingAdmin,
    Token,
    Tariff,
    Stats,
    Paused,
    SubscriberCount,
    ActiveSubscriberCount,
    IncidentCount,
    ProposalCount,
    // Persistent
    Reader(Address),
    Subscriber(Address),
    SubscriberAt(u32),
    Meter(String),
    Bill(Address, u32),
    BillPeriodAt(Address, u32),
    Incident(u32),
    Proposal(u32),
    Vote(u32, Address),
}

// ---------------------------------------------------------------------------
// Generic helpers
// ---------------------------------------------------------------------------

pub fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND);
}

pub fn read<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    let value = env.storage().persistent().get(key);
    if value.is_some() {
        extend(env, key);
    }
    value
}

pub fn write<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    env.storage().persistent().set(key, value);
    extend(env, key);
}

pub fn has(env: &Env, key: &DataKey) -> bool {
    env.storage().persistent().has(key)
}

pub fn remove(env: &Env, key: &DataKey) {
    env.storage().persistent().remove(key);
}

fn extend(env: &Env, key: &DataKey) {
    env.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND);
}

fn get_instance<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    env.storage().instance().get(key)
}

fn set_instance<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    env.storage().instance().set(key, value);
    extend_instance(env);
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

pub fn admin(env: &Env) -> Address {
    get_instance(env, &DataKey::Admin).unwrap()
}

pub fn set_admin(env: &Env, admin: &Address) {
    set_instance(env, &DataKey::Admin, admin);
}

/// Loads the admin and requires its signature.
pub fn require_admin(env: &Env) -> Address {
    let admin = admin(env);
    admin.require_auth();
    extend_instance(env);
    admin
}

pub fn pending_admin(env: &Env) -> Option<Address> {
    get_instance(env, &DataKey::PendingAdmin)
}

pub fn set_pending_admin(env: &Env, admin: &Address) {
    set_instance(env, &DataKey::PendingAdmin, admin);
}

pub fn clear_pending_admin(env: &Env) {
    env.storage().instance().remove(&DataKey::PendingAdmin);
}

pub fn token(env: &Env) -> Address {
    get_instance(env, &DataKey::Token).unwrap()
}

pub fn set_token(env: &Env, token: &Address) {
    set_instance(env, &DataKey::Token, token);
}

pub fn tariff(env: &Env) -> Tariff {
    get_instance(env, &DataKey::Tariff).unwrap()
}

pub fn set_tariff(env: &Env, tariff: &Tariff) {
    set_instance(env, &DataKey::Tariff, tariff);
}

pub fn stats(env: &Env) -> Stats {
    get_instance(env, &DataKey::Stats).unwrap_or_default()
}

pub fn set_stats(env: &Env, stats: &Stats) {
    set_instance(env, &DataKey::Stats, stats);
}

pub fn is_paused(env: &Env) -> bool {
    get_instance(env, &DataKey::Paused).unwrap_or(false)
}

pub fn set_paused(env: &Env, paused: bool) {
    set_instance(env, &DataKey::Paused, &paused);
}

pub fn require_not_paused(env: &Env) -> Result<(), Error> {
    if is_paused(env) {
        Err(Error::ContractPaused)
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Counters
// ---------------------------------------------------------------------------

pub fn counter(env: &Env, key: &DataKey) -> u32 {
    get_instance(env, key).unwrap_or(0)
}

pub fn set_counter(env: &Env, key: &DataKey, value: u32) {
    set_instance(env, key, &value);
}

/// Increments a counter and returns the new value (ids start at 1).
pub fn next_id(env: &Env, key: &DataKey) -> Result<u32, Error> {
    let id = counter(env, key).checked_add(1).ok_or(Error::Overflow)?;
    set_counter(env, key, id);
    Ok(id)
}

pub fn increment_active(env: &Env) {
    let n = counter(env, &DataKey::ActiveSubscriberCount);
    set_counter(env, &DataKey::ActiveSubscriberCount, n + 1);
}

pub fn decrement_active(env: &Env) {
    let n = counter(env, &DataKey::ActiveSubscriberCount);
    set_counter(env, &DataKey::ActiveSubscriberCount, n.saturating_sub(1));
}

// ---------------------------------------------------------------------------
// Entities
// ---------------------------------------------------------------------------

pub fn is_reader(env: &Env, reader: &Address) -> bool {
    read(env, &DataKey::Reader(reader.clone())).unwrap_or(false)
}

pub fn subscriber(env: &Env, account: &Address) -> Result<Subscriber, Error> {
    read(env, &DataKey::Subscriber(account.clone())).ok_or(Error::SubscriberNotFound)
}

pub fn save_subscriber(env: &Env, sub: &Subscriber) {
    write(env, &DataKey::Subscriber(sub.account.clone()), sub);
}

pub fn bill(env: &Env, account: &Address, period: u32) -> Result<Bill, Error> {
    read(env, &DataKey::Bill(account.clone(), period)).ok_or(Error::BillNotFound)
}

pub fn save_bill(env: &Env, bill: &Bill) {
    write(env, &DataKey::Bill(bill.account.clone(), bill.period), bill);
}

pub fn incident(env: &Env, id: u32) -> Result<Incident, Error> {
    read(env, &DataKey::Incident(id)).ok_or(Error::IncidentNotFound)
}

pub fn save_incident(env: &Env, incident: &Incident) {
    write(env, &DataKey::Incident(incident.id), incident);
}

pub fn proposal(env: &Env, id: u32) -> Result<Proposal, Error> {
    read(env, &DataKey::Proposal(id)).ok_or(Error::ProposalNotFound)
}

pub fn save_proposal(env: &Env, proposal: &Proposal) {
    write(env, &DataKey::Proposal(proposal.id), proposal);
}
