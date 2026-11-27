use super::*;
use crate::{Error, ProposalStatus};

#[test]
fn proposal_approved_and_executed() {
    let s = setup();
    let v1 = s.subscriber("MED-001", Category::Residential);
    let v2 = s.subscriber("MED-002", Category::Commercial);
    let v3 = s.subscriber("MED-003", Category::Social);
    s.fund_treasury(500_000);
    let supplier = Address::generate(&s.env);

    let id = s
        .client
        .create_proposal(&supplier, &200_000, &s.s("Buy a submersible pump"), &7);
    let p = s.client.get_proposal(&id);
    // 30% of 3 subscribers = 0.9 -> minimum 1 vote
    assert_eq!(p.required_votes, 1);
    assert_eq!(p.eligible_voters, 3);

    s.client.vote(&v1, &id, &true);
    s.client.vote(&v2, &id, &true);
    s.client.vote(&v3, &id, &false);
    assert!(s.client.has_voted(&id, &v1));

    assert_eq!(
        s.client.try_finalize_proposal(&id),
        Err(Ok(Error::VotingStillOpen))
    );
    assert_eq!(
        s.client.try_execute_proposal(&id),
        Err(Ok(Error::ProposalNotApproved))
    );

    s.advance_days(8);
    assert_eq!(s.client.finalize_proposal(&id), ProposalStatus::Approved);
    s.client.execute_proposal(&id);
    assert_eq!(s.token.balance(&supplier), 200_000);
    assert_eq!(s.client.get_proposal(&id).status, ProposalStatus::Executed);
    assert_eq!(s.client.treasury_balance(), 300_000);
    assert_eq!(
        s.client.try_execute_proposal(&id),
        Err(Ok(Error::ProposalNotApproved))
    );
}

#[test]
fn proposal_rejected_by_majority() {
    let s = setup();
    let voters = s.subscribers(2);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("Board travel expenses"), &3);
    s.client.vote(&voters.get(0).unwrap(), &id, &false);
    s.client.vote(&voters.get(1).unwrap(), &id, &false);
    s.advance_days(4);
    assert_eq!(s.client.finalize_proposal(&id), ProposalStatus::Rejected);
}

#[test]
fn tie_is_rejected() {
    let s = setup();
    let voters = s.subscribers(2);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("Fence"), &3);
    s.client.vote(&voters.get(0).unwrap(), &id, &true);
    s.client.vote(&voters.get(1).unwrap(), &id, &false);
    s.advance_days(4);
    assert_eq!(s.client.finalize_proposal(&id), ProposalStatus::Rejected);
}

#[test]
fn proposal_rejected_without_quorum() {
    let s = setup();
    let voters = s.subscribers(10);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("Chlorine"), &3);
    // 30% of 10 = 3 required votes; only 2 vote
    assert_eq!(s.client.get_proposal(&id).required_votes, 3);
    s.client.vote(&voters.get(0).unwrap(), &id, &true);
    s.client.vote(&voters.get(1).unwrap(), &id, &true);
    s.advance_days(4);
    assert_eq!(s.client.finalize_proposal(&id), ProposalStatus::Rejected);
}

#[test]
fn voting_rules_are_enforced() {
    let s = setup();
    let v1 = s.subscriber("MED-001", Category::Residential);
    let delinquent = s.subscriber("MED-002", Category::Residential);
    s.client
        .record_reading(&s.reader, &delinquent, &202610, &10);
    s.client
        .record_reading(&s.reader, &delinquent, &202611, &20);
    s.client.suspend_service(&delinquent);

    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("New meters"), &5);
    s.client.vote(&v1, &id, &true);
    assert_eq!(
        s.client.try_vote(&v1, &id, &true),
        Err(Ok(Error::AlreadyVoted))
    );
    assert_eq!(
        s.client.try_vote(&delinquent, &id, &true),
        Err(Ok(Error::NotEligibleToVote))
    );
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.client.try_vote(&stranger, &id, &true),
        Err(Ok(Error::SubscriberNotFound))
    );
    assert_eq!(
        s.client.try_vote(&v1, &99, &true),
        Err(Ok(Error::ProposalNotFound))
    );
    s.advance_days(6);
    assert_eq!(
        s.client.try_vote(&v1, &id, &false),
        Err(Ok(Error::VotingClosed))
    );
}

#[test]
fn subscribers_registered_after_proposal_cannot_vote() {
    let s = setup();
    s.subscriber("MED-001", Category::Residential);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("Valves"), &5);
    // Registering new accounts mid-vote cannot swing the result
    let late = s.subscriber("MED-002", Category::Residential);
    assert_eq!(
        s.client.try_vote(&late, &id, &true),
        Err(Ok(Error::NotEligibleToVote))
    );
}

#[test]
fn admin_can_cancel_active_proposal() {
    let s = setup();
    let v = s.subscriber("MED-001", Category::Residential);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000, &s.s("Paint"), &5);
    s.client.cancel_proposal(&id);
    assert_eq!(s.client.get_proposal(&id).status, ProposalStatus::Cancelled);
    assert_eq!(
        s.client.try_vote(&v, &id, &true),
        Err(Ok(Error::ProposalNotActive))
    );
    assert_eq!(
        s.client.try_cancel_proposal(&id),
        Err(Ok(Error::ProposalNotActive))
    );
}

#[test]
fn approved_proposal_fails_without_funds() {
    let s = setup();
    let v1 = s.subscriber("MED-001", Category::Residential);
    let id = s
        .client
        .create_proposal(&s.admin, &1_000_000, &s.s("New water tank"), &1);
    s.client.vote(&v1, &id, &true);
    s.advance_days(2);
    s.client.finalize_proposal(&id);
    assert_eq!(
        s.client.try_execute_proposal(&id),
        Err(Ok(Error::InsufficientFunds))
    );
    // State rolled back: still approved, can be executed once funded
    assert_eq!(s.client.get_proposal(&id).status, ProposalStatus::Approved);
    s.fund_treasury(1_000_000);
    s.client.execute_proposal(&id);
}

#[test]
fn invalid_proposals_are_rejected() {
    let s = setup();
    assert_eq!(
        s.client.try_create_proposal(&s.admin, &0, &s.s("x"), &3),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        s.client.try_create_proposal(&s.admin, &10, &s.s(""), &3),
        Err(Ok(Error::EmptyDescription))
    );
    assert_eq!(
        s.client.try_create_proposal(&s.admin, &10, &s.s("x"), &0),
        Err(Ok(Error::InvalidDuration))
    );
    assert_eq!(
        s.client.try_create_proposal(&s.admin, &10, &s.s("x"), &61),
        Err(Ok(Error::InvalidDuration))
    );
    assert_eq!(s.client.proposal_count(), 0);
}
