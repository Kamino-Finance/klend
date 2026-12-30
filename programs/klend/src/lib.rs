#![allow(clippy::result_large_err)]
#![allow(deprecated)] //Needed as anchor will use the deprecated functions automatically

use anchor_lang::prelude::*;


#[macro_use]
mod msg_ban;

mod handlers;
pub mod lending_market;
pub mod state;
pub mod utils;

pub use handlers::{
    handler_clone_reserve_config::ReserveConfigCustomizationArgs,
    handler_set_borrow_order::BorrowOrderConfigArgs,
};
pub use lending_market::lending_operations::utils::validate_reserve_config_integrity;
use utils::constraints::emergency_mode_disabled;
use withdraw_ticket::ProgressCallbackType;

use crate::handlers::*;
pub use crate::{
    handlers::handler_calculate_ctoken_exchange_rate::ExchangeRateWithDecimals, state::*,
    utils::fraction,
};

#[cfg(feature = "staging")]
declare_id!("SLendK7ySfcEzyaFqy93gDnD3RtrpXJcnRwb6zFHJSh");

#[cfg(not(feature = "staging"))]
declare_id!("KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD");

#[cfg(not(feature = "no-entrypoint"))]
solana_security_txt::security_txt! {
    name: "Kamino Lending",
    project_url: "https://kamino.finance/",
    contacts: "email:security@kamino.finance",
    policy: "https://github.com/Kamino-Finance/audits/blob/master/docs/SECURITY.md",
    preferred_languages: "en",
    auditors: "OtterSec, Offside Labs, Certora, Sec3"
}

#[program]
pub mod kamino_lending {
    use super::*;

   
    pub fn init_lending_market(
        ctx: Context<InitLendingMarket>,
       
        quote_currency: [u8; 32],
    ) -> Result<()> {
        handler_init_lending_market::process(ctx, quote_currency)
    }

    pub fn update_lending_market(
        ctx: Context<UpdateLendingMarket>,
        mode: u64,
        value: [u8; VALUE_BYTE_MAX_ARRAY_LEN_MARKET_UPDATE],
    ) -> Result<()> {
        handler_update_lending_market::process(ctx, mode, value)
    }

    pub fn update_lending_market_owner(ctx: Context<UpdateLendingMarketOwner>) -> Result<()> {
        handler_update_lending_market_owner::process(ctx)
    }

    pub fn init_reserve<'info>(ctx: Context<'info, InitReserve<'info>>) -> Result<()> {
        handler_init_reserve::process(ctx)
    }

    pub fn clone_reserve_config<'info>(
        ctx: Context<'info, CloneReserveConfig<'info>>,
        customizations: ReserveConfigCustomizationArgs,
    ) -> Result<()> {
        handler_clone_reserve_config::process(ctx, customizations)
    }

    pub fn init_farms_for_reserve(ctx: Context<InitFarmsForReserve>, mode: u8) -> Result<()> {
        handler_init_farms_for_reserve::process(ctx, mode)
    }

    pub fn update_reserve_config(
        ctx: Context<UpdateReserveConfig>,
        mode: UpdateConfigMode,
        value: Vec<u8>,
        skip_config_integrity_validation: bool,
    ) -> Result<()> {
        handler_update_reserve_config::process(ctx, mode, &value, skip_config_integrity_validation)
    }

    pub fn redeem_fees(ctx: Context<RedeemFees>) -> Result<()> {
        handler_redeem_fees::process(ctx)
    }

    pub fn withdraw_protocol_fee(ctx: Context<WithdrawProtocolFees>, amount: u64) -> Result<()> {
        handler_withdraw_protocol_fees::process(ctx, amount)
    }

    pub fn seed_deposit_on_init_reserve(ctx: Context<SeedDepositOnInitReserve>) -> Result<()> {
        handler_seed_deposit_on_init_reserve::process(ctx)
    }


    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn topup_reserve_rewards(ctx: Context<TopupReserveRewards>, amount: u64) -> Result<()> {
        handler_topup_reserve_rewards::process(ctx, amount)
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    pub fn socialize_loss(ctx: Context<SocializeLoss>, liquidity_amount: u64) -> Result<()> {
        handler_socialize_loss::process_v1(ctx, liquidity_amount)
    }

    pub fn socialize_loss_v2(ctx: Context<SocializeLossV2>, liquidity_amount: u64) -> Result<()> {
        handler_socialize_loss::process_v2(ctx, liquidity_amount)
    }

    pub fn mark_obligation_for_deleveraging(
        ctx: Context<MarkObligationForDeleveraging>,
        autodeleverage_target_ltv_pct: u8,
    ) -> Result<()> {
        handler_mark_obligation_for_deleveraging::process(ctx, autodeleverage_target_ltv_pct)
    }

   
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn refresh_reserve(ctx: Context<RefreshReserve>) -> Result<()> {
        handler_refresh_reserve::process(ctx)
    }

    pub fn refresh_reserves_batch(
        ctx: Context<RefreshReservesBatch>,
        skip_price_updates: bool,
    ) -> Result<()> {
        handler_refresh_reserves_batch::process(ctx, skip_price_updates)
    }

    pub fn calculate_ctoken_exchange_rate(
        ctx: Context<CalculateCTokenExchangeRate>,
    ) -> Result<ExchangeRateWithDecimals> {
        handler_calculate_ctoken_exchange_rate::process(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn deposit_reserve_liquidity(
        ctx: Context<DepositReserveLiquidity>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_deposit_reserve_liquidity::process(ctx, liquidity_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn redeem_reserve_collateral(
        ctx: Context<RedeemReserveCollateral>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_redeem_reserve_collateral::process(ctx, collateral_amount)
    }

    pub fn init_obligation(ctx: Context<InitObligation>, args: InitObligationArgs) -> Result<()> {
        handler_init_obligation::process(ctx, args)
    }

    pub fn init_obligation_farms_for_reserve(
        ctx: Context<InitObligationFarmsForReserve>,
        mode: u8,
    ) -> Result<()> {
        handler_init_obligation_farms_for_reserve::process(ctx, mode)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.base_accounts.lending_market))]
    pub fn refresh_obligation_farms_for_reserve(
        ctx: Context<RefreshObligationFarmsForReserve>,
        mode: u8,
    ) -> Result<()> {
        handler_refresh_obligation_farms_for_reserve::process_refresh_obligation_farms_for_reserve(
            ctx, mode,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn refresh_obligation<'info>(ctx: Context<'info, RefreshObligation<'info>>) -> Result<()> {
        handler_refresh_obligation::process(ctx)
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn deposit_obligation_collateral(
        ctx: Context<DepositObligationCollateral>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_deposit_obligation_collateral::process_v1(ctx, collateral_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.deposit_accounts.lending_market))]
    pub fn deposit_obligation_collateral_v2(
        ctx: Context<DepositObligationCollateralV2>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_deposit_obligation_collateral::process_v2(ctx, collateral_amount)
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn withdraw_obligation_collateral(
        ctx: Context<WithdrawObligationCollateral>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_withdraw_obligation_collateral::process_v1(ctx, collateral_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.withdraw_accounts.lending_market))]
    pub fn withdraw_obligation_collateral_v2(
        ctx: Context<WithdrawObligationCollateralV2>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_withdraw_obligation_collateral::process_v2(ctx, collateral_amount)
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn borrow_obligation_liquidity<'info>(
        ctx: Context<'info, BorrowObligationLiquidity<'info>>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_borrow_obligation_liquidity::process_v1(ctx, liquidity_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.borrow_accounts.lending_market))]
    pub fn borrow_obligation_liquidity_v2<'info>(
        ctx: Context<'info, BorrowObligationLiquidityV2<'info>>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_borrow_obligation_liquidity::process_v2(ctx, liquidity_amount)
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn repay_obligation_liquidity(
        ctx: Context<RepayObligationLiquidity>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_repay_obligation_liquidity::process_v1(ctx, liquidity_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.repay_accounts.lending_market))]
    pub fn repay_obligation_liquidity_v2(
        ctx: Context<RepayObligationLiquidityV2>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_repay_obligation_liquidity::process_v2(ctx, liquidity_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.repay_accounts.lending_market))]
    pub fn repay_and_withdraw_and_redeem<'info>(
        ctx: Context<'info, RepayAndWithdraw<'info>>,
        repay_amount: u64,
        withdraw_collateral_amount: u64,
    ) -> Result<()> {
        handler_repay_and_withdraw_redeem::process(ctx, repay_amount, withdraw_collateral_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.deposit_accounts.lending_market))]
    pub fn deposit_and_withdraw<'info>(
        ctx: Context<'info, DepositAndWithdraw<'info>>,
        liquidity_amount: u64,
        withdraw_collateral_amount: u64,
    ) -> Result<()> {
        handler_deposit_and_withdraw::process(
            ctx,
            liquidity_amount,
            withdraw_collateral_amount,
            MaxReservesAsCollateralCheck::Perform,
        )
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn deposit_reserve_liquidity_and_obligation_collateral(
        ctx: Context<DepositReserveLiquidityAndObligationCollateral>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_deposit_reserve_liquidity_and_obligation_collateral::process_v1(
            ctx,
            liquidity_amount,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.deposit_accounts.lending_market))]
    pub fn deposit_reserve_liquidity_and_obligation_collateral_v2(
        ctx: Context<DepositReserveLiquidityAndObligationCollateralV2>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_deposit_reserve_liquidity_and_obligation_collateral::process_v2(
            ctx,
            liquidity_amount,
        )
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn withdraw_obligation_collateral_and_redeem_reserve_collateral(
        ctx: Context<WithdrawObligationCollateralAndRedeemReserveCollateral>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_withdraw_obligation_collateral_and_redeem_reserve_collateral::process_v1(
            ctx,
            collateral_amount,
        )?;
        Ok(())
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.withdraw_accounts.lending_market))]
    pub fn withdraw_obligation_collateral_and_redeem_reserve_collateral_v2(
        ctx: Context<WithdrawObligationCollateralAndRedeemReserveCollateralV2>,
        collateral_amount: u64,
    ) -> Result<()> {
        handler_withdraw_obligation_collateral_and_redeem_reserve_collateral::process_v2(
            ctx,
            collateral_amount,
        )
    }

    #[deprecated(
        since = "1.8.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn liquidate_obligation_and_redeem_reserve_collateral(
        ctx: Context<LiquidateObligationAndRedeemReserveCollateral>,
        liquidity_amount: u64,
        min_received_liquidity_amount: u64,
        max_allowed_ltv_override_percent: u64,
    ) -> Result<()> {
        handler_liquidate_obligation_and_redeem_reserve_collateral::process_v1(
            ctx,
            liquidity_amount,
            min_received_liquidity_amount,
            max_allowed_ltv_override_percent,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.liquidation_accounts.lending_market))]
    pub fn liquidate_obligation_and_redeem_reserve_collateral_v2(
        ctx: Context<LiquidateObligationAndRedeemReserveCollateralV2>,
        liquidity_amount: u64,
        min_received_liquidity_amount: u64,
        max_allowed_ltv_override_percent: u64,
    ) -> Result<()> {
        handler_liquidate_obligation_and_redeem_reserve_collateral::process_v2(
            ctx,
            liquidity_amount,
            min_received_liquidity_amount,
            max_allowed_ltv_override_percent,
        )
    }





























    #[access_control(emergency_mode_disabled(&ctx.accounts.order_execution_accounts.lending_market))]
    pub fn execute_obligation_order<'info>(
        ctx: Context<'info, ExecuteObligationOrder<'info>>,
        order_index: u8,
        expected_opportunity_type: u8,
        max_given_liquidity_amount: u64,
        min_received_liquidity_amount: u64,
    ) -> Result<()> {
        handler_execute_obligation_order::process(
            ctx,
            order_index,
            expected_opportunity_type,
            max_given_liquidity_amount,
            min_received_liquidity_amount,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn flash_repay_reserve_liquidity(
        ctx: Context<FlashRepayReserveLiquidity>,
        liquidity_amount: u64,
        borrow_instruction_index: u8,
    ) -> Result<()> {
        handler_flash_repay_reserve_liquidity::process(
            ctx,
            liquidity_amount,
            borrow_instruction_index,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn flash_borrow_reserve_liquidity(
        ctx: Context<FlashBorrowReserveLiquidity>,
        liquidity_amount: u64,
    ) -> Result<()> {
        handler_flash_borrow_reserve_liquidity::process(ctx, liquidity_amount)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn request_elevation_group(
        ctx: Context<RequestElevationGroup>,
        elevation_group: u8,
    ) -> Result<()> {
        handler_request_elevation_group::process(ctx, elevation_group)
    }

    pub fn init_referrer_token_state(ctx: Context<InitReferrerTokenState>) -> Result<()> {
        handler_init_referrer_token_state::process(ctx)
    }

    pub fn init_user_metadata(
        ctx: Context<InitUserMetadata>,
        user_lookup_table: Pubkey,
    ) -> Result<()> {
        handler_init_user_metadata::process(ctx, user_lookup_table)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn withdraw_referrer_fees(ctx: Context<WithdrawReferrerFees>) -> Result<()> {
        handler_withdraw_referrer_fees::process(ctx)
    }

    pub fn init_referrer_state_and_short_url(
        ctx: Context<InitReferrerStateAndShortUrl>,
        short_url: String,
    ) -> Result<()> {
        handler_init_referrer_state_and_short_url::process(ctx, short_url)
    }

    pub fn delete_referrer_state_and_short_url(
        ctx: Context<DeleteReferrerStateAndShortUrl>,
    ) -> Result<()> {
        handler_delete_referrer_state_and_short_url::process(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn set_obligation_order(
        ctx: Context<SetObligationOrder>,
        index: u8,
        order: ObligationOrder,
        min_expected_current_opportunity_parameter_sf: u128,
    ) -> Result<()> {
        handler_set_obligation_order::process(
            ctx,
            index,
            order,
            min_expected_current_opportunity_parameter_sf,
        )
    }

    #[deprecated(
        since = "1.23.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn set_borrow_order(
        ctx: Context<SetBorrowOrder>,
        order_config: BorrowOrderConfigArgs,
        min_expected_current_remaining_debt_amount: u64,
    ) -> Result<()> {
        handler_set_borrow_order::process_v1(
            ctx,
            order_config,
            min_expected_current_remaining_debt_amount,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn set_borrow_order_v2(
        ctx: Context<SetBorrowOrder>,
        order_idx: u8,
        order_config: BorrowOrderConfigArgs,
        min_expected_current_remaining_debt_amount: u64,
    ) -> Result<()> {
        handler_set_borrow_order::process_v2(
            ctx,
            order_idx,
            order_config,
            min_expected_current_remaining_debt_amount,
        )
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn update_obligation_config(
        ctx: Context<UpdateObligationConfig>,
        mode: UpdateObligationConfigMode,
        value: Vec<u8>,
    ) -> Result<()> {
        handler_update_obligation_config::process(ctx, mode, &value)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.rollover_accounts.lending_market))]
    pub fn rollover_fixed_term_borrow<'info>(
        ctx: Context<'info, RolloverFixedTermBorrow<'info>>,
    ) -> Result<()> {
        handler_rollover_fixed_term_borrow::process(ctx)
    }

    #[deprecated(
        since = "1.23.0",
        note = "Please use `_v2` variant of the handler instead"
    )]
    #[access_control(emergency_mode_disabled(&ctx.accounts.borrow_accounts.lending_market))]
    pub fn fill_borrow_order<'info>(ctx: Context<'info, FillBorrowOrder<'info>>) -> Result<()> {
        handler_fill_borrow_order::process_v1(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.borrow_accounts.lending_market))]
    pub fn fill_borrow_order_v2<'info>(
        ctx: Context<'info, FillBorrowOrder<'info>>,
        order_idx: u8,
    ) -> Result<()> {
        handler_fill_borrow_order::process_v2(ctx, order_idx)
    }

   
    pub fn initiate_obligation_ownership_transfer(
        ctx: Context<InitiateObligationOwnershipTransfer>,
        new_owner: Pubkey,
    ) -> Result<()> {
        handler_initiate_obligation_ownership_transfer::process(ctx, new_owner)
    }

    pub fn approve_obligation_ownership_transfer(
        ctx: Context<ApproveObligationOwnershipTransfer>,
    ) -> Result<()> {
        handler_approve_obligation_ownership_transfer::process(ctx)
    }

    pub fn accept_obligation_ownership(ctx: Context<AcceptObligationOwnership>) -> Result<()> {
        handler_accept_obligation_ownership_transfer::process(ctx)
    }

    pub fn abort_obligation_ownership_transfer(
        ctx: Context<AbortObligationOwnershipTransfer>,
    ) -> Result<()> {
        handler_abort_obligation_ownership_transfer::process(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn enqueue_to_withdraw(
        ctx: Context<EnqueueToWithdraw>,
        collateral_amount: u64,
        progress_callback_type: ProgressCallbackType,
    ) -> Result<()> {
        handler_enqueue_to_withdraw::process(ctx, collateral_amount, progress_callback_type)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn withdraw_queued_liquidity(ctx: Context<WithdrawQueuedLiquidity>) -> Result<bool> {
        handler_withdraw_queued_liquidity::process(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    #[allow(unused_variables)]
    pub fn recover_invalid_ticket_collateral(
        ctx: Context<RecoverInvalidTicketCollateral>,
        ticket_sequence_number: u64,
    ) -> Result<()> {
        handler_recover_invalid_ticket_collateral::process(ctx)
    }

    #[access_control(emergency_mode_disabled(&ctx.accounts.lending_market))]
    pub fn cancel_withdraw_ticket(
        ctx: Context<CancelWithdrawTicket>,
        ticket_sequence_number: u64,
        collateral_amount_to_cancel: u64,
    ) -> Result<()> {
        handler_cancel_withdraw_ticket::process(
            ctx,
            ticket_sequence_number,
            collateral_amount_to_cancel,
        )
    }

    pub fn init_global_config(ctx: Context<InitGlobalConfig>) -> Result<()> {
        handler_init_global_config::process(ctx)
    }

    pub fn update_global_config(
        ctx: Context<UpdateGlobalConfig>,
        mode: UpdateGlobalConfigMode,
        value: Vec<u8>,
    ) -> Result<()> {
        handler_update_global_config::process(ctx, mode, &value)
    }

    pub fn update_global_config_admin(ctx: Context<UpdateGlobalConfigAdmin>) -> Result<()> {
        handler_update_global_config_admin::process(ctx)
    }

   
   
    #[cfg(feature = "idl-build")]
    pub fn idl_missing_types(
        _ctx: Context<IdlMissingTypes>,
        _reserve_farm_kind: ReserveFarmKind,
        _fee_calculation: FeeCalculation,
        _reserve_status: ReserveStatus,
        _update_config_mode: UpdateConfigMode,
        _update_lending_market_config_value: UpdateLendingMarketConfigValue,
        _update_lending_market_config_mode: UpdateLendingMarketMode,
    ) -> Result<()> {
        unreachable!("This should never be called")
    }
}

#[cfg(feature = "idl-build")]
#[derive(Accounts)]
pub struct IdlMissingTypes {}

#[error_code]
#[derive(PartialEq, Eq, strum::EnumString, num_enum::TryFromPrimitive)]
pub enum LendingError {
    #[msg("Market authority is invalid")]
    InvalidMarketAuthority,
    #[msg("Market owner is invalid")]
    InvalidMarketOwner,
    #[msg("Input account owner is not the program address")]
    InvalidAccountOwner,
    #[msg("Input amount is invalid")]
    InvalidAmount,
    #[msg("Input config value is invalid")]
    InvalidConfig,
    #[msg("Signer is not allowed to perform this action")]
    InvalidSigner,
    #[msg("Invalid account input")]
    InvalidAccountInput,
    #[msg("Math operation overflow")]
    MathOverflow,
    #[msg("Insufficient liquidity available")]
    InsufficientLiquidity,
    #[msg("Reserve state needs to be refreshed")]
    ReserveStale,
    #[msg("Withdraw amount too small")]
    WithdrawTooSmall,
    #[msg("Withdraw amount too large")]
    WithdrawTooLarge,
    #[msg("Borrow amount too small to receive liquidity after fees")]
    BorrowTooSmall,
    #[msg("Borrow amount too large for deposited collateral")]
    BorrowTooLarge,
    #[msg("Repay amount too small to transfer liquidity")]
    RepayTooSmall,
    #[msg("Liquidation amount too small to receive collateral")]
    LiquidationTooSmall,
    #[msg("Cannot liquidate healthy obligations")]
    ObligationHealthy,
    #[msg("Obligation state needs to be refreshed")]
    ObligationStale,
    #[msg("Obligation reserve limit exceeded")]
    ObligationReserveLimit,
    #[msg("Obligation owner is invalid")]
    InvalidObligationOwner,
    #[msg("Obligation deposits are empty")]
    ObligationDepositsEmpty,
    #[msg("Obligation borrows are empty")]
    ObligationBorrowsEmpty,
    #[msg("Obligation deposits have zero value")]
    ObligationDepositsZero,
    #[msg("Obligation borrows have zero value")]
    ObligationBorrowsZero,
    #[msg("Invalid obligation collateral")]
    InvalidObligationCollateral,
    #[msg("Invalid obligation liquidity")]
    InvalidObligationLiquidity,
    #[msg("Obligation collateral is empty")]
    ObligationCollateralEmpty,
    #[msg("Obligation liquidity is empty")]
    ObligationLiquidityEmpty,
    #[msg("Interest rate is negative")]
    NegativeInterestRate,
    #[msg("Input oracle config is invalid")]
    InvalidOracleConfig,
    #[msg("Insufficient protocol fees to claim or no liquidity available")]
    InsufficientProtocolFeesToRedeem,
    #[msg("No cpi flash borrows allowed")]
    FlashBorrowCpi,
    #[msg("No corresponding repay found for flash borrow")]
    NoFlashRepayFound,
    #[msg("Invalid repay found")]
    InvalidFlashRepay,
    #[msg("No cpi flash repays allowed")]
    FlashRepayCpi,
    #[msg("Multiple flash borrows not allowed in the same transaction")]
    MultipleFlashBorrows,
    #[msg("Flash loans are disabled for this reserve")]
    FlashLoansDisabled,
    #[msg("[DEPRECATED] Switchboard error")]
    DeprecatedSwitchboardV2Error,
    #[msg("Cannot deserialize the scope price account")]
    CouldNotDeserializeScope,
    #[msg("Price too old")]
    PriceTooOld,
    #[msg("Price too divergent from twap")]
    PriceTooDivergentFromTwap,
    #[msg("Invalid twap price")]
    InvalidTwapPrice,
    #[msg("Emergency mode is enabled")]
    GlobalEmergencyMode,
    #[msg("Invalid lending market config")]
    InvalidFlag,
    #[msg("Price is not valid")]
    PriceNotValid,
    #[msg("Price is bigger than allowed by heuristic")]
    PriceIsBiggerThanHeuristic,
    #[msg("Price lower than allowed by heuristic")]
    PriceIsLowerThanHeuristic,
    #[msg("Price is zero")]
    PriceIsZero,
    #[msg("Price confidence too wide")]
    PriceConfidenceTooWide,
    #[msg("Conversion between integers failed")]
    IntegerOverflow,
    #[msg("This reserve does not have a farm")]
    NoFarmForReserve,
    #[msg("Wrong instruction at expected position")]
    IncorrectInstructionInPosition,
    #[msg("No price found")]
    NoPriceFound,
    #[msg("Invalid Twap configuration: Twap is enabled but one of the enabled price doesn't have a twap")]
    InvalidTwapConfig,
    #[msg("[DEPRECATED] Pyth price account does not match configuration")]
    DeprecatedInvalidPythPriceAccount,
    #[msg("[DEPRECATED] Switchboard account(s) do not match configuration")]
    DeprecatedInvalidSwitchboardAccount,
    #[msg("Scope price account does not match configuration")]
    InvalidScopePriceAccount,
    #[msg("The obligation has one collateral with an LTV set to 0. Withdraw it before withdrawing other collaterals")]
    ObligationCollateralLtvZero,
    #[msg("Seeds must be default pubkeys for tag 0, and mint addresses for tag 1 or 2")]
    InvalidObligationSeedsValue,
    #[msg("[DEPRECATED] Obligation id must be 0")]
    DeprecatedInvalidObligationId,
    #[msg("Invalid borrow rate curve point")]
    InvalidBorrowRateCurvePoint,
    #[msg("Invalid utilization rate")]
    InvalidUtilizationRate,
    #[msg("Obligation hasn't been fully liquidated and debt cannot be socialized.")]
    CannotSocializeObligationWithCollateral,
    #[msg("Obligation has no borrows or deposits.")]
    ObligationEmpty,
    #[msg("Withdrawal cap is reached")]
    WithdrawalCapReached,
    #[msg("The last interval start timestamp is greater than the current timestamp")]
    LastTimestampGreaterThanCurrent,
    #[msg("The reward amount is less than the minimum acceptable received liquidity")]
    LiquidationRewardTooSmall,
    #[msg("Isolated Asset Tier Violation")]
    IsolatedAssetTierViolation,
    #[msg("The obligation's elevation group and the reserve's are not the same")]
    InconsistentElevationGroup,
    #[msg("The elevation group chosen for the reserve does not exist in the lending market")]
    InvalidElevationGroup,
    #[msg("The elevation group updated has wrong parameters set")]
    InvalidElevationGroupConfig,
    #[msg("The current obligation must have most or all its debt repaid before changing the elevation group")]
    UnhealthyElevationGroupLtv,
    #[msg("Elevation group does not accept any new loans or any new borrows/withdrawals")]
    ElevationGroupNewLoansDisabled,
    #[msg("Reserve was deprecated, no longer usable")]
    ReserveDeprecated,
    #[msg("Referrer account not initialized")]
    ReferrerAccountNotInitialized,
    #[msg("Referrer account mint does not match the operation reserve mint")]
    ReferrerAccountMintMissmatch,
    #[msg("Referrer account address is not a valid program address")]
    ReferrerAccountWrongAddress,
    #[msg("Referrer account referrer does not match the owner referrer")]
    ReferrerAccountReferrerMissmatch,
    #[msg("Referrer account missing for obligation with referrer")]
    ReferrerAccountMissing,
    #[msg("Insufficient referral fees to claim or no liquidity available")]
    InsufficientReferralFeesToRedeem,
    #[msg("CPI disabled for this instruction")]
    CpiDisabled,
    #[msg("Referrer short_url is not ascii alphanumeric")]
    ShortUrlNotAsciiAlphanumeric,
    #[msg("Reserve is marked as obsolete")]
    ReserveObsolete,
    #[msg("Obligation already part of the same elevation group")]
    ElevationGroupAlreadyActivated,
    #[msg("Obligation has a deposit or borrow in an obsolete reserve")]
    ObligationInObsoleteReserve,
    #[msg("Referrer state owner does not match the given signer")]
    ReferrerStateOwnerMismatch,
    #[msg("User metadata owner is already set")]
    UserMetadataOwnerAlreadySet,
    #[msg("This collateral cannot be liquidated (LTV set to 0)")]
    CollateralNonLiquidatable,
    #[msg("Borrowing is disabled")]
    BorrowingDisabled,
    #[msg("Cannot borrow above borrow limit")]
    BorrowLimitExceeded,
    #[msg("Cannot deposit above deposit limit")]
    DepositLimitExceeded,
    #[msg("Reserve does not accept any new borrows outside elevation group")]
    BorrowingDisabledOutsideElevationGroup,
    #[msg("Net value remaining too small")]
    NetValueRemainingTooSmall,
    #[msg("Cannot get the obligation in a worse position")]
    WorseLtvBlocked,
    #[msg("Cannot have more liabilities than assets in a position")]
    LiabilitiesBiggerThanAssets,
    #[msg("Reserve state and token account cannot drift")]
    ReserveTokenBalanceMismatch,
    #[msg("Reserve token account has been unexpectedly modified")]
    ReserveVaultBalanceMismatch,
    #[msg("Reserve internal state accounting has been unexpectedly modified")]
    ReserveAccountingMismatch,
    #[msg("Borrowing above set utilization rate is disabled")]
    BorrowingAboveUtilizationRateDisabled,
    #[msg("Liquidation must prioritize the debt with the highest borrow factor")]
    LiquidationBorrowFactorPriority,
    #[msg("Liquidation must prioritize the collateral with the lowest liquidation LTV")]
    LiquidationLowestLiquidationLtvPriority,
    #[msg("Elevation group borrow limit exceeded")]
    ElevationGroupBorrowLimitExceeded,
    #[msg("The elevation group does not have a debt reserve defined")]
    ElevationGroupWithoutDebtReserve,
    #[msg("The elevation group does not allow any collateral reserves")]
    ElevationGroupMaxCollateralReserveZero,
    #[msg("In elevation group attempt to borrow from a reserve that is not the debt reserve")]
    ElevationGroupHasAnotherDebtReserve,
    #[msg("The elevation group's debt reserve cannot be used as a collateral reserve")]
    ElevationGroupDebtReserveAsCollateral,
    #[msg("Obligation have more collateral than the maximum allowed by the elevation group")]
    ObligationCollateralExceedsElevationGroupLimit,
    #[msg("Obligation is an elevation group but have more than one debt reserve")]
    ObligationElevationGroupMultipleDebtReserve,
    #[msg("Mint has a token (2022) extension that is not supported")]
    UnsupportedTokenExtension,
    #[msg("Can't have an spl token mint with a t22 account")]
    InvalidTokenAccount,
    #[msg("Can't deposit into this reserve outside elevation group")]
    DepositDisabledOutsideElevationGroup,
    #[msg("[DEPRECATED] Cannot calculate referral amount due to slots mismatch")]
    DeprecatedCannotCalculateReferralAmountDueToSlotsMismatch,
    #[msg("Obligation owners must match")]
    ObligationOwnersMustMatch,
    #[msg("Obligations must match")]
    ObligationsMustMatch,
    #[msg("Lending markets must match")]
    LendingMarketsMustMatch,
    #[msg("Obligation is already marked for deleveraging")]
    ObligationCurrentlyMarkedForDeleveraging,
    #[msg("Maximum withdrawable value of this collateral is zero, LTV needs improved")]
    MaximumWithdrawValueZero,
    #[msg("No max LTV 0 assets allowed in deposits for repay and withdraw")]
    ZeroMaxLtvAssetsInDeposits,
    #[msg("Withdrawing must prioritize the collateral with the lowest reserve max-LTV")]
    LowestLtvAssetsPriority,
    #[msg("Cannot get the obligation liquidatable")]
    WorseLtvThanUnhealthyLtv,
    #[msg("Farm accounts to refresh are missing")]
    FarmAccountsMissing,
    #[msg("Repay amount is too small to satisfy the mandatory full liquidation")]
    RepayTooSmallForFullLiquidation,
    #[msg("Liquidator provided repay amount lower than required by liquidation rules")]
    InsufficientRepayAmount,
    #[msg("Order of the given index cannot exist")]
    OrderIndexOutOfBounds,
    #[msg("Given order configuration has wrong parameters")]
    InvalidOrderConfiguration,
    #[msg("Given order configuration cannot be used with the current state of the obligation")]
    OrderConfigurationNotSupportedByObligation,
    #[msg("Single debt, single collateral obligation orders have to be cancelled before changing the deposit/borrow count")]
    OperationNotPermittedWithCurrentObligationOrders,
    #[msg("Cannot update lending market because it is set as immutable")]
    OperationNotPermittedMarketImmutable,
    #[msg("Creation of new orders is disabled")]
    OrderCreationDisabled,
    #[msg("Cannot initialize global config because there is no upgrade authority to the program")]
    NoUpgradeAuthority,
    #[msg("Initial admin deposit in reserve already executed")]
    InitialAdminDepositExecuted,
    #[msg("Reserve has not received the initial deposit, cannot update config")]
    ReserveHasNotReceivedInitialDeposit,
    #[msg("CToken minting/redeeming is blocked for this reserve")]
    CTokenUsageBlocked,
    #[msg("Cannot call ix with same reserve")]
    CannotUseSameReserve,
    #[msg("Transaction includes restricted programs")]
    TransactionIncludesRestrictedPrograms,
    #[msg("There is no borrow order requesting debt in the given asset")]
    BorrowOrderDebtLiquidityMintMismatch,
    #[msg("Debt reserve's max borrow rate exceeds the owner's accepted maximum")]
    DebtReserveMaxBorrowRateExceeded,
    #[msg("Debt reserve's debt term is shorter than the owner's accepted minimum")]
    DebtReserveMinDebtTermInsufficient,
    #[msg("Borrow order can no longer be filled")]
    BorrowOrderFillTimeLimitExceeded,
    #[msg("Cannot borrow from a reserve that reached its debt maturity timestamp")]
    ReserveDebtMaturityReached,
    #[msg("Some piece of the order's configuration cannot be updated (the order should be cancelled and placed again)")]
    NonUpdatableOrderConfiguration,
    #[msg("Execution of borrow orders is disabled")]
    BorrowOrderExecutionDisabled,
    #[msg("Cannot increase the debt that has reached its end of term configured by the reserve")]
    DebtReachedReserveDebtTerm,
    #[msg("The on-chain state does not meet expectation specified by the caller, so the operation must be aborted (to avoid race conditions)")]
    ExpectationNotMet,
    #[msg("Available liquidity could not satisfy the minimum required borrow order fill value")]
    BorrowOrderFillValueTooSmall,
    #[msg("Issuing new withdraw tickets is disabled by the market")]
    WithdrawTicketIssuanceDisabled,
    #[msg("Redeeming withdraw tickets is disabled by the market")]
    WithdrawTicketRedemptionDisabled,
    #[msg(
        "Recovering collateral is only available after the withdraw ticket has been marked invalid"
    )]
    WithdrawTicketStillValid,
    #[msg(
        "The withdraw ticket's current state requires that it is fully redeemed (e.g. due to owner ATA creation), but there is not enough liquidity"
    )]
    WithdrawTicketRequiresFullRedemption,
    #[msg("The user's token account has changed its balance in an unexpected way")]
    UserTokenBalanceMismatch,
    #[msg("Available liquidity could not satisfy the minimum required ticketed withdrawal value")]
    WithdrawQueuedLiquidityValueTooSmall,
    #[msg(
        "Token account is in a state preventing the handler's operation (e.g. frozen or delegate)"
    )]
    InvalidTokenAccountState,
    #[msg("Cannot use ticket that was already marked invalid")]
    WithdrawTicketInvalid,
    #[msg("Borrow order's value would be below the market-configured minimum")]
    BorrowOrderValueTooSmall,
    #[msg("Withdraw ticket's value would be below the market-configured minimum")]
    WithdrawTicketValueTooSmall,
    #[msg("Invalid configuration or required custom accounts for the requested withdraw ticket callback type")]
    InvalidWithdrawTicketProgressCallbackConfig,
    #[msg(
        "One or more accounts required by the ticket's configured progress callback are missing"
    )]
    WithdrawTicketProgressCallbackAccountsMissing,
    #[msg("Configuring auto-rollover on loans is disabled by market owner")]
    BorrowRolloverConfigurationDisabled,
    #[msg("Invalid specification of the Obligation's part to be configured")]
    InvalidObligationConfigUpdateSubject,
    #[msg("Auto-rollover must use a target reserve of the same token")]
    BorrowRolloverLiquidityMintMismatch,
    #[msg("The given borrow is not fixed-term and does not require rolling over")]
    ObligationBorrowRolloverNotApplicable,
    #[msg("The given borrow is outside the corresponding market-configured rollover window")]
    ObligationBorrowOutsideRolloverWindow,
    #[msg("Obligation's owner did not opt-in for auto-rollover of the given borrow")]
    ObligationBorrowRolloverNotEnabledByOwner,
    #[msg("The given reserve does not match the owner's rollover terms or the source reserve")]
    ObligationBorrowRolloverTargetReserveMismatch,
    #[msg("Executing auto-rollover is disabled by market owner")]
    BorrowRolloverExecutionDisabled,
    #[msg("Obligation internal state accounting has been unexpectedly modified")]
    ObligationAccountingMismatch,
    #[msg("Partial rollover amount is below the market-configured minimum value")]
    PartialRolloverValueTooSmall,
    #[msg(
        "Pre-existing rollover configuration of the loan cannot be overwritten by the operation"
    )]
    ObligationBorrowRolloverConfigMismatch,
    #[msg("Rollover into existing borrow must prolong the remaining debt term")]
    ObligationBorrowRolloverMustProlongDebtTerm,
    #[msg("Rollover is not supported for obligations in an elevation group")]
    RolloverNotSupportedInElevationGroup,
    #[msg("Cancelling withdraw tickets is disabled by the market")]
    WithdrawTicketCancellationDisabled,
    #[msg("Cannot use ticket that was already fully-cancelled")]
    WithdrawTicketFullyCancelled,
    #[msg("Cannot clone config from a reserve that is disabled")]
    CloneSourceReserveDisabled,
    #[msg("Cannot clone config into a reserve that has been in use")]
    CloneTargetReserveAlreadyInUse,
    #[msg("Cannot clone config between reserves of different mints")]
    ClonedReserveLiquidityMintMismatch,
    #[msg("Reserve emergency mode is enabled")]
    ReserveEmergencyMode,
    #[msg("Obligation ownership transfer is in progress")]
    ObligationOwnershipTransferInProgress,
    #[msg("Obligation ownership transfer is not in initiated state")]
    ObligationOwnershipTransferNotInInitiatedState,
    #[msg("Obligation pending owner not set")]
    ObligationPendingOwnerNotSet,
    #[msg("Invalid pending owner address")]
    ObligationInvalidPendingOwner,
    #[msg("Obligation ownership transfer not approved by admin")]
    ObligationOwnershipTransferNotApproved,
    #[msg("Obligation has active borrow orders")]
    ObligationHasActiveBorrowOrders,
    #[msg("Only ComputeBudget instructions may accompany this instruction")]
    OnlyComputeBudgetCompanionIxsAllowed,
    #[msg("Required permissioning account is missing")]
    MissingPermissioner,
    #[msg("Reserve rewards are disabled on this market (reserve_rewards_max_apr_bps is 0)")]
    ReserveRewardsDisabled,
    #[msg("Transaction includes a nonce instruction, which is not allowed for admin operations")]
    TransactionIncludesNonceInstruction,
    #[msg("Execution of obligation orders is disabled")]
    ObligationOrderExecutionDisabled,
    #[msg("Obligation order at the given index is inactive or its condition is not currently met")]
    ObligationOrderConditionNotMet,
    #[msg("Order execution breaches the executor's slippage bounds: liquidity given exceeds the max, or received is below the min")]
    OrderExecutionSlippageExceeded,
    #[msg("The given debt reserve's mint does not match the order's debt mint")]
    ObligationOrderDebtMintMismatch,
    #[msg("Executed obligation order amount has value below the market-configured minimum")]
    ObligationOrderExecutionValueTooSmall,
    #[msg(
        "Obligation order's remaining amount would have value below the market-configured minimum"
    )]
    ObligationOrderRemainingValueTooSmall,
    #[msg("The given collateral reserve's mint does not match the order's collateral mint")]
    ObligationOrderCollateralMintMismatch,
    #[msg("The order's opportunity type does not match the one expected by the executor")]
    ObligationOrderOpportunityTypeMismatch,
    #[msg("Obligation has active obligation orders")]
    ObligationHasActiveObligationOrders,
    #[msg("Reserves of the obligation read a Scope entry at different prices")]
    ScopePricesNotCoherent,
}

pub type LendingResult<T = ()> = std::result::Result<T, LendingError>;

