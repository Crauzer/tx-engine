use super::*;
use crate::{Amount, AmountOverflow, ArithmeticOp};

fn amount(value: &str) -> Amount {
    value.parse().unwrap()
}

fn positive(value: &str) -> PositiveAmount {
    amount(value).try_into().unwrap()
}

fn tx(client: u16, kind: TxKind) -> Tx {
    Tx {
        client: ClientId(client),
        kind,
    }
}

fn deposit(client: u16, id: u32, value: &str) -> Tx {
    tx(
        client,
        TxKind::Deposit {
            id: TxId(id),
            amount: positive(value),
        },
    )
}

fn withdrawal(client: u16, id: u32, value: &str) -> Tx {
    tx(
        client,
        TxKind::Withdrawal {
            id: TxId(id),
            amount: positive(value),
        },
    )
}

fn dispute_action(client: u16, deposit: u32, action: DisputeAction) -> Tx {
    tx(
        client,
        TxKind::Dispute {
            deposit: TxId(deposit),
            action,
        },
    )
}

fn dispute(client: u16, deposit: u32) -> Tx {
    dispute_action(client, deposit, DisputeAction::Open)
}

fn resolve(client: u16, deposit: u32) -> Tx {
    dispute_action(client, deposit, DisputeAction::Resolve)
}

fn chargeback(client: u16, deposit: u32) -> Tx {
    dispute_action(client, deposit, DisputeAction::Chargeback)
}

/// Builds an engine from txs that must all succeed.
fn engine_with(txs: &[Tx]) -> Engine {
    let mut engine = Engine::default();
    for &tx in txs {
        engine.apply(tx).unwrap();
    }
    engine
}

/// `(available, held, total, locked)` of `client`.
fn balances(engine: &Engine, client: u16) -> (Amount, Amount, Amount, bool) {
    let account = engine.accounts[&ClientId(client)];
    (
        account.available(),
        account.held(),
        account.total(),
        account.is_locked(),
    )
}

#[test]
fn deposit_and_withdrawal_change_available_and_total() {
    let engine = engine_with(&[
        deposit(1, 1, "1.0"),
        deposit(1, 3, "2.0"),
        withdrawal(1, 4, "1.5"),
    ]);

    assert_eq!(
        balances(&engine, 1),
        (amount("1.5"), amount("0"), amount("1.5"), false)
    );
}

#[test]
fn withdrawal_beyond_available_is_refused_and_changes_nothing() {
    let mut engine = engine_with(&[deposit(2, 2, "2.0")]);

    assert_eq!(
        engine.apply(withdrawal(2, 5, "3.0")),
        Err(TxError::InsufficientFunds)
    );
    assert_eq!(
        balances(&engine, 2),
        (amount("2"), amount("0"), amount("2"), false)
    );
}

#[test]
fn withdrawal_of_exact_balance_empties_account() {
    let engine = engine_with(&[deposit(1, 1, "2.5"), withdrawal(1, 2, "2.5")]);

    assert_eq!(
        balances(&engine, 1),
        (amount("0"), amount("0"), amount("0"), false)
    );
}

#[test]
fn withdrawal_from_unknown_client_is_refused_without_creating_it() {
    let mut engine = Engine::default();

    assert_eq!(
        engine.apply(withdrawal(7, 1, "1")),
        Err(TxError::InsufficientFunds)
    );
    assert!(!engine.accounts.contains_key(&ClientId(7)));
}

#[test]
fn duplicate_deposit_id_is_refused() {
    let mut engine = engine_with(&[deposit(1, 1, "1")]);

    assert_eq!(engine.apply(deposit(1, 1, "5")), Err(TxError::DuplicateTx));
    assert_eq!(balances(&engine, 1).2, amount("1"));
}

#[test]
fn dispute_moves_funds_from_available_to_held() {
    let engine = engine_with(&[deposit(1, 1, "3"), deposit(1, 2, "2"), dispute(1, 1)]);

    assert_eq!(
        balances(&engine, 1),
        (amount("2"), amount("3"), amount("5"), false)
    );
}

#[test]
fn dispute_of_unknown_tx_is_ignored_without_creating_a_client() {
    let mut engine = engine_with(&[deposit(1, 1, "1")]);

    assert_eq!(engine.apply(dispute(2, 99)), Err(TxError::UnknownTx));
    assert!(!engine.accounts.contains_key(&ClientId(2)));
}

#[test]
fn withdrawal_cannot_be_disputed() {
    let mut engine = engine_with(&[deposit(1, 1, "5"), withdrawal(1, 2, "1")]);

    assert_eq!(engine.apply(dispute(1, 2)), Err(TxError::UnknownTx));
}

#[test]
fn dispute_from_another_client_is_refused() {
    let mut engine = engine_with(&[deposit(1, 1, "1"), deposit(2, 2, "1")]);

    assert_eq!(engine.apply(dispute(2, 1)), Err(TxError::ClientMismatch));
    assert_eq!(balances(&engine, 1).1, amount("0"));
}

#[test]
fn second_dispute_of_same_tx_is_refused() {
    let mut engine = engine_with(&[deposit(1, 1, "1"), dispute(1, 1)]);

    assert_eq!(engine.apply(dispute(1, 1)), Err(TxError::AlreadyDisputed));
    assert_eq!(balances(&engine, 1).1, amount("1"));
}

#[test]
fn dispute_of_spent_deposit_makes_available_negative() {
    let engine = engine_with(&[deposit(1, 1, "10"), withdrawal(1, 2, "8"), dispute(1, 1)]);

    assert_eq!(
        balances(&engine, 1),
        (amount("-8"), amount("10"), amount("2"), false)
    );
}

#[test]
fn negative_available_blocks_withdrawals() {
    let mut engine = engine_with(&[deposit(1, 1, "10"), withdrawal(1, 2, "8"), dispute(1, 1)]);

    assert_eq!(
        engine.apply(withdrawal(1, 3, "1")),
        Err(TxError::InsufficientFunds)
    );
}

#[test]
fn resolve_releases_held_funds() {
    let engine = engine_with(&[deposit(1, 1, "3"), dispute(1, 1), resolve(1, 1)]);

    assert_eq!(
        balances(&engine, 1),
        (amount("3"), amount("0"), amount("3"), false)
    );
}

#[test]
fn resolved_deposit_can_be_disputed_again() {
    let engine = engine_with(&[
        deposit(1, 1, "3"),
        dispute(1, 1),
        resolve(1, 1),
        dispute(1, 1),
    ]);

    assert_eq!(balances(&engine, 1).1, amount("3"));
}

#[test]
fn resolve_and_chargeback_require_an_open_dispute() {
    let mut engine = engine_with(&[deposit(1, 1, "3")]);

    assert_eq!(engine.apply(resolve(1, 1)), Err(TxError::NotDisputed));
    assert_eq!(engine.apply(chargeback(1, 1)), Err(TxError::NotDisputed));
    assert_eq!(engine.apply(resolve(1, 2)), Err(TxError::UnknownTx));
    assert_eq!(engine.apply(chargeback(1, 2)), Err(TxError::UnknownTx));
    assert_eq!(
        balances(&engine, 1),
        (amount("3"), amount("0"), amount("3"), false)
    );
}

#[test]
fn chargeback_removes_held_funds_and_locks_account() {
    let engine = engine_with(&[
        deposit(1, 1, "3"),
        deposit(1, 2, "4"),
        dispute(1, 1),
        chargeback(1, 1),
    ]);

    assert_eq!(
        balances(&engine, 1),
        (amount("4"), amount("0"), amount("4"), true)
    );
}

#[test]
fn chargeback_of_spent_deposit_leaves_negative_total() {
    let engine = engine_with(&[
        deposit(1, 1, "10"),
        withdrawal(1, 2, "8"),
        dispute(1, 1),
        chargeback(1, 1),
    ]);

    assert_eq!(
        balances(&engine, 1),
        (amount("-8"), amount("0"), amount("-8"), true)
    );
}

#[test]
fn locked_account_refuses_deposits_and_withdrawals() {
    let mut engine = engine_with(&[deposit(1, 1, "5"), dispute(1, 1), chargeback(1, 1)]);
    let before = balances(&engine, 1);

    assert_eq!(
        engine.apply(deposit(1, 2, "1")),
        Err(TxError::AccountLocked)
    );
    assert_eq!(
        engine.apply(withdrawal(1, 3, "1")),
        Err(TxError::AccountLocked)
    );
    assert_eq!(engine.apply(chargeback(1, 1)), Err(TxError::ChargedBack));
    assert_eq!(balances(&engine, 1), before);
}

#[test]
fn locked_account_still_settles_open_disputes() {
    let mut engine = engine_with(&[
        deposit(1, 1, "5"),
        deposit(1, 2, "3"),
        deposit(1, 3, "2"),
        dispute(1, 1),
        dispute(1, 2),
        dispute(1, 3),
        chargeback(1, 1),
    ]);

    engine.apply(resolve(1, 2)).unwrap();
    engine.apply(chargeback(1, 3)).unwrap();

    assert_eq!(
        balances(&engine, 1),
        (amount("3"), amount("0"), amount("3"), true)
    );
}

#[test]
fn refused_deposit_on_locked_account_does_not_record_tx_id() {
    let mut engine = engine_with(&[deposit(1, 1, "5"), dispute(1, 1), chargeback(1, 1)]);

    assert_eq!(
        engine.apply(deposit(1, 2, "1")),
        Err(TxError::AccountLocked)
    );
    assert!(!engine.deposits.contains_key(&TxId(2)));
}

#[test]
fn deposit_that_overflows_balance_is_refused() {
    let max = "79228162514264337593543950335";
    let mut engine = engine_with(&[deposit(1, 1, max)]);

    assert_eq!(
        engine.apply(deposit(1, 2, "1")),
        Err(TxError::Overflow(AmountOverflow {
            lhs: amount(max),
            op: ArithmeticOp::Add,
            rhs: amount("1"),
        }))
    );
    assert_eq!(balances(&engine, 1).2, amount(max));
    assert!(!engine.deposits.contains_key(&TxId(2)));
}
