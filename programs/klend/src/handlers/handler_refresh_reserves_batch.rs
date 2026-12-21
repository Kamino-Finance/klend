use anchor_lang::{prelude::*, Accounts, Result};

use crate::{
    fraction::FractionExtra,
    lending_market::lending_operations,
    state::Reserve,
    utils::{prices::get_price, FatAccountLoader, PROGRAM_VERSION},
    xmsg, LendingError, LendingMarket,
};

fn maybe_price_account<'a, 'info>(
    price_account: Option<&'a AccountInfo<'info>>,
) -> Result<Option<&'a AccountInfo<'info>>> {
    if let Some(price_account) = price_account {
        if price_account.key == &crate::ID {
            Ok(None)
        } else {
            Ok(Some(price_account))
        }
    } else {
        xmsg!("Missing price account");
        err!(LendingError::InvalidAccountInput)
    }
}

pub fn process(ctx: Context<RefreshReservesBatch>, skip_price_updates: bool) -> Result<()> {
    let clock = &Clock::get()?;
    let mut remaining_accounts_it = ctx.remaining_accounts.iter();
    while let Some(reserve_acc) = remaining_accounts_it.next() {
        let Some(lending_market_acc) = remaining_accounts_it.next() else {
            xmsg!("Missing lending market account");
            return err!(LendingError::InvalidAccountInput);
        };

        let reserve_loader = FatAccountLoader::<Reserve>::try_from(reserve_acc)?;
        let reserve = &mut reserve_loader.load_mut()?;

        require_keys_eq!(
            reserve.lending_market,
            *lending_market_acc.key,
            LendingError::InvalidAccountInput
        );

        let lending_market_loader =
            FatAccountLoader::<LendingMarket>::try_from(lending_market_acc)?;
        let lending_market = &lending_market_loader.load()?;

        require!(
            lending_market.emergency_mode == false as u8,
            LendingError::GlobalEmergencyMode
        );

        require!(
            reserve.version == PROGRAM_VERSION as u64,
            LendingError::ReserveDeprecated
        );

        let price_res = if !skip_price_updates {
            for _ in 0..3 {
                remaining_accounts_it
                    .next()
                    .ok_or(LendingError::InvalidAccountInput)?;
            }
            let scope_prices = maybe_price_account(remaining_accounts_it.next())?;
            if reserve.config.is_emergency_mode()
                || !reserve.config.token_info.is_oracle_config_valid()
            {
                lending_operations::PriceUpdate::Invalidate
            } else {
                get_price(&reserve.config.token_info, scope_prices, clock)?
            }
        } else {
            lending_operations::PriceUpdate::Keep
        };

        lending_operations::refresh_reserve_with_price_update(
            reserve,
            clock,
            price_res,
            lending_market.referral_fee_bps,
            lending_market.reserve_rewards_max_apr_bps,
        )?;

        if !skip_price_updates {
            xmsg!(
                "Token: {} Price: {}",
                &reserve.config.token_info.symbol(),
                reserve.liquidity.get_market_price().to_display()
            );
        }
    }

    Ok(())
}

#[derive(Accounts)]
pub struct RefreshReservesBatch {
   
   
   
   
   
   
   
   
   

   
   
}
