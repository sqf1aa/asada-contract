use super::*;
use crate::{Error, IncidentKind, IncidentStatus};

#[test]
fn incident_lifecycle() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    let id = s
        .client
        .report_incident(&a, &IncidentKind::Leak, &s.s("Leak in front of the school"));
    assert_eq!(id, 1);
    assert_eq!(s.client.incident_count(), 1);
    assert_eq!(s.client.get_incident(&id).status, IncidentStatus::Open);

    s.client.start_incident(&id);
    assert_eq!(
        s.client.get_incident(&id).status,
        IncidentStatus::InProgress
    );

    s.advance_days(1);
    s.client
        .resolve_incident(&id, &s.s("Replaced the 2-inch pipe"));
    let inc = s.client.get_incident(&id);
    assert_eq!(inc.status, IncidentStatus::Resolved);
    assert_eq!(inc.resolved_at, START + DAY);
    assert_eq!(
        s.client.try_resolve_incident(&id, &s.s("again")),
        Err(Ok(Error::IncidentAlreadyResolved))
    );
    assert_eq!(
        s.client.try_start_incident(&id),
        Err(Ok(Error::IncidentAlreadyResolved))
    );
}

#[test]
fn incident_input_validation() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    assert_eq!(
        s.client
            .try_report_incident(&a, &IncidentKind::Outage, &s.s("")),
        Err(Ok(Error::EmptyDescription))
    );
    let id = s
        .client
        .report_incident(&a, &IncidentKind::WaterQuality, &s.s("Brown water"));
    assert_eq!(
        s.client.try_resolve_incident(&id, &s.s("")),
        Err(Ok(Error::EmptyDescription))
    );
    assert_eq!(
        s.client.try_get_incident(&99),
        Err(Ok(Error::IncidentNotFound))
    );
}

#[test]
fn non_subscriber_cannot_report() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.client
            .try_report_incident(&stranger, &IncidentKind::Outage, &s.s("No water")),
        Err(Ok(Error::SubscriberNotFound))
    );
}

#[test]
fn emergency_expense_respects_limit() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.fund_treasury(100_000);
    let plumber = Address::generate(&s.env);
    let id = s
        .client
        .report_incident(&a, &IncidentKind::Leak, &s.s("Broken water main"));

    s.client.emergency_expense(&id, &plumber, &30_000);
    assert_eq!(s.token.balance(&plumber), 30_000);
    assert_eq!(s.client.get_incident(&id).spent, 30_000);

    // 30_000 + 25_000 > 50_000
    assert_eq!(
        s.client.try_emergency_expense(&id, &plumber, &25_000),
        Err(Ok(Error::EmergencyLimitExceeded))
    );
    s.client.emergency_expense(&id, &plumber, &20_000);
    assert_eq!(s.client.get_stats().total_spent, 50_000);

    s.client.resolve_incident(&id, &s.s("Fixed"));
    assert_eq!(
        s.client.try_emergency_expense(&id, &plumber, &1),
        Err(Ok(Error::IncidentAlreadyResolved))
    );
}

#[test]
fn emergency_expense_needs_funds() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    let id = s
        .client
        .report_incident(&a, &IncidentKind::Leak, &s.s("Leak"));
    assert_eq!(
        s.client
            .try_emergency_expense(&id, &Address::generate(&s.env), &10),
        Err(Ok(Error::InsufficientFunds))
    );
    // Failed call leaves no trace
    assert_eq!(s.client.get_incident(&id).spent, 0);
}
