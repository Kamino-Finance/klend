use anchor_lang::{prelude::*, Accounts};

use crate::{
    handler_deposit_reserve_liquidity_and_obligation_collateral::{self, *},
    handler_refresh_obligation,
    handler_refresh_obligation_farms_for_reserve::*,
    handler_withdraw_obligation_collateral_and_redeem_reserve_collateral::{self, *},
    lending_market::{lending_checks, lending_operations},
    refresh_farms,
    utils::{
        permissioning::{requires_permission_and_strip, PermissionedOp},
        Fraction,
    },
    LendingError, LtvMaxWithdrawalCheck, MaxReservesAsCollateralCheck, PriceStatusFlags,
    ReserveFarmKind,
};

pub fn process<'info>(
    ctx: Context<'info, DepositAndWithdraw<'info>>,
    liquidity_amount: u64,
    withdraw_collateral_amount: u64,
    final_max_reserves_as_collateral_check: MaxReservesAsCollateralCheck,
) -> Result<()> {
    lending_checks::check_reserves_match_obligation(
        &ctx.accounts.deposit_accounts.obligation,
        &[
            &ctx.accounts.deposit_accounts.reserve,
            &ctx.accounts.withdraw_accounts.withdraw_reserve,
        ],
        ctx.remaining_accounts,
    )?;
    require_neq!(
        ctx.accounts.deposit_accounts.reserve.key(),
        ctx.accounts.withdraw_accounts.withdraw_reserve.key(),
        LendingError::CannotUseSameReserve
    );
    let clock = Clock::get()?;

    let initial_ltv = {
        let obligation = ctx.accounts.deposit_accounts.obligation.load()?;

       
        require_gt!(
            obligation.deposited_value(),
            Fraction::ZERO,
            LendingError::ObligationDepositsEmpty
        );

       
        if !obligation.is_active_borrows_empty() {
            require!(
                !obligation
                    .last_update
                    .is_stale(clock.slot, PriceStatusFlags::ALL_CHECKS)?,
                LendingError::ObligationStale
            );
        }

        obligation.loan_to_value()
    };

    {
        handler_deposit_reserve_liquidity_and_obligation_collateral::process_impl(
            &ctx.accounts.deposit_accounts,
            liquidity_amount,
            MaxReservesAsCollateralCheck::Skip,
            ctx.remaining_accounts.last(),
        )?;
    }

   
   
   
   
    let remaining_accounts = {
        let lending_market = ctx.accounts.deposit_accounts.lending_market.load()?;
        let deposit_reserve = ctx.accounts.deposit_accounts.reserve.load()?;
        requires_permission_and_strip(
            &lending_market,
            &[&deposit_reserve],
            PermissionedOp::DEPOSIT,
            ctx.remaining_accounts,
        )
    };

    {
        let lending_market = ctx.accounts.deposit_accounts.lending_market.load()?;
        let mut reserve = ctx.accounts.deposit_accounts.reserve.load_mut()?;
        lending_operations::refresh_reserve(
            &mut reserve,
            &clock,
            None,
            lending_market.referral_fee_bps,
            lending_market.reserve_rewards_max_apr_bps,
        )?;
    }

    handler_refresh_obligation::refresh(
        &ctx.accounts.deposit_accounts.obligation,
        &ctx.accounts.deposit_accounts.lending_market,
        remaining_accounts,
    )?;

    let is_obligation_closed = {
        handler_withdraw_obligation_collateral_and_redeem_reserve_collateral::process_impl(
            &ctx.accounts.withdraw_accounts,
            withdraw_collateral_amount,
            LtvMaxWithdrawalCheck::LiquidationThreshold,
        )?
    };

    {
        let lending_market = ctx.accounts.withdraw_accounts.lending_market.load()?;
        let mut reserve = ctx.accounts.withdraw_accounts.withdraw_reserve.load_mut()?;
        lending_operations::refresh_reserve(
            &mut reserve,
            &clock,
            None,
            lending_market.referral_fee_bps,
            lending_market.reserve_rewards_max_apr_bps,
        )?;
    }

    if !is_obligation_closed {
        let is_full_withdrawal = {
            let obligation = ctx.accounts.withdraw_accounts.obligation.load()?;
            let final_deposit_amount = obligation
                .find_collateral_in_deposits(ctx.accounts.withdraw_accounts.withdraw_reserve.key())
                .map_or(0, |collateral| collateral.deposited_amount);
            final_deposit_amount == 0
        };

        let remaining_accounts: Vec<AccountInfo> = if is_full_withdrawal {
            let withdraw_reserve_key = ctx.accounts.withdraw_accounts.withdraw_reserve.key();
            let mut withdraw_reserve_found = false;
            remaining_accounts
                .iter()
                .filter_map(|account| {
                    if account.key() == withdraw_reserve_key && !withdraw_reserve_found {
                        withdraw_reserve_found = true;
                        None
                    } else {
                        Some(account.clone())
                    }
                })
                .collect()
        } else {
            remaining_accounts.to_vec()
        };

        handler_refresh_obligation::refresh(
            &ctx.accounts.deposit_accounts.obligation,
            &ctx.accounts.deposit_accounts.lending_market,
            remaining_accounts.as_slice(),
        )?;

        let mut obligation = ctx.accounts.withdraw_accounts.obligation.load_mut()?;
        obligation.last_update.mark_stale();

        let mut withdraw_reserve = ctx.accounts.withdraw_accounts.withdraw_reserve.load_mut()?;
        withdraw_reserve.last_update.mark_stale();
        let lending_market = ctx.accounts.withdraw_accounts.lending_market.load()?;

        lending_operations::utils::post_deposit_and_withdraw_obligation_enforcements(
            &obligation,
            &withdraw_reserve,
            &lending_market,
            initial_ltv,
            final_max_reserves_as_collateral_check,
        )?;
    }

    refresh_farms!(
        ctx.accounts.deposit_accounts,
        [
            (
                ctx.accounts.deposit_accounts.reserve,
                ctx.accounts.deposit_farms_accounts,
                Collateral,
            ),
            (
                ctx.accounts.withdraw_accounts.withdraw_reserve,
                ctx.accounts.withdraw_farms_accounts,
                Collateral,
            ),
        ],
    );

    Ok(())
}

#[derive(Accounts)]
pub struct DepositAndWithdraw<'info> {
    #[account(
        constraint = deposit_accounts.owner.key()          == withdraw_accounts.owner.key()          @ LendingError::ObligationOwnersMustMatch,
        constraint = deposit_accounts.obligation.key()     == withdraw_accounts.obligation.key()     @ LendingError::ObligationsMustMatch,
        constraint = deposit_accounts.lending_market.key() == withdraw_accounts.lending_market.key() @ LendingError::LendingMarketsMustMatch,
    )]
    pub deposit_accounts: DepositReserveLiquidityAndObligationCollateral<'info>,
    pub withdraw_accounts: WithdrawObligationCollateralAndRedeemReserveCollateral<'info>,
    pub deposit_farms_accounts: OptionalObligationFarmsAccounts<'info>,
    pub withdraw_farms_accounts: OptionalObligationFarmsAccounts<'info>,
    pub farms_program: Program<'info, farms::program::Farms>,
}
