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

