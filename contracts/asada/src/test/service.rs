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

    s.client.pay_bill(&a, &a, &202610);
    assert_eq!(
        s.client.try_reconnect_service(&a),
        Err(Ok(Error::HasPendingDebt))
    );
    s.client.pay_bill(&a, &a, &202611);
    s.client.reconnect_service(&a);
    assert!(!s.client.get_subscriber(&a).suspended);
    assert_eq!(s.client.active_subscriber_count(), 1);
    assert_eq!(
        s.client.try_reconnect_service(&a),
        Err(Ok(Error::NotSuspended))
    );
}

#[test]
fn suspended_subscriber_still_gets_billed() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202609, &10);
    s.client.record_reading(&s.reader, &a, &202610, &20);
    s.client.suspend_service(&a);
    // Fixed charge keeps accruing while suspended
    assert_eq!(s.client.record_reading(&s.reader, &a, &202611, &20), 1_000);
    assert_eq!(s.client.get_subscriber(&a).unpaid_bills, 3);
}

#[test]
fn deactivating_suspended_subscriber_keeps_active_count() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.subscriber("MED-002", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202610, &10);
    s.client.record_reading(&s.reader, &a, &202611, &20);
    s.client.suspend_service(&a);
    assert_eq!(s.client.active_subscriber_count(), 1);
    s.client
        .pay_bills(&a, &a, &soroban_sdk::vec![&s.env, 202610u32, 202611]);
    s.client.deactivate_subscriber(&a);
    assert_eq!(s.client.active_subscriber_count(), 1);
}
