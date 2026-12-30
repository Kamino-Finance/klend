mod checks;
mod saved_scope_prices;
mod scope;
mod types;
mod utils;

use anchor_lang::prelude::*;
use types::Price;
pub use utils::MAX_TEN_POW_EXPONENT;

use self::{checks::get_validated_price, scope::get_scope_price_and_twap};
pub use self::{saved_scope_prices::SavedScopePrices, scope::ScopePriceId};
use crate::{
    lending_market::lending_operations::PriceUpdate, state::ScopeEntryPrice, utils::Fraction,
    LendingError, PriceStatusFlags, TokenInfo,
};

#[derive(Debug, Clone)]
pub struct GetPriceResult {
    pub price: Fraction,
    pub timestamp: u64,
    pub status: PriceStatusFlags,
    pub scope_chain_prices: [ScopeEntryPrice; 4],
}

pub(crate) fn get_price(
    token_info: &TokenInfo,
    scope_prices_info: Option<&AccountInfo>,
    clock: &Clock,
) -> Result<PriceUpdate> {
    if !token_info.is_oracle_config_valid() {
        return Ok(PriceUpdate::Invalidate);
    }
    let account = scope_prices_info.ok_or(LendingError::InvalidScopePriceAccount)?;
    require_keys_eq!(
        *account.key,
        token_info.scope_configuration.price_feed,
        LendingError::InvalidScopePriceAccount
    );
    let Some(feed) = get_scope_price_and_twap(account, &token_info.scope_configuration)? else {
        return Ok(PriceUpdate::Invalidate);
    };
    Ok(get_validated_price(feed, token_info, clock.unix_timestamp)
        .map_or(PriceUpdate::Invalidate, PriceUpdate::Set))
}

