use anchor_lang::{prelude::*, Accounts, Result};

use crate::{
    fraction::FractionExtra,
    lending_market::lending_operations,
    state::Reserve,
    utils::{constraints, prices::get_price, PROGRAM_VERSION},
    xmsg, LendingError, LendingMarket,
};

pub fn process(ctx: Context<RefreshReserve>) -> Result<()> {
    let clock = &Clock::get()?;
    let reserve = &mut ctx.accounts.reserve.load_mut()?;
    let lending_market = &ctx.accounts.lending_market.load()?;

    constraints::check_remaining_accounts(&ctx)?;

    require!(
        reserve.version == PROGRAM_VERSION as u64,
        LendingError::ReserveDeprecated
    );

    let price_res = if reserve.config.is_emergency_mode()
        || !reserve.config.token_info.is_oracle_config_valid()
    {
        lending_operations::PriceUpdate::Invalidate
    } else {
        get_price(
            &reserve.config.token_info,
            ctx.accounts.scope_prices.as_ref(),
            clock,
        )?
    };

    lending_operations::refresh_reserve_with_price_update(
        reserve,
        clock,
        price_res,
        lending_market.referral_fee_bps,
        lending_market.reserve_rewards_max_apr_bps,
    )?;

    xmsg!(
        "Token: {} Price: {}",
        &reserve.config.token_info.symbol(),
        reserve.liquidity.get_market_price().to_display()
    );

    Ok(())
}

#[derive(Accounts)]
pub struct RefreshReserve<'info> {
    #[account(mut,
        has_one = lending_market,
    )]
    pub reserve: AccountLoader<'info, Reserve>,

    pub lending_market: AccountLoader<'info, LendingMarket>,

    /// CHECK: Deprecated, never read.
    pub deprecated_pyth_oracle: Option<AccountInfo<'info>>,

    /// CHECK: Deprecated, never read.
    pub deprecated_switchboard_price_oracle: Option<AccountInfo<'info>>,
    /// CHECK: Deprecated, never read.
    pub deprecated_switchboard_twap_oracle: Option<AccountInfo<'info>>,

    /// CHECK: Key and data verified by the Scope price reader.
    pub scope_prices: Option<AccountInfo<'info>>,
}
