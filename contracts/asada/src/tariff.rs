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

