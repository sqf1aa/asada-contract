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

        let index = storage::counter(&env, &DataKey::SubscriberCount);
        let sub = Subscriber {
            account: account.clone(),
            meter_id: meter_id.clone(),
            category,
            index,
            last_reading: initial_reading,
            last_period: 0,
            bill_count: 0,
            unpaid_bills: 0,
            debt: 0,
            active: true,
            suspended: false,
            registered_at: env.ledger().timestamp(),
        };
        storage::save_subscriber(&env, &sub);
        storage::write(&env, &meter_key, &account);
        storage::write(&env, &DataKey::SubscriberAt(index), &account);
        storage::set_counter(&env, &DataKey::SubscriberCount, index + 1);
        storage::increment_active(&env);

        SubscriberRegistered {
            account,
            meter_id,
            category,
        }
        .publish(&env);
        Ok(())
    }

    /// Changes a subscriber's tariff category (e.g. moves to social tariff).
    pub fn update_category(env: Env, account: Address, category: Category) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut sub = storage::subscriber(&env, &account)?;
        sub.category = category;
        storage::save_subscriber(&env, &sub);
        CategoryChanged { account, category }.publish(&env);
        Ok(())
    }

    /// Deactivates a subscriber (only without debt) and frees the meter id so it
    /// can be assigned to a new owner (e.g. when a house is sold).
    pub fn deactivate_subscriber(env: Env, account: Address) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut sub = storage::subscriber(&env, &account)?;
        if !sub.active {
            return Err(Error::SubscriberInactive);
        }
        if sub.debt > 0 {
            return Err(Error::HasPendingDebt);
        }
        sub.active = false;
        storage::save_subscriber(&env, &sub);
        storage::remove(&env, &DataKey::Meter(sub.meter_id.clone()));
        if !sub.suspended {
            storage::decrement_active(&env);
        }
        SubscriberDeactivated { account }.publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Readings and billing
    // ------------------------------------------------------------------

    /// An authorized reader records a meter reading and a bill is issued.
    /// Returns the bill amount.
    pub fn record_reading(
        env: Env,
        reader: Address,
        account: Address,
        period: u32,
        reading: u32,
    ) -> Result<i128, Error> {
        reader.require_auth();
        if reader != storage::admin(&env) && !storage::is_reader(&env, &reader) {
            return Err(Error::NotAuthorized);
        }
        tariff::validate_period(period)?;

        let mut sub = storage::subscriber(&env, &account)?;
        if !sub.active {
            return Err(Error::SubscriberInactive);
        }
        if period <= sub.last_period {
            return Err(Error::InvalidPeriod);
        }
        if storage::has(&env, &DataKey::Bill(account.clone(), period)) {
            return Err(Error::BillAlreadyExists);
        }
        if reading < sub.last_reading {
            return Err(Error::InvalidReading);
        }

        let t = storage::tariff(&env);
        let consumption = reading - sub.last_reading;
        let amount = tariff::bill_amount(&t, sub.category, consumption)?;
        let now = env.ledger().timestamp();

        let bill = Bill {
            account: account.clone(),
            period,
            previous_reading: sub.last_reading,
            current_reading: reading,
            consumption,
            amount,
            late_fee_bps: t.late_fee_bps,
            issued_at: now,
            due_at: now + t.due_days * DAY,
            paid: false,
            paid_amount: 0,
            paid_at: 0,
            paid_by: None,
        };
        storage::save_bill(&env, &bill);
        storage::write(
            &env,
            &DataKey::BillPeriodAt(account.clone(), sub.bill_count),
            &period,
        );

        sub.last_reading = reading;
        sub.last_period = period;
        sub.bill_count += 1;
        sub.unpaid_bills += 1;
        sub.debt = sub.debt.checked_add(amount).ok_or(Error::Overflow)?;
        storage::save_subscriber(&env, &sub);

        let mut stats = storage::stats(&env);
        stats.total_billed = stats
            .total_billed
            .checked_add(amount)
            .ok_or(Error::Overflow)?;
        stats.total_consumption_m3 += consumption as u64;
        stats.bills_issued += 1;
        storage::set_stats(&env, &stats);

        BillIssued {
            account,
            period,
            consumption,
            amount,
        }
        .publish(&env);
        Ok(amount)
    }

    /// Pays a bill. Anyone can pay on behalf of a subscriber (e.g. a relative).
    /// Overdue bills include the late fee. Returns the total paid.
    pub fn pay_bill(
        env: Env,
        payer: Address,
        account: Address,
        period: u32,
    ) -> Result<i128, Error> {
        payer.require_auth();
        storage::require_not_paused(&env)?;
        let total = settle_bill(&env, &payer, &account, period)?;
        collect(&env, &payer, total);
        Ok(total)
    }

    /// Pays several bills of the same subscriber with a single token transfer.
    /// Returns the total paid.
    pub fn pay_bills(
        env: Env,
        payer: Address,
        account: Address,
        periods: Vec<u32>,
    ) -> Result<i128, Error> {
        payer.require_auth();
        storage::require_not_paused(&env)?;
        if periods.is_empty() {
            return Err(Error::EmptyBatch);
        }
        if periods.len() > MAX_BATCH {
            return Err(Error::BatchTooLarge);
        }
        let mut total: i128 = 0;
        for period in periods.iter() {
            let paid = settle_bill(&env, &payer, &account, period)?;
            total = total.checked_add(paid).ok_or(Error::Overflow)?;
        }
        collect(&env, &payer, total);
        Ok(total)
    }

    /// Donation to the community fund (e.g. a municipal or NGO grant).
    pub fn donate(env: Env, donor: Address, amount: i128) -> Result<(), Error> {
        donor.require_auth();
        storage::require_not_paused(&env)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let mut stats = storage::stats(&env);
        stats.total_donations = stats
            .total_donations
            .checked_add(amount)
            .ok_or(Error::Overflow)?;
        storage::set_stats(&env, &stats);
        collect(&env, &donor, amount);
        DonationReceived { donor, amount }.publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Service
    // ------------------------------------------------------------------

    /// Suspends service for a delinquent subscriber (2+ unpaid bills).
    pub fn suspend_service(env: Env, account: Address) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut sub = storage::subscriber(&env, &account)?;
        if !sub.active {
            return Err(Error::SubscriberInactive);
        }
        if sub.suspended {
            return Err(Error::AlreadySuspended);
        }
        if sub.unpaid_bills < MAX_UNPAID_BILLS {
            return Err(Error::NotEnoughUnpaidBills);
        }
        sub.suspended = true;
        storage::save_subscriber(&env, &sub);
        storage::decrement_active(&env);
        ServiceSuspended {
            account,
            unpaid_bills: sub.unpaid_bills,
        }
        .publish(&env);
        Ok(())
    }

    /// Reconnects service once the subscriber is fully paid up.
    pub fn reconnect_service(env: Env, account: Address) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut sub = storage::subscriber(&env, &account)?;
        if !sub.suspended {
            return Err(Error::NotSuspended);
        }
        if sub.unpaid_bills > 0 {
            return Err(Error::HasPendingDebt);
        }
        sub.suspended = false;
        storage::save_subscriber(&env, &sub);
        storage::increment_active(&env);
        ServiceReconnected { account }.publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Incidents
    // ------------------------------------------------------------------

    /// Any active subscriber can report a leak, outage or water quality issue.
    pub fn report_incident(
        env: Env,
        reporter: Address,
        kind: IncidentKind,
        description: String,
    ) -> Result<u32, Error> {
        reporter.require_auth();
        let sub = storage::subscriber(&env, &reporter)?;
        if !sub.active {
            return Err(Error::SubscriberInactive);
        }
        if description.is_empty() {
            return Err(Error::EmptyDescription);
        }
        let id = storage::next_id(&env, &DataKey::IncidentCount)?;
        storage::save_incident(
            &env,
            &Incident {
                id,
                reporter: reporter.clone(),
                kind,
                description,
                status: IncidentStatus::Open,
                created_at: env.ledger().timestamp(),
                resolved_at: 0,
                resolution_note: String::from_str(&env, ""),
                spent: 0,
            },
        );
        IncidentReported { id, kind, reporter }.publish(&env);
        Ok(id)
    }

    /// The board marks an incident as in progress.
    pub fn start_incident(env: Env, id: u32) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut inc = open_incident(&env, id)?;
        inc.status = IncidentStatus::InProgress;
        storage::save_incident(&env, &inc);
        IncidentUpdated {
            id,
            status: inc.status,
        }
        .publish(&env);
        Ok(())
    }

    /// The board closes an incident with a public resolution note.
    pub fn resolve_incident(env: Env, id: u32, note: String) -> Result<(), Error> {
        storage::require_admin(&env);
        if note.is_empty() {
            return Err(Error::EmptyDescription);
        }
        let mut inc = open_incident(&env, id)?;
        inc.status = IncidentStatus::Resolved;
        inc.resolved_at = env.ledger().timestamp();
        inc.resolution_note = note;
        storage::save_incident(&env, &inc);
        IncidentUpdated {
            id,
            status: inc.status,
        }
        .publish(&env);
        Ok(())
    }

    /// Emergency expense (e.g. fixing a broken main) without waiting for a vote,
    /// capped by `emergency_limit` per incident and tied to an unresolved incident.
    pub fn emergency_expense(
        env: Env,
        incident_id: u32,
        recipient: Address,
        amount: i128,
    ) -> Result<(), Error> {
        storage::require_admin(&env);
        storage::require_not_paused(&env)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let mut inc = open_incident(&env, incident_id)?;
        let spent = inc.spent.checked_add(amount).ok_or(Error::Overflow)?;
        if spent > storage::tariff(&env).emergency_limit {
            return Err(Error::EmergencyLimitExceeded);
        }
        inc.spent = spent;
        storage::save_incident(&env, &inc);
        spend(&env, &recipient, amount)?;
        FundsSpent {
            recipient,
            amount,
            proposal_id: None,
            incident_id: Some(incident_id),
        }
        .publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Spending proposals and community voting
    // ------------------------------------------------------------------

    /// The board proposes a fund expense. Subscribers registered so far vote
    /// for `duration_days`.
    pub fn create_proposal(
        env: Env,
        recipient: Address,
        amount: i128,
        description: String,
        duration_days: u64,
    ) -> Result<u32, Error> {
        let proposer = storage::require_admin(&env);
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if description.is_empty() {
            return Err(Error::EmptyDescription);
        }
        if duration_days == 0 || duration_days > MAX_VOTING_DAYS {
            return Err(Error::InvalidDuration);
        }
        let active = storage::counter(&env, &DataKey::ActiveSubscriberCount);
        let quorum = storage::tariff(&env).quorum_bps;
        let required = ((active as u64 * quorum as u64) / tariff::BPS as u64).max(1) as u32;

        let id = storage::next_id(&env, &DataKey::ProposalCount)?;
        let now = env.ledger().timestamp();
        storage::save_proposal(
            &env,
            &Proposal {
                id,
                proposer,
                recipient: recipient.clone(),
                amount,
                description,
                votes_for: 0,
                votes_against: 0,
                required_votes: required,
                eligible_voters: storage::counter(&env, &DataKey::SubscriberCount),
                created_at: now,
                deadline: now + duration_days * DAY,
                status: ProposalStatus::Active,
            },
        );
        ProposalCreated {
            id,
            amount,
            recipient,
        }
        .publish(&env);
        Ok(id)
    }

    /// The board withdraws an active proposal.
    pub fn cancel_proposal(env: Env, proposal_id: u32) -> Result<(), Error> {
        storage::require_admin(&env);
        let mut p = storage::proposal(&env, proposal_id)?;
        if p.status != ProposalStatus::Active {
            return Err(Error::ProposalNotActive);
        }
        p.status = ProposalStatus::Cancelled;
        storage::save_proposal(&env, &p);
        ProposalFinalized {
            id: proposal_id,
            status: p.status,
        }
        .publish(&env);
        Ok(())
    }

    /// An eligible subscriber votes for or against (one vote per meter).
    /// Eligible = registered before the proposal, active and not suspended.
    pub fn vote(env: Env, voter: Address, proposal_id: u32, support: bool) -> Result<(), Error> {
        voter.require_auth();
        let sub = storage::subscriber(&env, &voter)?;
        let mut p = storage::proposal(&env, proposal_id)?;
        if p.status != ProposalStatus::Active {
            return Err(Error::ProposalNotActive);
        }
        if env.ledger().timestamp() > p.deadline {
            return Err(Error::VotingClosed);
        }
        if !sub.active || sub.suspended || sub.index >= p.eligible_voters {
            return Err(Error::NotEligibleToVote);
        }
        let vote_key = DataKey::Vote(proposal_id, voter.clone());
        if storage::has(&env, &vote_key) {
            return Err(Error::AlreadyVoted);
        }
        storage::write(&env, &vote_key, &support);

        if support {
            p.votes_for += 1;
        } else {
            p.votes_against += 1;
        }
        storage::save_proposal(&env, &p);
        VoteCast {
            id: proposal_id,
            voter,
            support,
        }
        .publish(&env);
        Ok(())
    }

    /// Closes voting after the deadline. Anyone can call it.
    /// Approved if quorum is reached and votes for exceed votes against.
    pub fn finalize_proposal(env: Env, proposal_id: u32) -> Result<ProposalStatus, Error> {
        let mut p = storage::proposal(&env, proposal_id)?;
        if p.status != ProposalStatus::Active {
            return Err(Error::ProposalNotActive);
        }
        if env.ledger().timestamp() <= p.deadline {
            return Err(Error::VotingStillOpen);
        }
        let turnout = p.votes_for + p.votes_against;
        p.status = if turnout >= p.required_votes && p.votes_for > p.votes_against {
            ProposalStatus::Approved
        } else {
            ProposalStatus::Rejected
        };
        storage::save_proposal(&env, &p);
        ProposalFinalized {
            id: proposal_id,
            status: p.status,
        }
        .publish(&env);
        Ok(p.status)
    }

    /// Pays out an approved proposal.
    pub fn execute_proposal(env: Env, proposal_id: u32) -> Result<(), Error> {
        storage::require_admin(&env);
        storage::require_not_paused(&env)?;
        let mut p = storage::proposal(&env, proposal_id)?;
        if p.status != ProposalStatus::Approved {
            return Err(Error::ProposalNotApproved);
        }
        p.status = ProposalStatus::Executed;
        storage::save_proposal(&env, &p);
        spend(&env, &p.recipient, p.amount)?;
        FundsSpent {
            recipient: p.recipient,
            amount: p.amount,
            proposal_id: Some(proposal_id),
            incident_id: None,
        }
        .publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Public queries (transparency)
    // ------------------------------------------------------------------

    pub fn get_admin(env: Env) -> Address {
        storage::admin(&env)
    }

    pub fn get_pending_admin(env: Env) -> Option<Address> {
        storage::pending_admin(&env)
    }

    pub fn get_token(env: Env) -> Address {
        storage::token(&env)
    }

    pub fn get_tariff(env: Env) -> Tariff {
        storage::tariff(&env)
    }

    pub fn get_stats(env: Env) -> Stats {
        storage::stats(&env)
    }

    pub fn is_paused(env: Env) -> bool {
        storage::is_paused(&env)
    }

    pub fn is_reader(env: Env, reader: Address) -> bool {
        storage::is_reader(&env, &reader)
    }

    pub fn get_subscriber(env: Env, account: Address) -> Result<Subscriber, Error> {
        storage::subscriber(&env, &account)
    }

    /// Looks up the current owner of a meter.
    pub fn subscriber_by_meter(env: Env, meter_id: String) -> Result<Address, Error> {
        storage::read(&env, &DataKey::Meter(meter_id)).ok_or(Error::SubscriberNotFound)
    }

    pub fn subscriber_count(env: Env) -> u32 {
        storage::counter(&env, &DataKey::SubscriberCount)
    }

    pub fn active_subscriber_count(env: Env) -> u32 {
        storage::counter(&env, &DataKey::ActiveSubscriberCount)
    }

    /// Paginated list of subscribers in registration order.
    pub fn list_subscribers(env: Env, start: u32, limit: u32) -> Vec<Address> {
        let total = storage::counter(&env, &DataKey::SubscriberCount);
        page(&env, start, limit, total, |i| {
            storage::read(&env, &DataKey::SubscriberAt(i))
        })
    }

    pub fn get_bill(env: Env, account: Address, period: u32) -> Result<Bill, Error> {
        storage::bill(&env, &account, period)
    }

    /// Paginated list of a subscriber's bill periods, oldest first.
    pub fn list_bill_periods(
        env: Env,
        account: Address,
        start: u32,
        limit: u32,
    ) -> Result<Vec<u32>, Error> {
        let total = storage::subscriber(&env, &account)?.bill_count;
        Ok(page(&env, start, limit, total, |i| {
            storage::read(&env, &DataKey::BillPeriodAt(account.clone(), i))
        }))
    }

    /// Amount due today for a bill (includes the late fee if overdue).
    pub fn amount_due(env: Env, account: Address, period: u32) -> Result<i128, Error> {
        let bill = storage::bill(&env, &account, period)?;
        if bill.paid {
            return Ok(0);
        }
        let fee = tariff::late_fee(
            bill.amount,
            bill.late_fee_bps,
            bill.due_at,
            env.ledger().timestamp(),
        )?;
        bill.amount.checked_add(fee).ok_or(Error::Overflow)
    }

    /// Quotes what a subscriber of a category would pay for a given consumption.
    pub fn quote(env: Env, category: Category, consumption: u32) -> Result<i128, Error> {
        tariff::bill_amount(&storage::tariff(&env), category, consumption)
    }

    pub fn get_incident(env: Env, id: u32) -> Result<Incident, Error> {
        storage::incident(&env, id)
    }

    pub fn incident_count(env: Env) -> u32 {
        storage::counter(&env, &DataKey::IncidentCount)
    }

    pub fn get_proposal(env: Env, id: u32) -> Result<Proposal, Error> {
        storage::proposal(&env, id)
    }

    pub fn proposal_count(env: Env) -> u32 {
        storage::counter(&env, &DataKey::ProposalCount)
    }

    pub fn has_voted(env: Env, proposal_id: u32, voter: Address) -> bool {
        storage::has(&env, &DataKey::Vote(proposal_id, voter))
    }

    /// Current community fund balance.
    pub fn treasury_balance(env: Env) -> i128 {
        token_client(&env).balance(&env.current_contract_address())
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn token_client(env: &Env) -> token::Client<'_> {
    token::Client::new(env, &storage::token(env))
}

/// Marks a bill as paid and updates the subscriber and stats.
/// Does not move tokens: callers transfer once after all effects are recorded.
fn settle_bill(env: &Env, payer: &Address, account: &Address, period: u32) -> Result<i128, Error> {
    let mut bill = storage::bill(env, account, period)?;
    if bill.paid {
        return Err(Error::BillAlreadyPaid);
    }
    let now = env.ledger().timestamp();
    let fee = tariff::late_fee(bill.amount, bill.late_fee_bps, bill.due_at, now)?;
    let total = bill.amount.checked_add(fee).ok_or(Error::Overflow)?;

    bill.paid = true;
    bill.paid_amount = total;
    bill.paid_at = now;
    bill.paid_by = Some(payer.clone());
    storage::save_bill(env, &bill);

    let mut sub = storage::subscriber(env, account)?;
    sub.unpaid_bills -= 1;
    sub.debt -= bill.amount;
    storage::save_subscriber(env, &sub);

    let mut stats = storage::stats(env);
    stats.total_collected = stats
        .total_collected
        .checked_add(total)
        .ok_or(Error::Overflow)?;
    stats.total_late_fees = stats
        .total_late_fees
        .checked_add(fee)
        .ok_or(Error::Overflow)?;
    stats.bills_paid += 1;
    storage::set_stats(env, &stats);

    BillPaid {
        account: account.clone(),
        period,
        amount: total,
        late_fee: fee,
        payer: payer.clone(),
    }
    .publish(env);
    Ok(total)
}

/// Transfers tokens from a payer into the community fund.
fn collect(env: &Env, payer: &Address, amount: i128) {
    token_client(env).transfer(payer, env.current_contract_address(), &amount);
}

/// Pays out from the community fund after checking the balance.
fn spend(env: &Env, recipient: &Address, amount: i128) -> Result<(), Error> {
    let client = token_client(env);
    let this = env.current_contract_address();
    if client.balance(&this) < amount {
        return Err(Error::InsufficientFunds);
    }
    let mut stats = storage::stats(env);
    stats.total_spent = stats
        .total_spent
        .checked_add(amount)
        .ok_or(Error::Overflow)?;
    storage::set_stats(env, &stats);
    client.transfer(&this, recipient, &amount);
    Ok(())
}

/// Loads an incident that is not resolved yet.
fn open_incident(env: &Env, id: u32) -> Result<Incident, Error> {
    let inc = storage::incident(env, id)?;
    if inc.status == IncidentStatus::Resolved {
        return Err(Error::IncidentAlreadyResolved);
    }
    Ok(inc)
}

/// Generic pagination over indexed storage entries.
fn page<T, F>(env: &Env, start: u32, limit: u32, total: u32, get: F) -> Vec<T>
where
    T: soroban_sdk::IntoVal<Env, soroban_sdk::Val> + soroban_sdk::TryFromVal<Env, soroban_sdk::Val>,
    F: Fn(u32) -> Option<T>,
{
    let mut out = Vec::new(env);
    let end = start.saturating_add(limit.min(MAX_PAGE)).min(total);
    for i in start..end {
        if let Some(item) = get(i) {
            out.push_back(item);
        }
    }
    out
}
