use std::ops::Deref;

use anchor_lang::{prelude::*, Accounts};

use crate::{
    check_advance_nonce_ix_if_needed,
    lending_market::{lending_operations, utils::is_update_reserve_config_mode_global_admin_only},
    state::{LendingMarket, Reserve, UpdateConfigMode},
    utils::seeds,
    xmsg, GlobalConfig, LendingError,
};

pub fn process(
    ctx: Context<UpdateReserveConfig>,
    mode: UpdateConfigMode,
    value: &[u8],
    skip_config_integrity_validation: bool,
) -> Result<()> {
    check_advance_nonce_ix_if_needed!(ctx.accounts);

    let reserve = &mut ctx.accounts.reserve.load_mut()?;
    let market = ctx.accounts.lending_market.load()?;

    let oracle_was_valid = reserve.config.token_info.is_oracle_config_valid();
    let reserve_usage_was_blocked = reserve.is_usage_blocked();

    xmsg!(
        "Updating reserve {:?} {} config with mode {:?}",
        ctx.accounts.reserve.key(),
        reserve.config.token_info.symbol(),
        mode,
    );
    xmsg!(
        "Market {:?} {}",
        ctx.accounts.lending_market.key(),
        market.get_name()
    );

    require!(
        !market.is_immutable()
            || (is_update_reserve_config_mode_global_admin_only(mode)
                && ctx.accounts.signer.key() == ctx.accounts.global_config.load()?.global_admin)
            || mode == UpdateConfigMode::UpdateReserveEmergencyMode,
        LendingError::OperationNotPermittedMarketImmutable
    );

    require!(
        reserve.has_initial_deposit(),
        LendingError::ReserveHasNotReceivedInitialDeposit
    );

    let clock = Clock::get()?;
    lending_operations::refresh_reserve(
        reserve,
        &clock,
        None,
        market.referral_fee_bps,
        market.reserve_rewards_max_apr_bps,
    )?;

    let previous_token_info = reserve.config.token_info;
    lending_operations::update_reserve_config(reserve, mode, value, &clock)?;
    if reserve.config.token_info != previous_token_info || reserve.config.is_emergency_mode() {
        lending_operations::invalidate_reserve_price(reserve);
    }
    let is_unblocking_reserve_usage = reserve_usage_was_blocked && !reserve.is_usage_blocked();

    if mode == UpdateConfigMode::UpdateReservePermissionedOps
        && reserve.config.permissioned_ops != 0
        && !market.is_permissioned_market()
    {
        xmsg!(
            "WARNING: reserve permissioned_ops set to {} but market has no permissioning_authority \
             - the flag is dormant until UpdatePermissioningAuthority is called on the market",
            reserve.config.permissioned_ops
        );
    }

    if skip_config_integrity_validation {
        require!(
            reserve.is_predeposit(market.min_initial_deposit_amount),
            LendingError::InvalidConfig
        );
        xmsg!("WARNING! Skipping validation of the config");
    } else {
       
        lending_operations::utils::validate_reserve_config_integrity_with_oracle_check(
            &reserve.config,
            &market,
            ctx.accounts.reserve.key(),
            oracle_was_valid || is_unblocking_reserve_usage,
        )?;
    }

   
    if is_unblocking_reserve_usage {
        require_keys_eq!(
            market.lending_market_owner,
            ctx.accounts.signer.key(),
            LendingError::InvalidSigner
        );
        xmsg!("Reserve usage is now allowed");
    }

    Ok(())
}

#[derive(Accounts)]
#[instruction(
    mode: UpdateConfigMode,
    value: Vec<u8>,
    skip_config_integrity_validation: bool,
)]
pub struct UpdateReserveConfig<'info> {
    #[account(constraint = lending_operations::utils::is_allowed_signer_to_update_reserve_config(
        signer.key(),
        mode,
        &value,
        lending_market.load()?.deref(),
        reserve.load()?.deref(),
        global_config.load()?.global_admin,
    ) @ LendingError::InvalidSigner)]
    signer: Signer<'info>,

    #[account(
        seeds = [seeds::GLOBAL_CONFIG_STATE],
        bump,
    )]
    global_config: AccountLoader<'info, GlobalConfig>,

    lending_market: AccountLoader<'info, LendingMarket>,

    #[account(mut,
        has_one = lending_market
    )]
    reserve: AccountLoader<'info, Reserve>,

    /// CHECK: Sysvar Instruction allowing introspection, fixed address
    #[account(address = ::solana_program::sysvar::instructions::ID)]
    pub instruction_sysvar_account: AccountInfo<'info>,
}
