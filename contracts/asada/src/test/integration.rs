use super::*;
use crate::{IncidentKind, ProposalStatus};

#[test]
fn full_month_flow() {
    let s = setup();
    let house = s.subscriber("MED-100", Category::Residential);
    let restaurant = s.subscriber("MED-200", Category::Commercial);
    let social = s.subscriber("MED-300", Category::Social);

    let b1 = s.client.record_reading(&s.reader, &house, &202611, &18); // 1000+1500+600
    let b2 = s
        .client
        .record_reading(&s.reader, &restaurant, &202611, &45); // (1000+1500+5000+2500)*1.5
    let b3 = s.client.record_reading(&s.reader, &social, &202611, &8); // (1000+800)/2
    assert_eq!((b1, b2, b3), (3_100, 15_000, 900));

    s.client.pay_bill(&house, &house, &202611);
    s.client.pay_bill(&social, &social, &202611);
    s.advance_days(20);
    s.client.pay_bill(&restaurant, &restaurant, &202611); // with late fee: 16_500

    let stats = s.client.get_stats();
    assert_eq!(stats.total_billed, 19_000);
    assert_eq!(stats.total_collected, 20_500);
    assert_eq!(stats.total_late_fees, 1_500);
    assert_eq!(stats.total_consumption_m3, 71);
    assert_eq!(s.client.treasury_balance(), 20_500);
}

#[test]
fn year_of_operations_balances() {
    let s = setup();
    let voters = s.subscribers(5);
    let plumber = Address::generate(&s.env);
    let supplier = Address::generate(&s.env);

    // 12 months of readings and on-time payments, 10 m³ each month
    for month in 1..=12u32 {
        let period = 202600 + month;
        for v in voters.iter() {
            s.client
                .record_reading(&s.reader, &v, &period, &(month * 10));
            s.client.pay_bill(&v, &v, &period);
        }
        s.advance_days(30);
    }
    // 5 subscribers * 12 months * 2_000
    assert_eq!(s.client.treasury_balance(), 120_000);

    // Emergency repair
    let inc = s.client.report_incident(
        &voters.get(0).unwrap(),
        &IncidentKind::Leak,
        &s.s("Main pipe burst"),
    );
    s.client.emergency_expense(&inc, &plumber, &40_000);
    s.client.resolve_incident(&inc, &s.s("Pipe replaced"));

    // Community-approved purchase
    let id = s
        .client
        .create_proposal(&supplier, &60_000, &s.s("Chlorinator"), &7);
    for v in voters.iter() {
        s.client.vote(&v, &id, &true);
    }
    s.advance_days(8);
    assert_eq!(s.client.finalize_proposal(&id), ProposalStatus::Approved);
    s.client.execute_proposal(&id);

    let stats = s.client.get_stats();
    assert_eq!(stats.bills_issued, 60);
    assert_eq!(stats.bills_paid, 60);
    assert_eq!(stats.total_spent, 100_000);
    // Everything collected minus everything spent is exactly what is left
    assert_eq!(
        stats.total_collected + stats.total_donations - stats.total_spent,
        s.client.treasury_balance()
    );
}
