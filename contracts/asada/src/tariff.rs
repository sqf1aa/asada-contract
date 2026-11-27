//! Pure tariff math. No storage access, so it is easy to reason about and unit test.

use crate::{errors::Error, types::Category, types::Tariff};

/// Basis points denominator (10_000 = 100%).
pub const BPS: i128 = 10_000;

/// Applies a basis-point rate to an amount using checked arithmetic.
pub fn apply_bps(amount: i128, bps: u32) -> Result<i128, Error> {
    amount
        .checked_mul(bps as i128)
        .map(|v| v / BPS)
        .ok_or(Error::Overflow)
}

/// Computes a bill using the increasing block tariff.
///
/// ```text
/// bill = base_fee
///      + min(c, l1)            * tier1_price
///      + clamp(c - l1, 0, l2-l1) * tier2_price
///      + max(c - l2, 0)        * tier3_price
/// ```
/// then the category multiplier / discount is applied.
pub fn bill_amount(t: &Tariff, category: Category, consumption: u32) -> Result<i128, Error> {
    let c = consumption as i128;
    let l1 = t.tier1_limit as i128;
    let l2 = t.tier2_limit as i128;

    let block1 = c.min(l1);
    let block2 = (c - l1).clamp(0, l2 - l1);
    let block3 = (c - l2).max(0);

    let variable = mul(block1, t.tier1_price)?
        .checked_add(mul(block2, t.tier2_price)?)
        .and_then(|v| v.checked_add(block3.checked_mul(t.tier3_price)?))
        .ok_or(Error::Overflow)?;
    let gross = t.base_fee.checked_add(variable).ok_or(Error::Overflow)?;

    match category {
        Category::Residential => Ok(gross),
        Category::Commercial => apply_bps(gross, t.commercial_multiplier_bps),
        Category::Social => apply_bps(gross, BPS as u32 - t.social_discount_bps),
    }
}

/// Late fee for a bill if `now` is past its due date.
pub fn late_fee(amount: i128, late_fee_bps: u32, due_at: u64, now: u64) -> Result<i128, Error> {
    if now > due_at {
        apply_bps(amount, late_fee_bps)
    } else {
        Ok(0)
    }
}

pub fn validate_tariff(t: &Tariff) -> Result<(), Error> {
    let bps = BPS as u32;
    let ok = t.base_fee >= 0
        && t.tier1_price >= 0
        && t.tier2_price >= 0
        && t.tier3_price >= 0
        && t.tier1_limit > 0
        && t.tier2_limit > t.tier1_limit
        && t.commercial_multiplier_bps >= bps
        && t.commercial_multiplier_bps <= 5 * bps
        && t.social_discount_bps <= bps
        && t.late_fee_bps <= bps
        && t.due_days > 0
        && t.due_days <= 90
        && t.emergency_limit >= 0
        && t.quorum_bps > 0
        && t.quorum_bps <= bps;
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidTariff)
    }
}

/// Period must be YYYYMM with a month between 01 and 12.
pub fn validate_period(period: u32) -> Result<(), Error> {
    let year = period / 100;
    let month = period % 100;
    if (2000..=2100).contains(&year) && (1..=12).contains(&month) {
        Ok(())
    } else {
        Err(Error::InvalidPeriod)
    }
}

fn mul(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_mul(b).ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Tariff {
        Tariff {
            base_fee: 1_000,
            tier1_limit: 15,
            tier1_price: 100,
            tier2_limit: 40,
            tier2_price: 200,
            tier3_price: 500,
            commercial_multiplier_bps: 15_000,
            social_discount_bps: 5_000,
            late_fee_bps: 1_000,
            due_days: 15,
            emergency_limit: 50_000,
            quorum_bps: 3_000,
        }
    }

    #[test]
    fn block_boundaries() {
        let t = t();
        assert_eq!(bill_amount(&t, Category::Residential, 15), Ok(2_500));
        assert_eq!(bill_amount(&t, Category::Residential, 16), Ok(2_700));
        assert_eq!(bill_amount(&t, Category::Residential, 40), Ok(7_500));
        assert_eq!(bill_amount(&t, Category::Residential, 41), Ok(8_000));
    }

    #[test]
    fn overflow_is_reported() {
        let mut t = t();
        t.tier3_price = i128::MAX;
        assert_eq!(
            bill_amount(&t, Category::Residential, 100),
            Err(Error::Overflow)
        );
        assert_eq!(apply_bps(i128::MAX, 2), Err(Error::Overflow));
    }

    #[test]
    fn late_fee_only_after_due_date() {
        assert_eq!(late_fee(2_000, 1_000, 100, 100), Ok(0));
        assert_eq!(late_fee(2_000, 1_000, 100, 101), Ok(200));
    }

    #[test]
    fn periods() {
        assert!(validate_period(202611).is_ok());
        assert!(validate_period(202601).is_ok());
        assert_eq!(validate_period(202600), Err(Error::InvalidPeriod));
        assert_eq!(validate_period(202613), Err(Error::InvalidPeriod));
        assert_eq!(validate_period(199912), Err(Error::InvalidPeriod));
    }

    #[test]
    fn tariff_validation() {
        assert!(validate_tariff(&t()).is_ok());
        let mut bad = t();
        bad.commercial_multiplier_bps = 9_000;
        assert_eq!(validate_tariff(&bad), Err(Error::InvalidTariff));
        let mut bad = t();
        bad.due_days = 0;
        assert_eq!(validate_tariff(&bad), Err(Error::InvalidTariff));
        let mut bad = t();
        bad.quorum_bps = 0;
        assert_eq!(validate_tariff(&bad), Err(Error::InvalidTariff));
    }
}
