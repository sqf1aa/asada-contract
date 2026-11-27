use soroban_sdk::contracterror;

/// Every way a contract call can fail. Codes are stable and part of the public API.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    // --- Access control (1xx) ---
    NotAuthorized = 100,
    NoPendingAdmin = 101,
    ContractPaused = 102,

    // --- Subscribers (2xx) ---
    SubscriberAlreadyExists = 200,
    SubscriberNotFound = 201,
    SubscriberInactive = 202,
    MeterAlreadyRegistered = 203,
    EmptyMeterId = 204,

    // --- Billing (3xx) ---
    InvalidReading = 300,
    InvalidPeriod = 301,
    BillAlreadyExists = 302,
    BillNotFound = 303,
    BillAlreadyPaid = 304,
    InvalidTariff = 305,
    BatchTooLarge = 306,
    EmptyBatch = 307,

    // --- Service (4xx) ---
    NotEnoughUnpaidBills = 400,
    HasPendingDebt = 401,
    AlreadySuspended = 402,
    NotSuspended = 403,

    // --- Incidents (5xx) ---
    IncidentNotFound = 500,
    IncidentAlreadyResolved = 501,
    EmergencyLimitExceeded = 502,

    // --- Governance (6xx) ---
    ProposalNotFound = 600,
    ProposalNotActive = 601,
    VotingClosed = 602,
    VotingStillOpen = 603,
    AlreadyVoted = 604,
    NotEligibleToVote = 605,
    ProposalNotApproved = 606,
    InvalidDuration = 607,

    // --- Funds & validation (7xx) ---
    InsufficientFunds = 700,
    InvalidAmount = 701,
    EmptyDescription = 702,
    Overflow = 703,
}
