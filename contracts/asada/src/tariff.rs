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

