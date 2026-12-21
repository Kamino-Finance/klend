use anchor_lang::{prelude::*, Accounts};

use crate::{
    lending_market::lending_operations,
    state::{obligation::Obligation, LendingMarket},
    utils::accounts::ObligationRemainingAccounts,
};

pub fn process<'info>(ctx: Context<'info, RefreshObligation<'info>>) -> Result<()> {
    refresh(
        &ctx.accounts.obligation,
        &ctx.accounts.lending_market,
        ctx.remaining_accounts,
    )
}




pub(crate) fn refresh<'info>(
    obligation: &AccountLoader<'info, Obligation>,
    lending_market: &AccountLoader<'info, LendingMarket>,
    remaining_accounts: &[AccountInfo<'info>],
) -> Result<()> {
    let obligation = &mut obligation.load_mut()?;
    let clock = &Clock::get()?;
    let lending_market = &lending_market.load()?;
    let other_accounts = ObligationRemainingAccounts::parse(obligation, remaining_accounts)?;

    lending_operations::refresh_obligation(
        &crate::ID,
        obligation,
        lending_market,
        clock,
        other_accounts.deposit_reserves(),
        other_accounts.borrow_reserves(),
        other_accounts.referrer_token_states(),
    )?;

    Ok(())
}

#[derive(Accounts)]
pub struct RefreshObligation<'info> {
    pub lending_market: AccountLoader<'info, LendingMarket>,
    #[account(mut, has_one = lending_market)]
    pub obligation: AccountLoader<'info, Obligation>,
   
   
   
   
   
   
   
   
}
