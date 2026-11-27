use soroban_sdk::{contracttype, Address, String};

/// Subscriber tariff category.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Category {
    /// Regular household.
    Residential,
    /// Businesses: corner stores, small restaurants, lodging, car washes...
    Commercial,
    /// Low-income households (social discount).
    Social,
}

