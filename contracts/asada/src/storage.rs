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

