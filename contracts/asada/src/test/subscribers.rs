use super::*;
use crate::Error;

#[test]
fn register_subscriber_works() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    let sub = s.client.get_subscriber(&a);
    assert_eq!(sub.meter_id, s.s("MED-001"));
    assert_eq!(sub.index, 0);
    assert!(sub.active);
    assert!(!sub.suspended);
    assert_eq!(s.client.subscriber_count(), 1);
    assert_eq!(s.client.active_subscriber_count(), 1);
    assert_eq!(s.client.subscriber_by_meter(&s.s("MED-001")), a);
}

#[test]
fn cannot_register_twice() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    assert_eq!(
        s.client
            .try_register_subscriber(&a, &s.s("MED-002"), &Category::Residential, &0),
        Err(Ok(Error::SubscriberAlreadyExists))
    );
}

#[test]
fn meter_ids_are_unique() {
    let s = setup();
    s.subscriber("MED-001", Category::Residential);
    let b = Address::generate(&s.env);
    assert_eq!(
        s.client
            .try_register_subscriber(&b, &s.s("MED-001"), &Category::Residential, &0),
        Err(Ok(Error::MeterAlreadyRegistered))
    );
    assert_eq!(
        s.client
            .try_register_subscriber(&b, &s.s(""), &Category::Residential, &0),
        Err(Ok(Error::EmptyMeterId))
    );
}

#[test]
fn cannot_deactivate_with_debt() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    assert_eq!(
        s.client.try_deactivate_subscriber(&a),
        Err(Ok(Error::HasPendingDebt))
    );
    s.client.pay_bill(&a, &a, &202611);
    s.client.deactivate_subscriber(&a);
    assert!(!s.client.get_subscriber(&a).active);
    assert_eq!(s.client.active_subscriber_count(), 0);
    assert_eq!(
        s.client.try_deactivate_subscriber(&a),
        Err(Ok(Error::SubscriberInactive))
    );
}

#[test]
fn meter_can_be_reassigned_after_deactivation() {
    let s = setup();
    let seller = s.subscriber("MED-001", Category::Residential);
    s.client.deactivate_subscriber(&seller);
    let buyer = s.subscriber("MED-001", Category::Residential);
    assert_eq!(s.client.subscriber_by_meter(&s.s("MED-001")), buyer);
    assert_eq!(s.client.subscriber_count(), 2);
}

#[test]
fn category_change_affects_next_bill() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.update_category(&a, &Category::Social);
    assert_eq!(s.client.record_reading(&s.reader, &a, &202611, &10), 1_000);
}

#[test]
fn list_subscribers_is_paginated() {
    let s = setup();
    let all = s.subscribers(7);
    let first = s.client.list_subscribers(&0, &3);
    assert_eq!(first.len(), 3);
    assert_eq!(first.get(0).unwrap(), all.get(0).unwrap());
    let rest = s.client.list_subscribers(&3, &10);
    assert_eq!(rest.len(), 4);
    assert_eq!(rest.get(3).unwrap(), all.get(6).unwrap());
    assert_eq!(s.client.list_subscribers(&10, &5).len(), 0);
}

#[test]
fn page_size_is_capped() {
    let s = setup();
    s.subscribers(60);
    assert_eq!(s.client.list_subscribers(&0, &1_000).len(), 50);
}
