//! Contract events. Every state change emits one so a frontend or indexer
//! can rebuild a public history of the ASADA.

use soroban_sdk::{contractevent, Address, BytesN, String};

use crate::types::{Category, IncidentKind, IncidentStatus, ProposalStatus};

// --- Administration ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferProposed {
    #[topic]
    pub current: Address,
    pub pending: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferred {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseChanged {
    pub paused: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Upgraded {
    pub wasm_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TariffUpdated {
    pub base_fee: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReaderUpdated {
    #[topic]
    pub reader: Address,
    pub authorized: bool,
}

// --- Subscribers ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubscriberRegistered {
    #[topic]
    pub account: Address,
    pub meter_id: String,
    pub category: Category,
}

