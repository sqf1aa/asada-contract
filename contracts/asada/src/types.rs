use soroban_sdk::{contracttype, Address, String};

/// Subscriber tariff category.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Category {
    /// Regular household.
    Residential,
    /// Businesses: corner stores, small restaurants, lodging, car washes...
    Commercial,
    /// Low-income households (social discount).
    Social,
}

/// ASADA tariff. All amounts are in the token's smallest unit
/// (e.g. stroops when the token is XLM: 1 XLM = 10_000_000 stroops).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tariff {
    /// Fixed monthly charge (service availability).
    pub base_fee: i128,
    /// Upper limit of block 1 in m³ (e.g. 15 m³).
    pub tier1_limit: u32,
    /// Price per m³ in block 1 (basic consumption).
    pub tier1_price: i128,
    /// Upper limit of block 2 in m³ (e.g. 40 m³).
    pub tier2_limit: u32,
    /// Price per m³ in block 2.
    pub tier2_price: i128,
    /// Price per m³ above block 2 (discourages waste).
    pub tier3_price: i128,
    /// Commercial multiplier in bps (15_000 = 1.5x).
    pub commercial_multiplier_bps: u32,
    /// Social tariff discount in bps (5_000 = 50%).
    pub social_discount_bps: u32,
    /// Late fee in bps (1_000 = 10%).
    pub late_fee_bps: u32,
    /// Days to pay a bill before the late fee applies.
    pub due_days: u64,
    /// Max amount the board can spend per incident without a vote.
    pub emergency_limit: i128,
    /// Minimum share of active subscribers that must vote (bps).
    pub quorum_bps: u32,
}

/// Subscriber data.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Subscriber {
    pub account: Address,
    pub meter_id: String,
    pub category: Category,
    /// Registration order (0-based). Used for voter snapshots.
    pub index: u32,
    pub last_reading: u32,
    pub last_period: u32,
    pub bill_count: u32,
    pub unpaid_bills: u32,
    pub debt: i128,
    pub active: bool,
    pub suspended: bool,
    pub registered_at: u64,
}

/// Monthly water bill.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bill {
    pub account: Address,
    /// Period in YYYYMM format (e.g. 202611).
    pub period: u32,
    pub previous_reading: u32,
    pub current_reading: u32,
    pub consumption: u32,
    pub amount: i128,
    /// Late fee rate frozen at issuance, so tariff changes are never retroactive.
    pub late_fee_bps: u32,
    pub issued_at: u64,
    pub due_at: u64,
    pub paid: bool,
    pub paid_amount: i128,
    pub paid_at: u64,
    pub paid_by: Option<Address>,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IncidentKind {
    Leak,
    Outage,
    WaterQuality,
    LowPressure,
    Other,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IncidentStatus {
    Open,
    InProgress,
    Resolved,
}

/// Public report of a problem in the water system.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Incident {
    pub id: u32,
    pub reporter: Address,
    pub kind: IncidentKind,
    pub description: String,
    pub status: IncidentStatus,
    pub created_at: u64,
    pub resolved_at: u64,
    pub resolution_note: String,
    pub spent: i128,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalStatus {
    Active,
    Approved,
    Rejected,
    Executed,
    Cancelled,
}

/// Community fund spending proposal (e.g. buying pipes, chlorine, a pump).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    pub id: u32,
    pub proposer: Address,
    pub recipient: Address,
    pub amount: i128,
    pub description: String,
    pub votes_for: u32,
    pub votes_against: u32,
    pub required_votes: u32,
    /// Only subscribers with `index < eligible_voters` can vote (snapshot at creation).
    pub eligible_voters: u32,
    pub created_at: u64,
    pub deadline: u64,
    pub status: ProposalStatus,
}

/// Public ASADA statistics.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    pub total_billed: i128,
    pub total_collected: i128,
    pub total_late_fees: i128,
    pub total_donations: i128,
    pub total_spent: i128,
    pub total_consumption_m3: u64,
    pub bills_issued: u32,
    pub bills_paid: u32,
}
