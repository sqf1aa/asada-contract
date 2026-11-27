use super::*;
use crate::Error;

#[test]
fn suspension_requires_two_unpaid_bills() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202610, &10);
    assert_eq!(
        s.client.try_suspend_service(&a),
        Err(Ok(Error::NotEnoughUnpaidBills))
    );
    s.client.record_reading(&s.reader, &a, &202611, &20);
    s.client.suspend_service(&a);
    assert!(s.client.get_subscriber(&a).suspended);
    assert_eq!(s.client.active_subscriber_count(), 0);
    assert_eq!(
        s.client.try_suspend_service(&a),
        Err(Ok(Error::AlreadySuspended))
    );
}

#[test]
fn reconnect_only_after_paying_everything() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202610, &10);
    s.client.record_reading(&s.reader, &a, &202611, &20);
    s.client.suspend_service(&a);

