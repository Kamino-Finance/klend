use std::{cell::Ref, convert::TryInto};

use anchor_lang::{__private::bytemuck, prelude::*, Discriminator};
pub use scope::OraclePrices as ScopePrices;

use super::types::{TimestampedPrice, TimestampedPriceWithTwap};
use crate::{
    dbg_msg,
    state::ScopeEntryPrice,
    utils::{prices::Price, MAX_PRICE_DECIMALS_U256, TARGET_PRICE_DECIMALS, U256},
    xmsg, LendingError, Result, ScopeConfiguration,
};

pub(super) fn get_scope_price_and_twap(
    scope_price_account: &AccountInfo,
    conf: &ScopeConfiguration,
) -> Result<Option<TimestampedPriceWithTwap>> {
    let scope_prices = get_price_account(scope_price_account)?;
    let price = match get_price_usd(&scope_prices, conf.price_chain) {
        Ok(price) => price,
        Err(e) => {
            xmsg!("No valid spot found for scope price, error: {:?}", e);
            return Ok(None);
        }
    };
    let twap = if conf.has_twap() {
        get_price_usd(&scope_prices, conf.twap_chain)
            .map_err(|e| xmsg!("No valid twap found for scope price, error: {:?}", e))
            .ok()
    } else {
        None
    };
    Ok(Some(TimestampedPriceWithTwap {
        price,
        twap,
        scope_chain_prices: get_chain_prices(&scope_prices, conf.price_chain),
    }))
}


fn get_chain_prices(
    scope_prices: &ScopePrices,
    chain: ScopeConversionChain,
) -> [ScopeEntryPrice; 4] {
    let mut chain_prices = [ScopeEntryPrice::default(); 4];
    for (chain_price, entry) in chain_prices.iter_mut().zip(chain) {
        let Some(dated_price) = scope_prices.prices.get(usize::from(entry)) else {
            break;
        };
        *chain_price = ScopeEntryPrice {
            value: dated_price.price.value,
            exp: dated_price.price.exp,
        };
    }
    chain_prices
}

pub type ScopePriceId = u16;

type ScopeConversionChain = [ScopePriceId; 4];

impl From<scope::Price> for Price<u64> {
    fn from(price: scope::Price) -> Self {
        Self {
            value: price.value,
            exp: price.exp.try_into().unwrap(),
        }
    }
}

impl From<Price<u64>> for scope::Price {
    fn from(val: Price<u64>) -> Self {
        Self {
            value: val.value,
            exp: val.exp.into(),
        }
    }
}

fn get_price_account<'a>(account: &'a AccountInfo) -> Result<Ref<'a, ScopePrices>> {
    #[allow(unused_mut)]
    let mut owner_valid = *account.owner == crate::utils::SCOPE_MAINNET;
    #[cfg(feature = "staging")]
    {
        owner_valid |= *account.owner == crate::utils::SCOPE_STAGING;
    }
    require!(owner_valid, LendingError::InvalidAccountOwner);
    let data = account.try_borrow_data()?;
    let disc = ScopePrices::DISCRIMINATOR;
    require!(
        data.len() == disc.len() + std::mem::size_of::<ScopePrices>(),
        LendingError::CouldNotDeserializeScope
    );
    require!(
        data.starts_with(disc),
        LendingError::CouldNotDeserializeScope
    );
    Ref::filter_map(data, |data| {
        bytemuck::try_from_bytes(&data[disc.len()..]).ok()
    })
    .map_err(|_| LendingError::CouldNotDeserializeScope.into())
}




fn get_price_usd(
    scope_prices: &ScopePrices,
    tokens_chain: ScopeConversionChain,
) -> Result<TimestampedPrice> {
    if tokens_chain == [0, 0, 0, 0] {
        xmsg!("Scope chain is not initialized properly");
        return err!(LendingError::PriceNotValid);
    }
    if tokens_chain
        .iter()
        .filter_map(|id| scope_prices.prices.get(usize::from(*id)))
        .any(|price| price.price.exp > u64::from(MAX_PRICE_DECIMALS_U256))
    {
        return err!(LendingError::MathOverflow);
    }
   
    let price_chain_raw = tokens_chain.map(|token_id| get_base_price(scope_prices, token_id));

    let chain_len = price_chain_raw.iter().take_while(|v| v.is_some()).count();

    if chain_len == 0 {
        xmsg!("Scope chain is empty");
        return err!(LendingError::NoPriceFound);
    }

   
    if chain_len == 1 {
        let price = price_chain_raw[0].unwrap();
        let price_load = Box::new(move || checked_price_to_fraction(price.0));
        return Ok(TimestampedPrice {
            price_load,
            timestamp: price.1,
        });
    }

    let oldest_timestamp = price_chain_raw
        .iter()
        .take(chain_len)
        .flatten()
        .map(|x| x.1)
        .min()
        .unwrap();

    let init_price: Price<U256> = Price {
        value: U256::from(1_u64),
        exp: 0,
    };
    let price_load = Box::new(move || {
        let price_chain = &price_chain_raw[..chain_len];
        let base_price = price_chain
            .iter()
            .flatten()
            .map(|x| x.0.size_up::<U256>())
            .try_fold(init_price, |acc, x| {
                let (current_price, next_price) = if acc.exp + x.exp > MAX_PRICE_DECIMALS_U256 {
                    (
                        acc.reduce_exp_lossy(TARGET_PRICE_DECIMALS)?,
                        x.reduce_exp_lossy(TARGET_PRICE_DECIMALS)?,
                    )
                } else {
                    (acc, x)
                };
                let value = current_price.value.checked_mul(next_price.value)?;
                let exp = current_price.exp + next_price.exp;
                Some(Price { value, exp })
            })
            .ok_or_else(|| dbg_msg!(LendingError::MathOverflow))?;

        checked_price_to_fraction(base_price)
    });

    Ok(TimestampedPrice {
        price_load,
        timestamp: oldest_timestamp,
    })
}



fn get_base_price(scope_prices: &ScopePrices, token: ScopePriceId) -> Option<(Price<u64>, u64)> {
    scope_prices
        .prices
        .get(usize::from(token))
        .map(|price| (price.price.into(), price.unix_timestamp))
}

fn checked_price_to_fraction<T: Into<U256> + Copy>(
    price: Price<T>,
) -> Result<crate::utils::Fraction> {
    use crate::fraction::BigFraction;
    let raw: U256 = price.value.into();
    require!(
        raw <= (U256::MAX >> crate::utils::Fraction::FRAC_NBITS),
        LendingError::MathOverflow
    );
    let value = BigFraction::from_num(raw);
    let value = value / super::utils::ten_pow(price.exp);
    value
        .try_into()
        .map_err(|_| LendingError::MathOverflow.into())
}

