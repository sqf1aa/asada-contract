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

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CategoryChanged {
    #[topic]
    pub account: Address,
    pub category: Category,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubscriberDeactivated {
    #[topic]
    pub account: Address,
}

// --- Billing ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillIssued {
    #[topic]
    pub account: Address,
    pub period: u32,
    pub consumption: u32,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillPaid {
    #[topic]
    pub account: Address,
    pub period: u32,
    pub amount: i128,
    pub late_fee: i128,
    pub payer: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DonationReceived {
    #[topic]
    pub donor: Address,
    pub amount: i128,
}

// --- Service ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceSuspended {
    #[topic]
    pub account: Address,
    pub unpaid_bills: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceReconnected {
    #[topic]
    pub account: Address,
}

// --- Incidents ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IncidentReported {
    #[topic]
    pub id: u32,
    pub kind: IncidentKind,
    pub reporter: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IncidentUpdated {
    #[topic]
    pub id: u32,
    pub status: IncidentStatus,
}

// --- Governance & funds ---

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalCreated {
    #[topic]
    pub id: u32,
    pub amount: i128,
    pub recipient: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoteCast {
    #[topic]
    pub id: u32,
    pub voter: Address,
    pub support: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalFinalized {
    #[topic]
    pub id: u32,
    pub status: ProposalStatus,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FundsSpent {
    #[topic]
    pub recipient: Address,
    pub amount: i128,
    pub proposal_id: Option<u32>,
    pub incident_id: Option<u32>,
}
