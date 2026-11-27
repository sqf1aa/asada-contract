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

