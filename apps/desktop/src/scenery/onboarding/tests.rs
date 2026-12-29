use super::{Account, accounts_status, card_size, hero_fade_ratio, resume_page, account_states, ACCOUNTS, ACTIONS, STYLE, CLIENTS};

#[test]
fn resume_rechecks_the_account_before_showing_private_actions() {
    for state in [Account::Missing, Account::Checking, Account::SignedOut] {
        assert_eq!(resume_page(STYLE, &[state]), ACCOUNTS);
        assert_eq!(resume_page(ACTIONS, &[state]), ACCOUNTS);
    }
    assert_eq!(resume_page(ACTIONS, &[Account::Ready, Account::Checking]), ACTIONS);
    assert_eq!(resume_page(STYLE, &[Account::Ready]), STYLE);
    assert_eq!(resume_page(99, &[Account::Ready]), 0);
}

#[test]
fn only_a_confirmed_session_unlocks_actions() {
    let mut clients = crate::clients::State::default();
    for (status, expected) in [("Sin instalar", Account::Missing), ("Revisar sesión", Account::SignedOut),
        ("Verificando sesión", Account::Checking), ("Disponible", Account::Ready)] {
        clients.accounts.insert(CLIENTS[1], status.into());
        let states = account_states(&clients);
        assert_eq!(states[1], expected);
        assert_eq!(states.contains(&Account::Ready), expected == Account::Ready);
    }
}

#[test]
fn the_status_never_says_missing_when_a_session_is_all_it_needs() {
    assert_eq!(accounts_status(&[Account::Missing, Account::SignedOut]), Account::SignedOut.note());
    assert_eq!(accounts_status(&[Account::Missing; 2]), Account::Missing.note());
    assert_eq!(accounts_status(&[Account::SignedOut, Account::Checking]), "Buscando tus cuentas…");
    assert_eq!(accounts_status(&[Account::Ready, Account::SignedOut]), "1 lista");
}

#[test]
fn card_size_stays_proportional_and_centered_inside_room() {
    let (w, h) = card_size(1020.0, 680.0);
    assert_eq!((w, h), (620.0, 560.0));
    let (sw, sh) = card_size(520.0, 480.0);
    assert!(sw <= 448.0 && sh <= 430.0 && sw >= 440.0);
    let fade = hero_fade_ratio(h);
    assert!(fade > 0.36 && fade < 0.50, "{fade}");
}
