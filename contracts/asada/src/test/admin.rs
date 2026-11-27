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

