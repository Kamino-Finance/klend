use anchor_lang::{prelude::*, solana_program::clock};

use crate::{
    utils::{
        prices::{
            types::TimestampedPriceWithTwap,
            utils::{price_to_fraction, MAX_TEN_POW_EXPONENT},
            GetPriceResult, Price,
        },
        Fraction, FULL_BPS,
    },
    xmsg, LendingError, PriceHeuristic, PriceStatusFlags, TokenInfo,
};



pub(super) fn get_validated_price(
    price_and_twap: TimestampedPriceWithTwap,
    token_info: &TokenInfo,
    unix_timestamp: clock::UnixTimestamp,
) -> Option<GetPriceResult> {
   
    let unix_timestamp = u64::try_from(unix_timestamp).unwrap();

    let TimestampedPriceWithTwap {
        price,
        twap,
        scope_chain_prices,
    } = price_and_twap;

    let mut price_status = PriceStatusFlags::empty();
    let price_label = token_info.symbol();

    let price_timestamp = price.timestamp;
    let price_dec = match price.load_non_zero() {
        Ok(price_dec) => {
            price_status.set(PriceStatusFlags::PRICE_LOADED, true);
            price_dec
        }
        Err(e) => {
            xmsg!("Price is not available token=[{price_label}], {e:?}",);
            return None;
        }
    };

   
    match check_price_age(
        price_timestamp,
        token_info.max_age_price_seconds,
        unix_timestamp,
    ) {
        Ok(()) => price_status.set(PriceStatusFlags::PRICE_AGE_CHECKED, true),
        Err(e) => {
            xmsg!("Price is too old token=[{price_label}], {e:?}",);
        }
    }

   
    if token_info.is_twap_enabled() {
        if let Some(twap) = twap {
            let twap_timestamp = twap.timestamp;
            match twap.load_non_zero() {
                Ok(twap_dec) => {
                    match check_price_age(
                        twap_timestamp,
                        token_info.max_age_twap_seconds,
                        unix_timestamp,
                    ) {
                        Ok(()) => price_status.set(PriceStatusFlags::TWAP_AGE_CHECKED, true),
                        Err(e) => {
                            xmsg!("Price twap is too old token=[{price_label}], {e:?}",);
                        }
                    }
                    match check_twap_in_tolerance(price_dec, twap_dec, token_info) {
                        Ok(()) => price_status.set(PriceStatusFlags::TWAP_CHECKED, true),
                        Err(e) => {
                            xmsg!("Price twap check failed token=[{price_label}]: {e:?}",);
                        }
                    }
                }
                Err(e) => {
                    xmsg!("Price twap is not available token=[{price_label}], {e:?}",);
                }
            }
        } else {
            xmsg!("Price twap is not available but required, token=[{price_label}]",);
           
        }
    } else {
       
        price_status.set(PriceStatusFlags::TWAP_CHECKED, true);
        price_status.set(PriceStatusFlags::TWAP_AGE_CHECKED, true);
    }

   
    match check_price_heuristics(price_dec, &token_info.heuristic) {
        Ok(()) => price_status.set(PriceStatusFlags::HEURISTIC_CHECKED, true),
        Err(e) => xmsg!("Price heuristic check failed token=[{price_label}]: {e:?}",),
    }

    if token_info.block_price_usage == 0 {
        price_status.set(PriceStatusFlags::PRICE_USAGE_ALLOWED, true);
    }

    Some(GetPriceResult {
        price: price_dec,
        timestamp: price_timestamp,
        status: price_status,
        scope_chain_prices,
    })
}

fn check_price_age(
    price_timestamp: u64,
    max_age_seconds: u64,
    current_timestamp: u64,
) -> Result<()> {
   
    let age_seconds = current_timestamp.saturating_sub(price_timestamp);
    if age_seconds > max_age_seconds {
        xmsg!("Price is too old age={age_seconds} max_age={max_age_seconds}",);
        err!(LendingError::PriceTooOld)
    } else {
        Ok(())
    }
}

fn is_within_tolerance(px: Fraction, twap: Fraction, acceptable_tolerance_bps: u64) -> bool {
   
   

    let abs_diff = Fraction::abs_diff(px, twap);

    let diff_bps_scaled = abs_diff * u128::from(FULL_BPS);
    let tolerance_scaled = px * u128::from(acceptable_tolerance_bps);
    diff_bps_scaled < tolerance_scaled
}

fn check_twap_in_tolerance(price: Fraction, twap: Fraction, token_info: &TokenInfo) -> Result<()> {
    let acceptable_twap_tolerance_bps = token_info.max_twap_divergence_bps;

    if !is_within_tolerance(price, twap, acceptable_twap_tolerance_bps) {
        let token_span = token_info.symbol();
        xmsg!(
            "Price is too far from TWAP \
              token={token_span} \
              price={price} \
              twap={twap} \
              tolerance_bps={acceptable_twap_tolerance_bps}",
        );
        return Err(LendingError::PriceTooDivergentFromTwap.into());
    }
    Ok(())
}

fn check_price_heuristics(token_price: Fraction, heuristic: &PriceHeuristic) -> Result<()> {
    if heuristic.lower == 0 && heuristic.upper == 0 {
        return Ok(());
    }

    let Some(exp) = u32::try_from(heuristic.exp)
        .ok()
        .filter(|exp| *exp <= MAX_TEN_POW_EXPONENT)
    else {
        xmsg!(
            "Heuristic exponent {} is greater than the supported maximum of {}",
            heuristic.exp,
            MAX_TEN_POW_EXPONENT
        );
        return err!(LendingError::InvalidOracleConfig);
    };

    if heuristic.lower > 0 {
        let lower_heuristic = Price {
            value: heuristic.lower,
            exp,
        };

        let lower_heuristic = price_to_fraction(lower_heuristic);

        if token_price < lower_heuristic {
            return err!(LendingError::PriceIsLowerThanHeuristic);
        }
    }

    if heuristic.upper > 0 {
        let upper_heuristic = Price {
            value: heuristic.upper,
            exp,
        };

        let upper_heuristic = price_to_fraction(upper_heuristic);

        if upper_heuristic < token_price {
            return err!(LendingError::PriceIsBiggerThanHeuristic);
        }
    }

    Ok(())
}






