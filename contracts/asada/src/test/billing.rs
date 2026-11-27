use super::*;
use crate::Error;

#[test]
fn reading_creates_bill_and_debt() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    assert_eq!(s.client.record_reading(&s.reader, &a, &202611, &30), 5_500);

    let bill = s.client.get_bill(&a, &202611);
    assert_eq!(bill.consumption, 30);
    assert_eq!(bill.previous_reading, 0);
    assert_eq!(bill.current_reading, 30);
    assert_eq!(bill.late_fee_bps, 1_000);
    assert!(!bill.paid);
    assert_eq!(bill.due_at, START + 15 * DAY);

    let sub = s.client.get_subscriber(&a);
    assert_eq!(sub.last_reading, 30);
    assert_eq!(sub.unpaid_bills, 1);
    assert_eq!(sub.bill_count, 1);
    assert_eq!(sub.debt, 5_500);

    let stats = s.client.get_stats();
    assert_eq!(stats.total_billed, 5_500);
    assert_eq!(stats.total_consumption_m3, 30);
    assert_eq!(stats.bills_issued, 1);
}

#[test]
fn consecutive_readings_use_difference() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202610, &12);
    assert_eq!(s.client.record_reading(&s.reader, &a, &202611, &22), 2_000);
    assert_eq!(s.client.get_bill(&a, &202611).consumption, 10);
}

#[test]
fn bill_periods_are_listed_in_order() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202609, &5);
    s.client.record_reading(&s.reader, &a, &202610, &10);
    s.client.record_reading(&s.reader, &a, &202611, &15);
    let periods = s.client.list_bill_periods(&a, &0, &10);
    assert_eq!(periods.len(), 3);
    assert_eq!(periods.get(0).unwrap(), 202609);
    assert_eq!(periods.get(2).unwrap(), 202611);
    assert_eq!(s.client.list_bill_periods(&a, &2, &10).len(), 1);
}

#[test]
fn reading_lower_than_previous_fails() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202610, &20);
    assert_eq!(
        s.client.try_record_reading(&s.reader, &a, &202611, &15),
        Err(Ok(Error::InvalidReading))
    );
}

#[test]
fn period_must_increase_and_be_valid() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    assert_eq!(
        s.client.try_record_reading(&s.reader, &a, &202611, &20),
        Err(Ok(Error::InvalidPeriod))
    );
    assert_eq!(
        s.client.try_record_reading(&s.reader, &a, &202613, &20),
        Err(Ok(Error::InvalidPeriod))
    );
}

#[test]
fn only_readers_or_admin_can_record() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.client.try_record_reading(&stranger, &a, &202611, &10),
        Err(Ok(Error::NotAuthorized))
    );
    // The admin can
    s.client.record_reading(&s.admin, &a, &202611, &10);

    // A revoked reader can no longer record
    s.client.remove_reader(&s.reader);
    assert_eq!(
        s.client.try_record_reading(&s.reader, &a, &202612, &20),
        Err(Ok(Error::NotAuthorized))
    );
}

#[test]
fn cannot_bill_inactive_subscriber() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.deactivate_subscriber(&a);
    assert_eq!(
        s.client.try_record_reading(&s.reader, &a, &202611, &10),
        Err(Ok(Error::SubscriberInactive))
    );
}

#[test]
fn pay_on_time_has_no_late_fee() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    s.advance_days(5);

    assert_eq!(s.client.pay_bill(&a, &a, &202611), 2_000);
    assert_eq!(s.token.balance(&a), 1_000_000 - 2_000);
    assert_eq!(s.client.treasury_balance(), 2_000);

    let bill = s.client.get_bill(&a, &202611);
    assert!(bill.paid);
    assert_eq!(bill.paid_by, Some(a.clone()));
    let sub = s.client.get_subscriber(&a);
    assert_eq!(sub.debt, 0);
    assert_eq!(sub.unpaid_bills, 0);
    assert_eq!(s.client.amount_due(&a, &202611), 0);
}

#[test]
fn late_payment_adds_fee() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    s.advance_days(16);

    assert_eq!(s.client.amount_due(&a, &202611), 2_200);
    assert_eq!(s.client.pay_bill(&a, &a, &202611), 2_200);
    let stats = s.client.get_stats();
    assert_eq!(stats.total_late_fees, 200);
    assert_eq!(stats.total_collected, 2_200);
    assert_eq!(stats.bills_paid, 1);
}

#[test]
fn relative_can_pay_for_subscriber() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    let family = Address::generate(&s.env);
    s.token_admin.mint(&family, &10_000);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    s.client.pay_bill(&family, &a, &202611);
    assert_eq!(s.token.balance(&family), 8_000);
    assert_eq!(s.client.get_subscriber(&a).debt, 0);
}

#[test]
fn cannot_pay_twice() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    s.client.pay_bill(&a, &a, &202611);
    assert_eq!(
        s.client.try_pay_bill(&a, &a, &202611),
        Err(Ok(Error::BillAlreadyPaid))
    );
    assert_eq!(
        s.client.try_pay_bill(&a, &a, &202612),
        Err(Ok(Error::BillNotFound))
    );
}

#[test]
fn pay_bills_in_batch() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202609, &10); // 2_000
    s.client.record_reading(&s.reader, &a, &202610, &20); // 2_000
    s.advance_days(20);
    s.client.record_reading(&s.reader, &a, &202611, &30); // 2_000, not overdue

    let periods = soroban_sdk::vec![&s.env, 202609u32, 202610, 202611];
    // two overdue bills (+200 each) and one on time
    assert_eq!(s.client.pay_bills(&a, &a, &periods), 6_400);
    let sub = s.client.get_subscriber(&a);
    assert_eq!(sub.unpaid_bills, 0);
    assert_eq!(sub.debt, 0);
    assert_eq!(s.client.treasury_balance(), 6_400);
}

#[test]
fn pay_bills_validation() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);
    assert_eq!(
        s.client
            .try_pay_bills(&a, &a, &soroban_sdk::Vec::new(&s.env)),
        Err(Ok(Error::EmptyBatch))
    );
    // Same period twice: whole batch fails atomically
    let dup = soroban_sdk::vec![&s.env, 202611u32, 202611];
    assert_eq!(
        s.client.try_pay_bills(&a, &a, &dup),
        Err(Ok(Error::BillAlreadyPaid))
    );
    assert!(!s.client.get_bill(&a, &202611).paid);

    let mut many = soroban_sdk::Vec::new(&s.env);
    for m in 1..=13u32 {
        many.push_back(202500 + m.min(12));
    }
    assert_eq!(
        s.client.try_pay_bills(&a, &a, &many),
        Err(Ok(Error::BatchTooLarge))
    );
}

#[test]
fn donations_go_to_the_fund() {
    let s = setup();
    let municipality = Address::generate(&s.env);
    s.token_admin.mint(&municipality, &500_000);
    s.client.donate(&municipality, &300_000);
    assert_eq!(s.client.treasury_balance(), 300_000);
    assert_eq!(s.client.get_stats().total_donations, 300_000);
    assert_eq!(
        s.client.try_donate(&municipality, &0),
        Err(Ok(Error::InvalidAmount))
    );
}
