use std::ops::{Deref, DerefMut};

use anchor_lang::{prelude::*, Accounts};
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use super::handler_refresh_obligation_farms_for_reserve::*;
use crate::{
    borrow_order_operations,
    handlers::{borrow_obligation_liquidity_process_impl, BorrowObligationLiquidity},
    lending_market::lending_checks,
    refresh_farms,
    state::{obligation::Obligation, LendingMarket, Reserve},
    utils::{ctx_event_emitter, seeds},
    BorrowSize, LendingError, ReferrerTokenState, ReserveFarmKind,
};



pub fn process_v1<'info>(ctx: Context<'info, FillBorrowOrder<'info>>) -> Result<()> {
    process_v2(ctx, 0)
}

pub fn process_v2<'info>(ctx: Context<'info, FillBorrowOrder<'info>>, order_idx: u8) -> Result<()> {
    lending_checks::check_reserves_match_obligation(
        &ctx.accounts.borrow_accounts.obligation,
        &[&ctx.accounts.borrow_accounts.borrow_reserve],
        ctx.remaining_accounts,
    )?;
    process_impl(&ctx, usize::from(order_idx))?;
    refresh_farms!(
        ctx.accounts.borrow_accounts,
        [(
            ctx.accounts.borrow_accounts.borrow_reserve,
            ctx.accounts.farms_accounts,
            Debt,
        )],
    );
    Ok(())
}

fn process_impl<'info>(
    ctx: &Context<'info, FillBorrowOrder<'info>>,
    order_idx: usize,
) -> Result<()> {
   
   

    let accounts = &ctx.accounts.borrow_accounts;
    let remaining_accounts = ctx.remaining_accounts;

   
    let obligation = accounts.obligation.load()?;
    let order_remaining_amount = obligation
        .get_borrow_order(order_idx)?
        .remaining_debt_amount;

   
    let already_borrowed_from_same_reserve = obligation
        .find_liquidity_index_in_borrows(accounts.borrow_reserve.key())
        .is_some();

   
    check_accounts_match_order(
        &obligation,
        accounts.borrow_reserve.load()?.deref(),
        accounts.user_destination_liquidity.key(),
        order_idx,
    )?;

    drop(obligation);

   
    let fill_amount = borrow_obligation_liquidity_process_impl(
        &BorrowObligationLiquidity::from(accounts.clone()),
        remaining_accounts,
        BorrowSize::AtMost(order_remaining_amount),
    )?;

   
   
   

   
    let borrow_reserve = accounts.borrow_reserve.load()?;
    let lending_market = accounts.lending_market.load()?;
    let mut obligation = accounts.obligation.load_mut()?;
    let clock = &Clock::get()?;

   
    let borrow_order = obligation.get_borrow_order_mut(order_idx)?;
    let borrow_order_rollover_config = borrow_order.get_rollover_config_for_filled_borrow();
    borrow_order_operations::fill_borrow_order(
        lending_market.deref(),
        &borrow_reserve,
        borrow_order,
        clock,
        fill_amount,
        ctx_event_emitter!(ctx),
    )?;

   
    if let Some(borrow_order_rollover_config) = borrow_order_rollover_config {
        borrow_order_operations::propagate_rollover_config_to_borrow(
            lending_market.deref(),
            obligation.deref_mut(),
            accounts.borrow_reserve.key(),
            borrow_order_rollover_config,
            already_borrowed_from_same_reserve,
        )?;
    }

    Ok(())
}

impl<'info> From<FillBorrowOrderAccounts<'info>> for BorrowObligationLiquidity<'info> {
    fn from(accounts: FillBorrowOrderAccounts<'info>) -> Self {
        let FillBorrowOrderAccounts {
            payer,
            obligation,
            lending_market,
            lending_market_authority,
            borrow_reserve,
            borrow_reserve_liquidity_mint,
            reserve_source_liquidity,
            borrow_reserve_liquidity_fee_receiver,
            user_destination_liquidity,
            referrer_token_state,
            token_program,
            instruction_sysvar_account,
        } = accounts;

       
       
       
       
       
       
       
        let owner = payer.clone();

       
       
       
       
       
       
        Self {
            owner,
            obligation,
            lending_market,
            lending_market_authority,
            borrow_reserve,
            borrow_reserve_liquidity_mint,
            reserve_source_liquidity,
            borrow_reserve_liquidity_fee_receiver,
            user_destination_liquidity,
            referrer_token_state,
            token_program,
            instruction_sysvar_account,
        }
    }
}





fn check_accounts_match_order(
    obligation: &Obligation,
    borrow_reserve: &Reserve,
    user_destination_liquidity: Pubkey,
    order_idx: usize,
) -> Result<()> {
    let order = obligation.get_borrow_order(order_idx)?;
    require_keys_eq!(
        borrow_reserve.liquidity.mint_pubkey,
        order.debt_liquidity_mint,
        LendingError::BorrowOrderDebtLiquidityMintMismatch
    );
    require_keys_eq!(
        user_destination_liquidity,
        order.filled_debt_destination,
        ErrorCode::ConstraintAddress
    );
    Ok(())
}

#[derive(Accounts, Clone)]
pub struct FillBorrowOrderAccounts<'info> {
    pub payer: Signer<'info>,


    #[account(mut,
        has_one = lending_market,
    )]
    pub obligation: AccountLoader<'info, Obligation>,


    pub lending_market: AccountLoader<'info, LendingMarket>,



    /// CHECK: The market's authority PDA, checked by `seeds`.
    #[account(
        seeds = [seeds::LENDING_MARKET_AUTH, lending_market.key().as_ref()],
        bump = lending_market.load()?.bump_seed as u8,
    )]
    pub lending_market_authority: AccountInfo<'info>,






    #[account(mut, has_one = lending_market)]
    pub borrow_reserve: AccountLoader<'info, Reserve>,


    #[account(
        address = borrow_reserve.load()?.liquidity.mint_pubkey,
        mint::token_program = token_program,
    )]
    pub borrow_reserve_liquidity_mint: Box<InterfaceAccount<'info, Mint>>,


    #[account(mut,
        address = borrow_reserve.load()?.liquidity.supply_vault,
    )]
    pub reserve_source_liquidity: Box<InterfaceAccount<'info, TokenAccount>>,


    #[account(mut,
        address = borrow_reserve.load()?.liquidity.fee_vault,
    )]
    pub borrow_reserve_liquidity_fee_receiver: Box<InterfaceAccount<'info, TokenAccount>>,







    #[account(mut,
        token::mint = reserve_source_liquidity.mint,
        token::authority = obligation.load()?.owner,
    )]
    pub user_destination_liquidity: Box<InterfaceAccount<'info, TokenAccount>>,


    #[account(mut)]
    pub referrer_token_state: Option<AccountLoader<'info, ReferrerTokenState>>,


    pub token_program: Interface<'info, TokenInterface>,

    /// CHECK: Sysvar Instruction allowing introspection, fixed address
    #[account(address = ::solana_program::sysvar::instructions::ID)]
    pub instruction_sysvar_account: AccountInfo<'info>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct FillBorrowOrder<'info> {
    pub borrow_accounts: FillBorrowOrderAccounts<'info>,
    pub farms_accounts: OptionalObligationFarmsAccounts<'info>,
    pub farms_program: Program<'info, farms::program::Farms>,
}
