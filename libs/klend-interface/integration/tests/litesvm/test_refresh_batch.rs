use klend_interface::{
    state::{from_account_data, Reserve},
    Fraction,
};
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;

use super::setup::{self, build_reserve_info};

/// Execute `refresh_reserves_batch` against the real klend program via LiteSVM.
///
/// This catches account layout mismatches (e.g. missing lending_market) that
/// unit-level account-count checks cannot detect.
#[test]
fn test_refresh_reserves_batch_executes_on_chain() {
    let mut env = setup::setup_full_env();

    let user = Keypair::new();
    env.svm.airdrop(&user.pubkey(), 10_000_000_000).unwrap();

    let reserve_info = build_reserve_info(&env);
    let ix = klend_interface::helpers::refresh_reserves_batch(&[reserve_info], false);

    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&user.pubkey()),
        &[&user],
        env.svm.latest_blockhash(),
    );
    env.svm
        .send_transaction(tx)
        .expect("refresh_reserves_batch should succeed on-chain");

    let account = env.svm.get_account(&env.reserve.pubkey()).unwrap();
    let reserve = from_account_data::<Reserve>(&account.data).unwrap();
    assert!(
        reserve.liquidity.market_price_last_updated_ts > 0,
        "batch refresh should write the Scope price timestamp"
    );
    assert_ne!(
        reserve.last_update.price_status, 0,
        "batch refresh should set price status flags"
    );
    assert_eq!(reserve.market_price(), Fraction::from_num(1).to_bits());
}

#[test]
fn test_refresh_reserves_batch_without_price_updates_executes_on_chain() {
    let mut env = setup::setup_full_env();
    let second_reserve = Keypair::new();
    setup::init_reserve(
        &mut env.svm,
        &env.admin,
        &env.lending_market,
        &second_reserve,
        &env.liquidity_mint,
    );
    setup::configure_reserve(
        &mut env.svm,
        &env.admin,
        &env.lending_market.pubkey(),
        &second_reserve.pubkey(),
        &env.scope_prices,
    );
    let reserves = [
        build_reserve_info(&env),
        setup::build_reserve_info_for(
            &second_reserve.pubkey(),
            &env.lending_market.pubkey(),
            &env.liquidity_mint,
            &env.scope_prices,
        ),
    ];
    let ix = klend_interface::helpers::refresh_reserves_batch(&reserves, true);
    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&env.admin.pubkey()),
        &[&env.admin],
        env.svm.latest_blockhash(),
    );
    env.svm
        .send_transaction(tx)
        .expect("refresh_reserves_batch without price updates should succeed on-chain");
}
