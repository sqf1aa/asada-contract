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

