//! Integration tests for the ASADA contract, grouped by feature.

mod admin;
mod billing;
mod governance;
mod incidents;
mod integration;
mod pricing;
mod service;
mod subscribers;

use crate::{AsadaContract, AsadaContractClient, Category, Tariff};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, String,
};

pub const START: u64 = 1_795_000_000; // approx. Nov 2026
pub const DAY: u64 = 86_400;

pub struct Setup<'a> {
    pub env: Env,
    pub client: AsadaContractClient<'a>,
    pub token: TokenClient<'a>,
    pub token_admin: StellarAssetClient<'a>,
    pub admin: Address,
    pub reader: Address,
}

pub fn tariff() -> Tariff {
    Tariff {
        base_fee: 1_000,
        tier1_limit: 15,
        tier1_price: 100,
        tier2_limit: 40,
        tier2_price: 200,
        tier3_price: 500,
        commercial_multiplier_bps: 15_000, // 1.5x
        social_discount_bps: 5_000,        // 50%
        late_fee_bps: 1_000,               // 10%
        due_days: 15,
        emergency_limit: 50_000,
        quorum_bps: 3_000, // 30% of active subscribers
    }
}

pub fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = START);

    let admin = Address::generate(&env);
    let reader = Address::generate(&env);
    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token = TokenClient::new(&env, &sac.address());
    let token_admin = StellarAssetClient::new(&env, &sac.address());

    let contract_id = env.register(AsadaContract, (admin.clone(), sac.address(), tariff()));
    let client = AsadaContractClient::new(&env, &contract_id);
    client.add_reader(&reader);

    Setup {
        env,
        client,
        token,
        token_admin,
        admin,
        reader,
    }
}

impl Setup<'_> {
    /// Registers a funded subscriber with initial reading 0.
    pub fn subscriber(&self, meter: &str, category: Category) -> Address {
        let a = Address::generate(&self.env);
        self.client
            .register_subscriber(&a, &self.s(meter), &category, &0);
        self.token_admin.mint(&a, &1_000_000);
        a
    }

    /// Registers `n` funded residential subscribers with meters M0..Mn.
    pub fn subscribers(&self, n: u32) -> soroban_sdk::Vec<Address> {
        let mut out = soroban_sdk::Vec::new(&self.env);
        for i in 0..n {
            let a = Address::generate(&self.env);
            let meter = String::from_bytes(&self.env, &meter_bytes(i));
            self.client
                .register_subscriber(&a, &meter, &Category::Residential, &0);
            self.token_admin.mint(&a, &1_000_000);
            out.push_back(a);
        }
        out
    }

    pub fn s(&self, text: &str) -> String {
        String::from_str(&self.env, text)
    }

    pub fn fund_treasury(&self, amount: i128) {
        self.token_admin.mint(&self.client.address, &amount);
    }

    pub fn advance_days(&self, days: u64) {
        self.env.ledger().with_mut(|l| l.timestamp += days * DAY);
    }
}

/// "M" followed by the decimal digits of `i` (no_std friendly).
fn meter_bytes(i: u32) -> [u8; 4] {
    [
        b'M',
        b'0' + (i / 100 % 10) as u8,
        b'0' + (i / 10 % 10) as u8,
        b'0' + (i % 10) as u8,
    ]
}
