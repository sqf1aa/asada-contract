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

