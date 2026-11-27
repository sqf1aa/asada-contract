use super::*;
use crate::Error;
use soroban_sdk::{
    testutils::{AuthorizedFunction, AuthorizedInvocation},
    IntoVal, Symbol,
};

#[test]
fn constructor_sets_config() {
    let s = setup();
    assert_eq!(s.client.get_admin(), s.admin);
    assert_eq!(s.client.get_token(), s.token.address);
    assert_eq!(s.client.get_tariff(), tariff());
    assert!(!s.client.is_paused());
    assert!(s.client.is_reader(&s.reader));
}

#[test]
fn admin_actions_require_admin_signature() {
    let s = setup();
    let t = tariff();
    s.client.update_tariff(&t);
    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.admin.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.client.address.clone(),
                    Symbol::new(&s.env, "update_tariff"),
                    (t,).into_val(&s.env),
                )),
                sub_invocations: std::vec![],
            }
        )]
    );
}

#[test]
#[should_panic(expected = "Error(Auth, InvalidAction)")]
fn non_admin_cannot_add_reader() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let id = env.register(AsadaContract, (admin, token, tariff()));
    let client = AsadaContractClient::new(&env, &id);
    // No auths mocked: the admin did not sign
    client.add_reader(&Address::generate(&env));
}

#[test]
fn two_step_admin_transfer() {
    let s = setup();
    let new_admin = Address::generate(&s.env);
    assert_eq!(s.client.try_accept_admin(), Err(Ok(Error::NoPendingAdmin)));

    s.client.propose_admin(&new_admin);
    assert_eq!(s.client.get_pending_admin(), Some(new_admin.clone()));
    // Still the old admin until accepted
    assert_eq!(s.client.get_admin(), s.admin);

    s.client.accept_admin();
    assert_eq!(s.client.get_admin(), new_admin);
    assert_eq!(s.client.get_pending_admin(), None);
}

#[test]
fn reader_management() {
    let s = setup();
    let r = Address::generate(&s.env);
    assert!(!s.client.is_reader(&r));
    s.client.add_reader(&r);
    assert!(s.client.is_reader(&r));
    s.client.remove_reader(&r);
    assert!(!s.client.is_reader(&r));
}

#[test]
fn pause_blocks_token_movements() {
    let s = setup();
    let a = s.subscriber("MED-001", Category::Residential);
    s.client.record_reading(&s.reader, &a, &202611, &10);

    s.client.set_paused(&true);
    assert!(s.client.is_paused());
    assert_eq!(
        s.client.try_pay_bill(&a, &a, &202611),
        Err(Ok(Error::ContractPaused))
    );
    assert_eq!(
        s.client.try_donate(&a, &100),
        Err(Ok(Error::ContractPaused))
    );

    // Readings keep working while paused
    s.client.record_reading(&s.reader, &a, &202612, &20);

    s.client.set_paused(&false);
    s.client.pay_bill(&a, &a, &202611);
}
