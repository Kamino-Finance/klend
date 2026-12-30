use anchor_lang::{prelude::*, Accounts};

use crate::{
    check_advance_nonce_ix_if_needed, check_refresh_ixs,
    handler_refresh_obligation_farms_for_reserve::*,
    lending_market::{lending_checks, lending_operations},
    refresh_farms,
    state::{obligation::Obligation, LendingMarket, Reserve},
    utils::{seeds, FatAccountLoader},
    ReserveFarmKind,
};























pub fn process_v1(ctx: Context<SocializeLoss>, liquidity_amount: u64) -> Result<()> {
    check_refresh_ixs!(ctx.accounts, ctx.accounts.reserve, ReserveFarmKind::Debt);
    lending_checks::check_reserves_match_obligation(
        &ctx.accounts.obligation,
        &[&ctx.accounts.reserve],
        ctx.remaining_accounts,
    )?;
    process_impl(ctx.accounts, ctx.remaining_accounts, liquidity_amount)
}

pub fn process_v2(ctx: Context<SocializeLossV2>, liquidity_amount: u64) -> Result<()> {
    lending_checks::check_reserves_match_obligation(
        &ctx.accounts.socialize_loss_accounts.obligation,
        &[&ctx.accounts.socialize_loss_accounts.reserve],
        ctx.remaining_accounts,
    )?;
    process_impl(
        &ctx.accounts.socialize_loss_accounts,
        ctx.remaining_accounts,
        liquidity_amount,
    )?;
    refresh_farms!(
        &ctx.accounts.socialize_loss_accounts,
        &ctx.accounts.lending_market_authority,
        [(
            ctx.accounts.socialize_loss_accounts.reserve,
            ctx.accounts.farms_accounts,
            Debt,
        )],
    );
    Ok(())
}

fn process_impl(
    accounts: &SocializeLoss,
    remaining_accounts: &[AccountInfo],
    liquidity_amount: u64,
) -> Result<()> {
    check_advance_nonce_ix_if_needed!(accounts);

    let clock = Clock::get()?;

    let repay_reserve = &mut accounts.reserve.load_mut()?;
    let obligation = &mut accounts.obligation.load_mut()?;

    lending_operations::socialize_loss(
        repay_reserve,
        &accounts.reserve.key(),
        obligation,
        liquidity_amount,
        clock.slot,
        u64::try_from(clock.unix_timestamp).unwrap(),
        remaining_accounts.iter().map(|a| {
            FatAccountLoader::try_from(a).expect("Remaining account is not a valid deposit reserve")
        }),
    )?;

    Ok(())
}

#[derive(Accounts)]
pub struct SocializeLoss<'info> {
   
    pub lending_market_owner: Signer<'info>,

    #[account(mut,
        has_one = lending_market
    )]
    pub obligation: AccountLoader<'info, Obligation>,

    #[account(has_one = lending_market_owner)]
    pub lending_market: AccountLoader<'info, LendingMarket>,

    #[account(mut,
        has_one = lending_market
    )]
    pub reserve: AccountLoader<'info, Reserve>,

    /// CHECK: Sysvar Instruction allowing introspection, fixed address
    #[account(address = ::solana_program::sysvar::instructions::ID)]
    pub instruction_sysvar_account: AccountInfo<'info>,
}

#[derive(Accounts)]
pub struct SocializeLossV2<'info> {
    pub socialize_loss_accounts: SocializeLoss<'info>,
    pub farms_accounts: OptionalObligationFarmsAccounts<'info>,
    /// CHECK: The market's authority PDA, checked by `seeds`.
    #[account(
        seeds = [seeds::LENDING_MARKET_AUTH, socialize_loss_accounts.lending_market.key().as_ref()],
        bump = socialize_loss_accounts.lending_market.load()?.bump_seed as u8,
    )]
    pub lending_market_authority: AccountInfo<'info>,
    pub farms_program: Program<'info, farms::program::Farms>,
}
