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

