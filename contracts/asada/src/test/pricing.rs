use super::*;
use crate::Error;

#[test]
fn quote_uses_tiered_blocks() {
    let s = setup();
    // 10 m³: 1000 + 10*100
    assert_eq!(s.client.quote(&Category::Residential, &10), 2_000);
    // 30 m³: 1000 + 15*100 + 15*200
    assert_eq!(s.client.quote(&Category::Residential, &30), 5_500);
    // 50 m³: 1000 + 15*100 + 25*200 + 10*500
    assert_eq!(s.client.quote(&Category::Residential, &50), 12_500);
    // 0 m³ only pays the fixed charge
    assert_eq!(s.client.quote(&Category::Residential, &0), 1_000);
}

#[test]
fn quote_applies_commercial_and_social_rates() {
    let s = setup();
    assert_eq!(s.client.quote(&Category::Commercial, &10), 3_000);
    assert_eq!(s.client.quote(&Category::Social, &10), 1_000);
}

#[test]
fn invalid_tariff_is_rejected() {
    let s = setup();
    let mut bad = tariff();
    bad.tier2_limit = 10; // lower than tier1_limit
    assert_eq!(
        s.client.try_update_tariff(&bad),
        Err(Ok(Error::InvalidTariff))
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #305)")]
fn constructor_rejects_invalid_tariff() {
    let env = Env::default();
    let mut bad = tariff();
    bad.late_fee_bps = 20_000;
    env.register(
        AsadaContract,
        (Address::generate(&env), Address::generate(&env), bad),
    );
}

#[test]
fn admin_can_update_tariff() {
    let s = setup();
    let mut t = tariff();
    t.base_fee = 2_000;
    s.client.update_tariff(&t);
    assert_eq!(s.client.get_tariff().base_fee, 2_000);
    assert_eq!(s.client.quote(&Category::Residential, &0), 2_000);
}

#[test]
fn tariff_change_is_not_retroactive_for_late_fees() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);

    let mut t = tariff();
    t.late_fee_bps = 5_000; // 50%
    s.client.update_tariff(&t);

    s.advance_days(16);
    // Bill keeps the 10% late fee it was issued with
    assert_eq!(s.client.amount_due(&a, &202611), 2_200);
}
