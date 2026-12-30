use std::{
    cmp::{max, min},
    ops::{Add, Div, Mul},
};

use anchor_lang::{
    account, err,
    prelude::{Pubkey, *},
    Result,
};
use borsh::{BorshDeserialize, BorshSerialize};
use derivative::Derivative;
use num_enum::{IntoPrimitive, TryFromPrimitive};
#[cfg(feature = "serde")]
use serde;

#[cfg(feature = "serde")]
use super::serde_bool_u8;
#[cfg(feature = "serde")]
use super::serde_reserve_status;
#[cfg(feature = "serde")]
use crate::utils::permissioning::bitflags_str;
use crate::{
    fraction::FractionExtra,
    lending_market::withdrawal_cap_operations::utils::remaining_withdrawal_caps_amount,
    state::{DepositLiquidityResult, LastUpdate, TokenInfo},
    utils::{
        accounts::default_array, borrow_rate_curve::BorrowRateCurve, permissioning::PermissionedOp,
        pod::PodU128, prices::ScopePriceId, secs::checked_secs_to_slots, ten_pow, BigFraction,
        Fraction, FRACTION_ONE_SCALED, FULL_BPS, INITIAL_COLLATERAL_RATE, PROGRAM_VERSION,
        RESERVE_CONFIG_SIZE, RESERVE_SIZE, SECONDS_PER_YEAR, SLOTS_PER_YEAR, U256,
    },
    xmsg, BorrowSize, CalculateBorrowResult, CalculateRepayResult, LendingError, LendingResult,
    ReferrerTokenState, ScopeConfiguration,
};

#[derive(Default, Debug, PartialEq, Eq)]
#[zero_copy]
#[repr(C)]
pub struct BigFractionBytes {
    pub value: [u64; 4],
    pub padding: [u64; 2],
}

impl From<BigFraction> for BigFractionBytes {
    fn from(value: BigFraction) -> BigFractionBytes {
        BigFractionBytes {
            value: value.to_bits(),
            padding: [0; 2],
        }
    }
}

impl From<BigFractionBytes> for BigFraction {
    fn from(value: BigFractionBytes) -> BigFraction {
        BigFraction::from_bits(value.value)
    }
}

static_assertions::const_assert_eq!(RESERVE_SIZE, std::mem::size_of::<Reserve>());
static_assertions::const_assert_eq!(0, std::mem::size_of::<Reserve>() % 8);
#[derive(PartialEq, Derivative)]
#[derivative(Debug)]
#[account(zero_copy)]
#[repr(C)]
pub struct Reserve {

    pub version: u64,


    pub last_update: LastUpdate,


    pub lending_market: Pubkey,

    pub farm_collateral: Pubkey,
    pub farm_debt: Pubkey,


    pub liquidity: ReserveLiquidity,

    #[derivative(Debug = "ignore")]
    pub reserve_liquidity_padding: [u64; 150],


    pub collateral: ReserveCollateral,

    #[derivative(Debug = "ignore")]
    pub reserve_collateral_padding: [u64; 150],


    pub config: ReserveConfig,

    #[derivative(Debug = "ignore")]
    pub config_padding: [u64; 112],

    pub borrowed_amount_outside_elevation_group: u64,



    pub borrowed_amounts_against_this_reserve_in_elevation_groups: [u64; 32],


    pub withdraw_queue: WithdrawQueue,

    #[derivative(Debug = "ignore")]
    pub padding: [u64; 204],
}

impl Default for Reserve {
    fn default() -> Self {
        Self {
            version: 0,
            last_update: LastUpdate::default(),
            lending_market: Pubkey::default(),
            liquidity: ReserveLiquidity::default(),
            collateral: ReserveCollateral::default(),
            config: ReserveConfig::default(),
            farm_collateral: Pubkey::default(),
            farm_debt: Pubkey::default(),
            reserve_liquidity_padding: default_array(),
            reserve_collateral_padding: default_array(),
            config_padding: default_array(),
            borrowed_amount_outside_elevation_group: 0,
            borrowed_amounts_against_this_reserve_in_elevation_groups: [0; 32],
            withdraw_queue: WithdrawQueue::default(),
            padding: default_array(),
        }
    }
}

#[derive(
    AnchorSerialize,
    AnchorDeserialize,
    TryFromPrimitive,
    PartialEq,
    Eq,
    Clone,
    Copy,
    Debug,
    strum::EnumIter,
)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[repr(u8)]

#[borsh(use_discriminant = false)]
pub enum ReserveFarmKind {
    Collateral = 0,
    Debt = 1,
}




#[derive(
    AnchorSerialize,
    AnchorDeserialize,
    TryFromPrimitive,
    IntoPrimitive,
    PartialEq,
    Eq,
    Clone,
    Copy,
    Debug,
    strum::Display,
    strum::EnumIter,
)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[repr(u8)]

#[borsh(use_discriminant = false)]
pub enum InterestRateBasis {


    Legacy = 0,


    TrueApr = 1,
}



#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccrualDuration {
    pub elapsed_units: u64,
    pub units_per_year: u64,
}

impl AccrualDuration {

    pub fn slots(elapsed_slots: u64) -> Self {
        Self {
            elapsed_units: elapsed_slots,
            units_per_year: SLOTS_PER_YEAR,
        }
    }



    pub fn seconds(elapsed_seconds: u64) -> Self {
        Self {
            elapsed_units: elapsed_seconds,
            units_per_year: SECONDS_PER_YEAR,
        }
    }


    pub fn since(
        basis: InterestRateBasis,
        last_update: &LastUpdate,
        clock: &Clock,
    ) -> Result<Self> {
        Ok(match basis {
            InterestRateBasis::Legacy => Self::slots(last_update.slots_elapsed(clock.slot)?),
            InterestRateBasis::TrueApr => {
                let last_accrual_timestamp = last_update.get_timestamp();
                let elapsed_seconds = if last_accrual_timestamp == 0 {
                   
                   
                   
                   

                   
                   
                   

                   
                   
                   
                   
                    0
                } else {
                    u64::try_from(clock.unix_timestamp)
                        .expect("negative timestamp")
                        .saturating_sub(last_accrual_timestamp)
                };
                Self::seconds(elapsed_seconds)
            }
        })
    }

    pub fn is_zero(&self) -> bool {
        self.elapsed_units == 0
    }
}

impl Reserve {

    pub fn scope_readings(&self) -> impl Iterator<Item = ScopeReading> {
        let ScopeConfiguration {
            price_feed,
            price_chain,
            twap_chain: _,
        } = self.config.token_info.scope_configuration;
        price_chain
            .into_iter()
            .zip(self.liquidity.scope_chain_prices)
            .filter(|(_, price)| *price != ScopeEntryPrice::default())
            .map(move |(index, price)| ScopeReading {
                entry: ScopeEntryId {
                    feed: price_feed,
                    index,
                },
                price,
            })
    }


    pub fn init(&mut self, params: InitReserveParams) {
       
       
       
        bytemuck::write_zeroes(self);
        self.version = PROGRAM_VERSION as u64;
        self.last_update = LastUpdate::new(&params.clock);
        self.lending_market = params.lending_market;
        self.liquidity = *params.liquidity;
        self.collateral = *params.collateral;
        self.config = *params.config;
    }

   


    pub fn current_borrow_rate(&self) -> Result<Fraction> {
        let utilization_rate = self.liquidity.utilization_rate();

        self.config
            .borrow_rate_curve
            .get_borrow_rate(utilization_rate)
    }


    pub fn borrow_factor_f(&self, is_in_elevation_group: bool) -> Fraction {
        if is_in_elevation_group {
           
            Fraction::ONE
        } else {
           
            self.config.get_borrow_factor()
        }
    }

    pub fn get_farm(&self, mode: ReserveFarmKind) -> Pubkey {
        match mode {
            ReserveFarmKind::Collateral => self.farm_collateral,
            ReserveFarmKind::Debt => self.farm_debt,
        }
    }

    pub fn get_permissioned_ops(&self) -> PermissionedOp {
        PermissionedOp::from_bits_truncate(self.config.permissioned_ops)
    }

    pub fn requires_permission(&self, op: PermissionedOp) -> bool {
        op.intersects(self.get_permissioned_ops())
    }

    pub fn token_symbol(&self) -> &str {
        self.config.token_info.symbol()
    }











    pub fn total_available_liquidity_amount(&self) -> u64 {
        self.liquidity.total_available_amount
    }



    pub fn freely_available_liquidity_amount(&self) -> u64 {
       
        self.liquidity
            .total_available_amount
            .saturating_sub(self.queued_liquidity_amount())
    }









    pub fn queued_liquidity_amount(&self) -> u64 {
        self.collateral_exchange_rate()
            .collateral_to_liquidity(self.withdraw_queue.queued_collateral_amount)
    }





























    pub fn total_withdrawable_liquidity_amount(&self) -> u64 {
        let available_liquidity = self.total_available_liquidity_amount();
        let exchange_rate = self.collateral_exchange_rate();
        let ceiled_collateral_for_liquidity =
            exchange_rate.liquidity_to_collateral_ceil(available_liquidity);
        let liquidity_for_ceiled_collateral =
            exchange_rate.collateral_to_liquidity(ceiled_collateral_for_liquidity);
        if liquidity_for_ceiled_collateral <= available_liquidity {
            liquidity_for_ceiled_collateral
        } else {
            let floored_collateral_for_liquidity =
                exchange_rate.liquidity_to_collateral(available_liquidity);
            exchange_rate.collateral_to_liquidity(floored_collateral_for_liquidity)
           
        }
    }




















    pub fn total_redeemable_collateral_amount(&self) -> u64 {
        let available_liquidity = self.total_available_liquidity_amount();
        let exchange_rate = self.collateral_exchange_rate();
        let ceiled_collateral = exchange_rate.liquidity_to_collateral_ceil(available_liquidity);
        if exchange_rate.collateral_to_liquidity(ceiled_collateral) <= available_liquidity {
            ceiled_collateral
        } else {
            exchange_rate.liquidity_to_collateral(available_liquidity)
        }
    }



    pub fn freely_redeemable_collateral_amount(&self) -> u64 {
        self.total_redeemable_collateral_amount()
            .saturating_sub(self.withdraw_queue.queued_collateral_amount)
    }






    pub fn borrowable_liquidity_amount_outside_elevation_group(
        &self,
        timestamp: u64,
    ) -> Result<u64> {
       
        let sufficient_liquidity_limit = self.freely_available_liquidity_amount();
        if sufficient_liquidity_limit == 0 {
            return err!(LendingError::InsufficientLiquidity);
        }

       
        let borrow_capacity_limit = self.remaining_borrow_capacity().to_floor();
        if borrow_capacity_limit == 0 {
            return err!(LendingError::BorrowLimitExceeded);
        }

       
        let remaining_borrow_limit_outside_elevation_group = self
            .config
            .borrow_limit_outside_elevation_group
            .saturating_sub(self.borrowed_amount_outside_elevation_group);
        if remaining_borrow_limit_outside_elevation_group == 0 {
            return err!(LendingError::ElevationGroupBorrowLimitExceeded);
        }

       
        let utilization_rate_limit = if let Some(max_borrowing_utilization_rate) =
            self.config.max_borrowing_utilization_rate()
        {
            let utilization_limit_borrow_amount =
                self.liquidity.total_supply() * max_borrowing_utilization_rate;
           
           
           
           
            utilization_limit_borrow_amount
                .saturating_sub(self.liquidity.total_borrow())
                .saturating_sub(Fraction::DELTA)
                .to_floor::<u64>()
        } else {
            self.liquidity.total_supply().to_floor()
        };

        if utilization_rate_limit == 0 {
            return err!(LendingError::BorrowingAboveUtilizationRateDisabled);
        }

       
        let withdrawal_caps_limit =
            remaining_withdrawal_caps_amount(&self.config.debt_withdrawal_cap, timestamp);
        if withdrawal_caps_limit == 0 {
            return err!(LendingError::WithdrawalCapReached);
        }

       
        Ok([
            sufficient_liquidity_limit,
            borrow_capacity_limit,
            remaining_borrow_limit_outside_elevation_group,
            utilization_rate_limit,
            withdrawal_caps_limit,
        ]
        .into_iter()
        .min()
        .expect("statically non-empty array"))
    }


    pub fn remaining_borrow_capacity(&self) -> Fraction {
        Fraction::from(self.config.borrow_limit).saturating_sub(self.liquidity.total_borrow())
    }







    pub fn add_debt_against_this_reserve_in_elevation_group(
        &mut self,
        elevation_group_index: usize,
        amount: u64,
    ) -> Result<u64> {
        let debt_limit = self
            .config
            .borrow_limit_against_this_collateral_in_elevation_group[elevation_group_index];
        let new_amount = self.borrowed_amounts_against_this_reserve_in_elevation_groups
            [elevation_group_index]
            .checked_add(amount)
            .ok_or_else(|| error!(LendingError::ElevationGroupBorrowLimitExceeded))?;
        require_gte!(
            debt_limit,
            new_amount,
            LendingError::ElevationGroupBorrowLimitExceeded
        );
        self.borrowed_amounts_against_this_reserve_in_elevation_groups[elevation_group_index] =
            new_amount;
        Ok(new_amount)
    }

    pub fn add_farm(&mut self, farm_state: &Pubkey, mode: ReserveFarmKind) {
        match mode {
            ReserveFarmKind::Collateral => self.farm_collateral = *farm_state,
            ReserveFarmKind::Debt => self.farm_debt = *farm_state,
        }
    }

    pub fn compute_depositable_amount_and_minted_collateral(
        &self,
        liquidity_amount: u64,
    ) -> Result<DepositLiquidityResult> {
       
        let collateral_amount = self
            .collateral_exchange_rate()
            .liquidity_to_collateral(liquidity_amount);

       
        let liquidity_amount_to_deposit = self
            .collateral_exchange_rate()
            .collateral_to_liquidity_ceil(collateral_amount);

        require_gte!(
            liquidity_amount,
            liquidity_amount_to_deposit,
            LendingError::MathOverflow
        );

        Ok(DepositLiquidityResult {
            liquidity_amount: liquidity_amount_to_deposit,
            collateral_amount,
        })
    }


    pub fn deposit_liquidity(
        &mut self,
        liquidity_amount: u64,
        collateral_amount: u64,
    ) -> Result<()> {
        self.liquidity.deposit(liquidity_amount)?;
        self.collateral.mint(collateral_amount)?;

        Ok(())
    }


    pub fn redeem_collateral(
        &mut self,
        collateral_amount: u64,
        use_withdraw_queue: bool,
    ) -> Result<u64> {
        let collateral_exchange_rate = self.collateral_exchange_rate();

        let liquidity_amount = collateral_exchange_rate.collateral_to_liquidity(collateral_amount);

        if use_withdraw_queue {
            self.withdraw_including_queued(liquidity_amount)?;
        } else {
            self.withdraw_freely_available(liquidity_amount)?;
        }
       
       
       
        self.collateral.burn(collateral_amount)?;

        Ok(liquidity_amount)
    }


    pub fn borrow(&mut self, borrow_f: Fraction, use_withdraw_queue: bool) -> Result<()> {
        if use_withdraw_queue {
            self.withdraw_including_queued(borrow_f.to_floor())?;
        } else {
            self.withdraw_freely_available(borrow_f.to_floor())?;
        }

        let borrowed_amount_f = self.liquidity.total_borrow();
        self.liquidity
            .set_borrowed_amount(borrowed_amount_f + borrow_f);

        Ok(())
    }



    pub fn redeem_fees(&mut self, withdraw_amount: u64) -> Result<()> {
        self.withdraw_freely_available(withdraw_amount)?;

        let accumulated_protocol_fees_f = self.liquidity.accumulated_protocol_fees();
        let withdraw_amount_f = Fraction::from_num(withdraw_amount);
        self.liquidity.set_accumulated_protocol_fees(
            accumulated_protocol_fees_f
                .checked_sub(withdraw_amount_f)
                .ok_or_else(|| {
                    xmsg!(
                        "Accumulated protocol fees {} cannot be less than withdraw amount {}",
                        accumulated_protocol_fees_f.to_display(),
                        withdraw_amount_f.to_display()
                    );
                    error!(LendingError::MathOverflow)
                })?,
        );

        Ok(())
    }


    pub fn withdraw_referrer_fees(
        &mut self,
        withdraw_amount: u64,
        referrer_token_state: &mut ReferrerTokenState,
    ) -> Result<()> {
        self.withdraw_freely_available(withdraw_amount)?;

        let accumulated_referrer_fees_f = self.liquidity.accumulated_referrer_fees();

        let withdraw_amount_f = Fraction::from_num(withdraw_amount);

        let new_accumulated_referrer_fees_f = accumulated_referrer_fees_f
            .checked_sub(withdraw_amount_f)
            .ok_or_else(|| {
                xmsg!(
                    "Accumulated referrer fees {} cannot be less than withdraw amount {}",
                    accumulated_referrer_fees_f.to_display(),
                    withdraw_amount_f.to_display()
                );
                error!(LendingError::MathOverflow)
            })?;

        self.liquidity
            .set_accumulated_referrer_fees(new_accumulated_referrer_fees_f);

        let referrer_amount_unclaimed_f = referrer_token_state.amount_unclaimed();

        let new_referrer_amount_unclaimed_f = referrer_amount_unclaimed_f
            .checked_sub(withdraw_amount_f)
            .ok_or_else(|| {
                xmsg!(
                    "Unclaimed referrer fees {} cannot be less than withdraw amount {}",
                    referrer_amount_unclaimed_f.to_display(),
                    withdraw_amount_f.to_display()
                );
                error!(LendingError::MathOverflow)
            })?;

        referrer_token_state.set_amount_unclaimed(new_referrer_amount_unclaimed_f);

        Ok(())
    }


    pub fn collateral_exchange_rate(&self) -> CollateralExchangeRate {
        let total_liquidity = self.liquidity.total_supply();
        self.collateral.exchange_rate(total_liquidity)
    }


    pub fn accrue_interest(
        &mut self,
        duration: AccrualDuration,
        referral_fee_bps: u16,
    ) -> Result<()> {
        if duration.is_zero() {
            return Ok(());
        }

        self.liquidity.compound_interest(
            self.current_borrow_rate()?,
            self.config.host_fixed_interest_rate(),
            duration,
            self.config.protocol_take_rate(),
            Fraction::from_bps(referral_fee_bps),
        )?;

        Ok(())
    }












    pub fn distribute_rewards(
        &mut self,
        duration: AccrualDuration,
        max_apr_bps: u16,
    ) -> Result<u64> {
        let AccrualDuration {
            elapsed_units,
            units_per_year,
        } = duration;
        if elapsed_units == 0
            || max_apr_bps == 0
            || self.config.rewards_amount_per_accrual_unit == 0
            || self.liquidity.rewards_amount_available == 0
            || self.collateral.mint_total_supply == 0
        {
            return Ok(0);
        }

        let raw_distribution: u128 = (self.config.rewards_amount_per_accrual_unit as u128)
            .saturating_mul(elapsed_units as u128);

       
       

       
       
       
       
        let total_supply_u128: u128 = self.liquidity.total_supply().to_floor();
        let apr_cap_numerator = total_supply_u128
            .saturating_mul(u128::from(max_apr_bps))
            .saturating_mul(u128::from(elapsed_units));
        let apr_cap_denominator = u128::from(FULL_BPS) * u128::from(units_per_year);
        let apr_cap_u128 = apr_cap_numerator / apr_cap_denominator;

        let to_distribute_u128 = raw_distribution
            .min(apr_cap_u128)
            .min(u128::from(self.liquidity.rewards_amount_available));
        let to_distribute =
            u64::try_from(to_distribute_u128).map_err(|_| error!(LendingError::MathOverflow))?;

        if to_distribute == 0 {
            return Ok(0);
        }

        self.liquidity.rewards_amount_available = self
            .liquidity
            .rewards_amount_available
            .checked_sub(to_distribute)
            .ok_or_else(|| error!(LendingError::MathOverflow))?;
        self.liquidity.total_available_amount = self
            .liquidity
            .total_available_amount
            .checked_add(to_distribute)
            .ok_or_else(|| error!(LendingError::MathOverflow))?;

        xmsg!(
            "Reserve rewards distributed: units={} amount={} remaining={}",
            elapsed_units,
            to_distribute,
            self.liquidity.rewards_amount_available,
        );

        Ok(to_distribute)
    }


    pub fn update_deposit_limit_crossed_timestamp(&mut self, timestamp: u64) {
        if self.deposit_limit_crossed() {
            if self.liquidity.deposit_limit_crossed_timestamp == 0 {
                self.liquidity.deposit_limit_crossed_timestamp = timestamp;
            }
           
        } else {
            self.liquidity.deposit_limit_crossed_timestamp = 0;
        }
    }


    pub fn update_borrow_limit_crossed_timestamp(&mut self, timestamp: u64) {
        if self.borrow_limit_crossed() {
            if self.liquidity.borrow_limit_crossed_timestamp == 0 {
                self.liquidity.borrow_limit_crossed_timestamp = timestamp;
            }
           
        } else {
            self.liquidity.borrow_limit_crossed_timestamp = 0;
        }
    }



    pub fn projected_accrual_duration(&self, time_period: Fraction) -> Result<AccrualDuration> {
        Ok(match self.config.get_interest_rate_basis() {
            InterestRateBasis::Legacy => {
                AccrualDuration::slots(checked_secs_to_slots(time_period)?)
            }
            InterestRateBasis::TrueApr => AccrualDuration::seconds(
                time_period
                    .try_to_ceil()
                    .ok_or_else(|| error!(LendingError::MathOverflow))?,
            ),
        })
    }







    pub fn calculate_future_cumulative_borrow_rate(
        &self,
        duration: AccrualDuration,
    ) -> Result<BigFraction> {
        let previous_cumulative_borrow_rate =
            BigFraction::from(self.liquidity.cumulative_borrow_rate_bsf);

        let compounded_interest_rate = approximate_compounded_interest(
            self.current_borrow_rate()? + self.config.host_fixed_interest_rate(),
            duration,
        );

        Ok(previous_cumulative_borrow_rate * BigFraction::from(compounded_interest_rate))
    }


    pub fn calculate_borrow(
        &self,
        borrow_size: BorrowSize,
        max_borrow_factor_adjusted_debt_value: Fraction,
        referral_fee_bps: u16,
        is_in_elevation_group: bool,
        has_referrer: bool,
    ) -> Result<CalculateBorrowResult> {
        let borrow_factor_f = self.borrow_factor_f(is_in_elevation_group);

        match borrow_size {
            BorrowSize::AllAvailable => self.calculate_borrow_all_available(
                max_borrow_factor_adjusted_debt_value,
                referral_fee_bps,
                has_referrer,
                borrow_factor_f,
            ),
            BorrowSize::Exact(receive_amount) => self.calculate_borrow_exact(
                receive_amount,
                max_borrow_factor_adjusted_debt_value,
                referral_fee_bps,
                has_referrer,
                borrow_factor_f,
            ),
            BorrowSize::AtMost(requested_receive_amount) => {
                let borrow_exact_result = self.calculate_borrow_exact(
                    requested_receive_amount,
                    max_borrow_factor_adjusted_debt_value,
                    referral_fee_bps,
                    has_referrer,
                    borrow_factor_f,
                );
               
               
               
               
               
                if borrow_exact_result == err!(LendingError::BorrowTooLarge)
                    || borrow_exact_result == err!(LendingError::BorrowLimitExceeded)
                    || borrow_exact_result == err!(LendingError::InsufficientLiquidity)
                {
                    self.calculate_borrow_all_available(
                        max_borrow_factor_adjusted_debt_value,
                        referral_fee_bps,
                        has_referrer,
                        borrow_factor_f,
                    )
                } else {
                    borrow_exact_result
                }
            }
        }
    }

    fn calculate_borrow_all_available(
        &self,
        max_borrow_factor_adjusted_debt_value: Fraction,
        referral_fee_bps: u16,
        has_referrer: bool,
        borrow_factor_f: Fraction,
    ) -> Result<CalculateBorrowResult> {
        let max_obligation_borrow_amount = self
            .liquidity
            .market_value_to_liquidity_amount(max_borrow_factor_adjusted_debt_value)
            / borrow_factor_f;
        let max_reserve_borrow_amount = min(
            self.remaining_borrow_capacity(),
            self.freely_available_liquidity_amount().into(),
        );
        let borrow_amount_f = min(max_obligation_borrow_amount, max_reserve_borrow_amount);
        let (origination_fee, referrer_fee) = self.config.fees.calculate_borrow_fees(
            borrow_amount_f,
            FeeCalculation::Inclusive,
            referral_fee_bps,
            has_referrer,
        )?;
        let borrow_amount: u64 = borrow_amount_f.to_floor();
        let receive_amount = borrow_amount - origination_fee - referrer_fee;

        Ok(CalculateBorrowResult {
            borrow_amount_f,
            receive_amount,
            origination_fee,
            referrer_fee,
        })
    }

    fn calculate_borrow_exact(
        &self,
        receive_amount: u64,
        max_borrow_factor_adjusted_debt_value: Fraction,
        referral_fee_bps: u16,
        has_referrer: bool,
        borrow_factor_f: Fraction,
    ) -> Result<CalculateBorrowResult> {
        let receive_amount_f = Fraction::from(receive_amount);
        let (origination_fee, referrer_fee) = self.config.fees.calculate_borrow_fees(
            receive_amount_f,
            FeeCalculation::Exclusive,
            referral_fee_bps,
            has_referrer,
        )?;
        let borrow_amount_f = receive_amount_f + Fraction::from_num(origination_fee + referrer_fee);
        let debt_value = self
            .liquidity
            .liquidity_amount_to_market_value(borrow_amount_f);
        let borrow_factor_adjusted_debt_value = debt_value * borrow_factor_f;

        if borrow_factor_adjusted_debt_value > max_borrow_factor_adjusted_debt_value {
            xmsg!(
                "Borrow value {} cannot exceed maximum borrow value {}",
                borrow_factor_adjusted_debt_value.to_display(),
                max_borrow_factor_adjusted_debt_value.to_display(),
            );
            return err!(LendingError::BorrowTooLarge);
        }
        let remaining_borrow_capacity_f = self.remaining_borrow_capacity();
        if borrow_amount_f > remaining_borrow_capacity_f {
            xmsg!(
                "Borrowing {} (including fees: {}) would exceed the reserve's remaining limit {}",
                receive_amount,
                borrow_amount_f.to_display(),
                remaining_borrow_capacity_f.to_display(),
            );
            return err!(LendingError::BorrowLimitExceeded);
        }
        let reserve_available_liquidity_f =
            Fraction::from(self.freely_available_liquidity_amount());
        if borrow_amount_f > reserve_available_liquidity_f {
            xmsg!(
                "Borrowing {} (including fees: {}) would exceed the reserve's remaining liquidity {}",
                receive_amount,
                borrow_amount_f.to_display(),
                reserve_available_liquidity_f.to_display(),
            );
            return err!(LendingError::InsufficientLiquidity);
        }
        Ok(CalculateBorrowResult {
            borrow_amount_f,
            receive_amount,
            origination_fee,
            referrer_fee,
        })
    }


    pub fn calculate_repay(
        &self,
        amount_to_repay: u64,
        borrowed_amount: Fraction,
    ) -> CalculateRepayResult {
        let settle_amount = if amount_to_repay == u64::MAX {
            borrowed_amount
        } else {
            min(Fraction::from(amount_to_repay), borrowed_amount)
        };
        let repay_amount = settle_amount.to_ceil();

        CalculateRepayResult {
            settle_amount,
            repay_amount,
        }
    }


    pub fn calculate_redeem_fees(&self) -> u64 {
        min(
            self.freely_available_liquidity_amount(),
            self.liquidity.accumulated_protocol_fees().to_floor(),
        )
    }


    pub fn deposit_limit_crossed(&self) -> bool {
        self.liquidity.total_supply() > Fraction::from(self.config.deposit_limit)
    }


    pub fn borrow_limit_crossed(&self) -> bool {
        self.liquidity.total_borrow() > Fraction::from(self.config.borrow_limit)
    }


    pub fn get_withdraw_referrer_fees(&self, referrer_token_state: &ReferrerTokenState) -> u64 {
        let available_unclaimed: u64 = min(
            referrer_token_state.amount_unclaimed(),
            self.liquidity.accumulated_referrer_fees(),
        )
        .to_floor();
        min(
            available_unclaimed,
            self.freely_available_liquidity_amount(),
        )
    }



    fn withdraw_including_queued(&mut self, liquidity_amount: u64) -> Result<()> {
        if liquidity_amount > self.liquidity.total_available_amount {
            xmsg!(
                "Withdraw amount {} cannot exceed the total available amount {}",
                liquidity_amount,
                self.liquidity.total_available_amount
            );
            return err!(LendingError::InsufficientLiquidity);
        }
        self.liquidity.total_available_amount -= liquidity_amount;
        Ok(())
    }


    fn withdraw_freely_available(&mut self, liquidity_amount: u64) -> Result<()> {
        let freely_available_amount = self.freely_available_liquidity_amount();
        if liquidity_amount > freely_available_amount {
            xmsg!(
                "Withdraw liquidity amount {} cannot exceed the freely available amount {}",
                liquidity_amount,
                freely_available_amount
            );
            return err!(LendingError::InsufficientLiquidity);
        }
        self.liquidity.total_available_amount -= liquidity_amount;
        Ok(())
    }





    pub fn is_used(&self, min_initial_deposit_amount: u64) -> bool {
        self.total_available_liquidity_amount() > min_initial_deposit_amount
            || self.liquidity.total_borrow() > Fraction::ZERO
            || self.collateral.mint_total_supply > min_initial_deposit_amount
    }


    pub fn is_usage_blocked(&self) -> bool {
        self.config.deposit_limit == 0 && self.config.borrow_limit == 0
    }





    pub fn is_predeposit(&self, min_initial_deposit_amount: u64) -> bool {
        !self.is_used(min_initial_deposit_amount) && self.is_usage_blocked()
    }

    pub fn has_initial_deposit(&self) -> bool {
        self.total_available_liquidity_amount() > 0 || self.collateral.mint_total_supply > 0
    }
}


pub struct InitReserveParams {

    pub clock: Clock,

    pub lending_market: Pubkey,

    pub liquidity: Box<ReserveLiquidity>,

    pub collateral: Box<ReserveCollateral>,

    pub config: Box<ReserveConfig>,
}


#[derive(Debug, PartialEq, Eq)]
#[zero_copy]
#[repr(C)]
pub struct ReserveLiquidity {

    pub mint_pubkey: Pubkey,

    pub supply_vault: Pubkey,

    pub fee_vault: Pubkey,






    pub total_available_amount: u64,


    pub borrowed_amount_sf: PodU128,

    pub market_price_sf: PodU128,

    pub market_price_last_updated_ts: u64,

    pub mint_decimals: u64,



    pub deposit_limit_crossed_timestamp: u64,


    pub borrow_limit_crossed_timestamp: u64,


    pub cumulative_borrow_rate_bsf: BigFractionBytes,

    pub accumulated_protocol_fees_sf: PodU128,

    pub accumulated_referrer_fees_sf: PodU128,

    pub pending_referrer_fees_sf: PodU128,

    pub absolute_referral_rate_sf: PodU128,

    pub token_program: Pubkey,









    pub rewards_amount_available: u64,


    pub scope_chain_prices: [ScopeEntryPrice; 4],

    pub padding2: [u64; 42],
    pub padding3: [PodU128; 32],
}

impl ReserveLiquidity {
    pub fn set_borrowed_amount(&mut self, value: Fraction) {
        self.borrowed_amount_sf = PodU128::from(value.to_bits());
    }

    pub fn set_market_price(&mut self, value: Fraction) {
        self.market_price_sf = PodU128::from(value.to_bits());
    }


    pub fn accumulated_protocol_fees(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.accumulated_protocol_fees_sf))
    }

    pub fn set_accumulated_protocol_fees(&mut self, value: Fraction) {
        self.accumulated_protocol_fees_sf = PodU128::from(value.to_bits());
    }


    pub fn accumulated_referrer_fees(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.accumulated_referrer_fees_sf))
    }

    pub fn set_accumulated_referrer_fees(&mut self, value: Fraction) {
        self.accumulated_referrer_fees_sf = PodU128::from(value.to_bits());
    }


    pub fn pending_referrer_fees(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.pending_referrer_fees_sf))
    }

    pub fn set_pending_referrer_fees(&mut self, value: Fraction) {
        self.pending_referrer_fees_sf = PodU128::from(value.to_bits());
    }


    pub fn absolute_referral_rate(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.absolute_referral_rate_sf))
    }

    pub fn set_absolute_referral_rate(&mut self, value: Fraction) {
        self.absolute_referral_rate_sf = PodU128::from(value.to_bits());
    }
}


#[derive(Debug, Default, PartialEq, Eq)]
#[zero_copy]
#[repr(C)]
pub struct ScopeEntryPrice {
    pub value: u64,
    pub exp: u64,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeEntryId {
    pub feed: Pubkey,
    pub index: ScopePriceId,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeReading {
    pub entry: ScopeEntryId,
    pub price: ScopeEntryPrice,
}


#[derive(Debug, PartialEq, Eq, Default)]
#[zero_copy]
#[repr(C)]
pub struct WithdrawQueue {

    pub queued_collateral_amount: u64,



    pub next_issued_ticket_sequence_number: u64,




    pub next_withdrawable_ticket_sequence_number: u64,
}

impl WithdrawQueue {




    pub fn enqueue(&mut self, collateral_amount: u64) -> u64 {
        self.queued_collateral_amount += collateral_amount;
        let issued_sequence_number = self.next_issued_ticket_sequence_number;
        self.next_issued_ticket_sequence_number = issued_sequence_number + 1;
        issued_sequence_number
    }





    pub fn dequeue(&mut self, collateral_amount: u64, ticket_closed: bool) {
        self.queued_collateral_amount -= collateral_amount;
        if ticket_closed {
            self.next_withdrawable_ticket_sequence_number += 1;
        }
    }


    pub fn currently_withdrawable_ticket_sequence_number(&self) -> Option<u64> {
        if self.next_withdrawable_ticket_sequence_number < self.next_issued_ticket_sequence_number {
            Some(self.next_withdrawable_ticket_sequence_number)
        } else {
            None
        }
    }
}

impl Default for ReserveLiquidity {
    fn default() -> Self {
        Self {
            mint_pubkey: Pubkey::default(),
            supply_vault: Pubkey::default(),
            fee_vault: Pubkey::default(),
            total_available_amount: 0,
            borrowed_amount_sf: PodU128::from(0),
            cumulative_borrow_rate_bsf: BigFractionBytes::from(BigFraction::from(Fraction::ONE)),
            accumulated_protocol_fees_sf: PodU128::from(0),
            market_price_sf: PodU128::from(0),
            mint_decimals: 0,
            deposit_limit_crossed_timestamp: 0,
            borrow_limit_crossed_timestamp: 0,
            accumulated_referrer_fees_sf: PodU128::from(0),
            pending_referrer_fees_sf: PodU128::from(0),
            absolute_referral_rate_sf: PodU128::from(0),
            market_price_last_updated_ts: 0,
            token_program: Pubkey::default(),
            rewards_amount_available: 0,
            scope_chain_prices: Default::default(),
            padding2: default_array(),
            padding3: default_array(),
        }
    }
}

impl ReserveLiquidity {

    pub fn new(params: NewReserveLiquidityParams) -> Self {
        let NewReserveLiquidityParams {
            mint_pubkey,
            mint_decimals,
            mint_token_program,
            supply_vault,
            fee_vault,
            market_price_sf,
            initial_amount_deposited_in_reserve,
        } = params;

        Self {
            mint_pubkey,
            mint_decimals: mint_decimals.into(),
            supply_vault,
            fee_vault,
            total_available_amount: initial_amount_deposited_in_reserve,
            borrowed_amount_sf: PodU128::from(0),
            cumulative_borrow_rate_bsf: BigFractionBytes::from(BigFraction::from(Fraction::ONE)),
            accumulated_protocol_fees_sf: PodU128::from(0),
            market_price_sf: PodU128::from(market_price_sf),
            deposit_limit_crossed_timestamp: 0,
            borrow_limit_crossed_timestamp: 0,
            accumulated_referrer_fees_sf: PodU128::from(0),
            pending_referrer_fees_sf: PodU128::from(0),
            absolute_referral_rate_sf: PodU128::from(0),
            market_price_last_updated_ts: 0,
            token_program: mint_token_program,
            rewards_amount_available: 0,
            scope_chain_prices: Default::default(),
            padding2: default_array(),
            padding3: default_array(),
        }
    }


    pub fn total_supply(&self) -> Fraction {
        Fraction::from(self.total_available_amount) + self.total_borrow()
            - self.accumulated_protocol_fees()
            - self.accumulated_referrer_fees()
            - self.pending_referrer_fees()
    }


    pub fn total_borrow(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.borrowed_amount_sf))
    }


    pub fn deposit(&mut self, liquidity_amount: u64) -> Result<()> {
        self.total_available_amount = self
            .total_available_amount
            .checked_add(liquidity_amount)
            .ok_or(LendingError::MathOverflow)?;
        Ok(())
    }


    pub fn repay(&mut self, repay_amount: u64, settle_amount: Fraction) -> LendingResult<()> {
        self.total_available_amount = self
            .total_available_amount
            .checked_add(repay_amount)
            .ok_or(LendingError::MathOverflow)?;
        let borrowed_amount_f = self.total_borrow();
        let safe_settle_amount = min(settle_amount, borrowed_amount_f);
        self.set_borrowed_amount(
            borrowed_amount_f
                .checked_sub(safe_settle_amount)
                .ok_or_else(|| {
                    xmsg!(
                        "Borrowed amount {} cannot be less than settle amount {}",
                        borrowed_amount_f.to_display(),
                        safe_settle_amount.to_display()
                    );
                    LendingError::MathOverflow
                })?,
        );

        Ok(())
    }




    pub fn accumulate_early_repay_penalty(&mut self, penalty_lamports: u64) -> LendingResult<()> {
        let penalty_f = Fraction::from_num(penalty_lamports);
        let accumulated_protocol_fees_f = self.accumulated_protocol_fees();
        self.set_accumulated_protocol_fees(accumulated_protocol_fees_f + penalty_f);
        self.total_available_amount += penalty_lamports;
        Ok(())
    }














    pub fn add_liquidation_protocol_fee(&mut self, fee_amount: Fraction) -> LendingResult<()> {
        let accumulated_protocol_fees_f = self.accumulated_protocol_fees();
        self.set_accumulated_protocol_fees(accumulated_protocol_fees_f + fee_amount);
        Ok(())
    }


    pub fn utilization_rate(&self) -> Fraction {
        let total_supply = self.total_supply();
        if total_supply == Fraction::ZERO {
           
            return Fraction::ZERO;
        }
        self.total_borrow() / total_supply
    }


    pub fn mint_factor(&self) -> u64 {
        ten_pow(usize::try_from(self.mint_decimals).expect("mint decimals is expected to be <20"))
    }




   
    pub fn liquidity_amount_to_market_value(&self, liquidity_amount: Fraction) -> Fraction {
        let mint_factor_sf = u128::from(self.mint_factor()) * FRACTION_ONE_SCALED;
        liquidity_amount.full_mul_int_ratio(self.get_market_price().to_bits(), mint_factor_sf)
    }




    pub fn market_value_to_liquidity_amount(&self, market_value: Fraction) -> Fraction {
        let mint_factor_sf = u128::from(self.mint_factor()) * FRACTION_ONE_SCALED;
        market_value.full_mul_int_ratio(mint_factor_sf, self.get_market_price().to_bits())
    }








    fn compound_interest(
        &mut self,
        current_borrow_rate: Fraction,
        host_fixed_interest_rate: Fraction,
        duration: AccrualDuration,
        protocol_take_rate: Fraction,
        referral_rate: Fraction,
    ) -> LendingResult<()> {
       
        let previous_cumulative_borrow_rate = BigFraction::from(self.cumulative_borrow_rate_bsf);
        let previous_debt_f = self.total_borrow();
        let acc_protocol_fees_f = self.accumulated_protocol_fees();

       
        let compounded_interest_rate = approximate_compounded_interest(
            current_borrow_rate + host_fixed_interest_rate,
            duration,
        );
       
        let compounded_fixed_rate =
            approximate_compounded_interest(host_fixed_interest_rate, duration);

        let new_cumulative_borrow_rate: BigFraction =
            previous_cumulative_borrow_rate * BigFraction::from(compounded_interest_rate);

        let new_debt_f = previous_debt_f * compounded_interest_rate;

       
       

       
       

       
       

       
       

        let fixed_host_fee = (previous_debt_f * compounded_fixed_rate) - previous_debt_f;
        let net_new_variable_debt_f = new_debt_f - previous_debt_f - fixed_host_fee;

        let variable_protocol_fee_f = net_new_variable_debt_f * protocol_take_rate;
        let absolute_referral_rate = protocol_take_rate * referral_rate;
        let max_referrers_fees_f = net_new_variable_debt_f * absolute_referral_rate;

        let new_acc_protocol_fees_f =
            acc_protocol_fees_f + fixed_host_fee + variable_protocol_fee_f - max_referrers_fees_f;

       
        self.cumulative_borrow_rate_bsf = new_cumulative_borrow_rate.into();
        self.set_pending_referrer_fees(self.pending_referrer_fees() + max_referrers_fees_f);
        self.set_accumulated_protocol_fees(new_acc_protocol_fees_f);
        self.set_borrowed_amount(new_debt_f);
        self.set_absolute_referral_rate(absolute_referral_rate);

        Ok(())
    }












    pub fn forgive_debt(&mut self, liquidity_amount: Fraction) {
        let amt = self.total_borrow();
        let new_amt = amt.saturating_sub(liquidity_amount);
        self.set_borrowed_amount(new_amt);

       
        let mut remaining = Fraction::from(self.total_available_amount) + new_amt;
        let mut keep = |fees: Fraction| {
            let kept = min(fees, remaining);
            remaining -= kept;
            kept
        };
       
        self.set_accumulated_referrer_fees(keep(self.accumulated_referrer_fees()));
       
        self.set_pending_referrer_fees(keep(self.pending_referrer_fees()));
       
        self.set_accumulated_protocol_fees(keep(self.accumulated_protocol_fees()));
    }

    pub fn get_market_price(&self) -> Fraction {
        Fraction::from_bits(u128::from(self.market_price_sf))
    }
}


pub struct NewReserveLiquidityParams {

    pub mint_pubkey: Pubkey,

    pub mint_decimals: u8,

    pub mint_token_program: Pubkey,

    pub supply_vault: Pubkey,

    pub fee_vault: Pubkey,

    pub market_price_sf: u128,

    pub initial_amount_deposited_in_reserve: u64,
}


#[derive(Debug, Default, PartialEq, Eq)]
#[zero_copy]
#[repr(C)]
pub struct ReserveCollateral {

    pub mint_pubkey: Pubkey,

    pub mint_total_supply: u64,

    pub supply_vault: Pubkey,
    pub padding1: [PodU128; 32],
    pub padding2: [PodU128; 32],
}

impl ReserveCollateral {

    pub fn new(params: NewReserveCollateralParams) -> Self {
        let NewReserveCollateralParams {
            mint_pubkey,
            supply_vault,
            initial_collateral_supply,
        } = params;
        Self {
            mint_pubkey,
            mint_total_supply: initial_collateral_supply,
            supply_vault,
            padding1: [PodU128::from(0); 32],
            padding2: [PodU128::from(0); 32],
        }
    }


    pub fn mint(&mut self, collateral_amount: u64) -> Result<()> {
        self.mint_total_supply = self
            .mint_total_supply
            .checked_add(collateral_amount)
            .ok_or(LendingError::MathOverflow)?;
        Ok(())
    }


    pub fn burn(&mut self, collateral_amount: u64) -> Result<()> {
        self.mint_total_supply = self
            .mint_total_supply
            .checked_sub(collateral_amount)
            .ok_or_else(|| {
                xmsg!(
                    "Mint total supply {} cannot be less than collateral amount {}",
                    self.mint_total_supply,
                    collateral_amount
                );
                LendingError::MathOverflow
            })?;
        Ok(())
    }


    fn exchange_rate(&self, total_liquidity: Fraction) -> CollateralExchangeRate {
        if self.mint_total_supply == 0 || total_liquidity == Fraction::ZERO {
            INITIAL_COLLATERAL_RATE
        } else {
            CollateralExchangeRate::from_supply_and_liquidity(
                self.mint_total_supply,
                total_liquidity,
            )
        }
    }
}


#[derive(Clone, Copy, Debug)]
pub struct CollateralExchangeRate {
    collateral_supply: u128,
    liquidity: Fraction,
}

impl Default for CollateralExchangeRate {
    fn default() -> Self {
        Self::ONE
    }
}

impl CollateralExchangeRate {
    pub const ONE: Self = Self {
        collateral_supply: 1,
        liquidity: Fraction::ONE,
    };

    pub fn from_supply_and_liquidity(collateral_supply: u64, liquidity: Fraction) -> Self {
        Self {
            collateral_supply: collateral_supply.into(),
            liquidity,
        }
    }


    pub fn collateral_to_liquidity(&self, collateral_amount: u64) -> u64 {
        self.fraction_collateral_to_liquidity(collateral_amount.into())
            .to_floor()
    }



    pub fn collateral_to_liquidity_ceil(&self, collateral_amount: u64) -> u64 {
        let collateral_amount_u256 = U256::from(collateral_amount);
        let liquidity_sbf = BigFraction::from(self.liquidity).0;
        let collateral_supply_u256 = U256::from(self.collateral_supply);

        let liquidity_ceil_sbf = collateral_amount_u256
            .checked_mul(liquidity_sbf)
            .and_then(|res| res.checked_add(collateral_supply_u256 - U256::one()))
            .and_then(|res| res.checked_div(collateral_supply_u256))
            .expect("collateral_to_liquidity_ceil: liquidity_amount overflow on calculation");

        let liquidity_ceil_bf = BigFraction(liquidity_ceil_sbf);

        let liquidity_ceil_f = Fraction::try_from(liquidity_ceil_bf).expect(
            "collateral_to_liquidity_ceil: liquidity_amount overflow on fraction conversion",
        );

        liquidity_ceil_f.to_ceil()
    }





    pub fn checked_fraction_collateral_to_liquidity(
        &self,
        collateral_amount: Fraction,
    ) -> Option<Fraction> {
        (BigFraction::from(collateral_amount) * BigFraction::from(self.liquidity)
            / self.collateral_supply)
            .try_into()
            .ok()
    }





    pub fn saturating_fraction_collateral_to_liquidity(
        &self,
        collateral_amount: Fraction,
    ) -> Fraction {
        self.checked_fraction_collateral_to_liquidity(collateral_amount)
            .unwrap_or_else(|| Fraction::from(u64::MAX))
    }




    pub fn fraction_collateral_to_liquidity(&self, collateral_amount: Fraction) -> Fraction {
        self.checked_fraction_collateral_to_liquidity(collateral_amount)
            .expect("fraction_collateral_to_liquidity: liquidity_amount overflow")
    }




    pub fn fraction_collateral_to_liquidity_ceil(&self, collateral_amount: Fraction) -> Fraction {
        self.liquidity.full_mul_int_ratio_ceil(
            collateral_amount.to_bits(),
            Fraction::from_num(self.collateral_supply).to_bits(),
        )
    }




    pub fn fraction_liquidity_to_collateral(&self, liquidity_amount: Fraction) -> Fraction {
        (BigFraction::from(liquidity_amount) * self.collateral_supply / self.liquidity)
            .try_into()
           
           
            .expect("fraction_liquidity_to_collateral: collateral_amount overflow")
    }















    pub fn fraction_liquidity_to_collateral_ceil(&self, liquidity_amount: Fraction) -> Fraction {
        (BigFraction::from(liquidity_amount) * self.collateral_supply)
            .div_ceil(self.liquidity)
            .try_into()
           
           
            .expect("fraction_liquidity_to_collateral_ceil: collateral_amount overflow")
    }


    pub fn liquidity_to_collateral_fraction(&self, liquidity_amount: u64) -> Fraction {
        (BigFraction::from_num(self.collateral_supply * u128::from(liquidity_amount))
            / self.liquidity)
            .try_into()
           
           
            .expect("liquidity_to_collateral_fraction: collateral_amount overflow")
    }


    pub fn liquidity_to_collateral(&self, liquidity_amount: u64) -> u64 {
        let collateral_f = self.liquidity_to_collateral_fraction(liquidity_amount);
        collateral_f.try_to_floor().unwrap_or_else(|| {
           
           
            #[cfg(target_os = "solana")]
            panic!(
                "liquidity_to_collateral: collateral_amount overflow, collateral_f_scaled: {}",
                collateral_f.to_bits()
            );
            #[cfg(not(target_os = "solana"))]
            panic!(
                "liquidity_to_collateral: collateral_amount overflow, collateral_f: {}",
                collateral_f
            );
        })
    }


    pub fn liquidity_to_collateral_ceil(&self, liquidity_amount: u64) -> u64 {
        self.fraction_liquidity_to_collateral_ceil(Fraction::from_num(liquidity_amount))
            .to_ceil()
    }
}


pub struct NewReserveCollateralParams {

    pub mint_pubkey: Pubkey,

    pub supply_vault: Pubkey,

    pub initial_collateral_supply: u64,
}

static_assertions::const_assert_eq!(RESERVE_CONFIG_SIZE, std::mem::size_of::<ReserveConfig>());
static_assertions::const_assert_eq!(0, std::mem::size_of::<ReserveConfig>() % 8);

#[derive(BorshDeserialize, BorshSerialize, PartialEq, Eq, Derivative, Default)]
#[derivative(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[zero_copy]
#[repr(C)]
pub struct ReserveConfig {

    #[cfg_attr(feature = "serde", serde(with = "serde_reserve_status"))]
    pub status: u8,

    pub padding_deprecated_asset_tier: u8,

    pub host_fixed_interest_rate_bps: u16,

    pub min_deleveraging_bonus_bps: u16,



    #[cfg_attr(feature = "serde", serde(with = "serde_bool_u8"))]
    pub block_ctoken_usage: u8,



    pub early_repay_remaining_interest_pct: u8,






    #[cfg_attr(feature = "serde", serde(with = "serde_bool_u8"))]
    pub emergency_mode: u8,






    pub interest_rate_basis: u8,


    #[cfg_attr(feature = "serde", serde(skip_serializing, default))]
    #[derivative(Debug = "ignore")]
    pub reserved_1: [u8; 3],


    pub protocol_order_execution_fee_pct: u8,

    pub protocol_take_rate_pct: u8,

    pub protocol_liquidation_fee_pct: u8,


    pub loan_to_value_pct: u8,

    pub liquidation_threshold_pct: u8,

    pub min_liquidation_bonus_bps: u16,

    pub max_liquidation_bonus_bps: u16,

    pub bad_debt_liquidation_bonus_bps: u16,



    pub deleveraging_margin_call_period_secs: u64,


    pub deleveraging_threshold_decrease_bps_per_day: u64,

    pub fees: ReserveFees,

    pub borrow_rate_curve: BorrowRateCurve,

    pub borrow_factor_pct: u64,


    pub deposit_limit: u64,

    pub borrow_limit: u64,

    pub token_info: TokenInfo,


    pub deposit_withdrawal_cap: WithdrawalCaps,

    pub debt_withdrawal_cap: WithdrawalCaps,

    pub elevation_groups: [u8; 20],
    pub disable_usage_as_coll_outside_emode: u8,


    pub utilization_limit_block_borrowing_above_pct: u8,





    #[cfg_attr(feature = "serde", serde(with = "serde_bool_u8"))]
    pub autodeleverage_enabled: u8,






    #[cfg_attr(feature = "serde", serde(with = "serde_bool_u8"))]
    pub proposer_authority_locked: u8,




    pub borrow_limit_outside_elevation_group: u64,





    pub borrow_limit_against_this_collateral_in_elevation_group: [u64; 32],



    pub deleveraging_bonus_increase_bps_per_day: u64,







    pub debt_maturity_timestamp: u64,






    pub debt_term_seconds: u64,












    pub rewards_amount_per_accrual_unit: u64,




    #[cfg_attr(feature = "serde", serde(with = "bitflags_str", default))]
    pub permissioned_ops: u64,
}

impl ReserveConfig {

    pub fn get_interest_rate_basis(&self) -> InterestRateBasis {
        InterestRateBasis::try_from(self.interest_rate_basis).expect("invalid interest rate basis")
    }


    pub fn get_borrow_factor(&self) -> Fraction {
        max(
            Fraction::ONE,
            Fraction::from_percent(self.borrow_factor_pct),
        )
    }


    pub fn status(&self) -> ReserveStatus {
        ReserveStatus::try_from(self.status).unwrap()
    }

    pub fn is_autodeleverage_enabled(&self) -> bool {
        self.autodeleverage_enabled != false as u8
    }

    pub fn is_ctoken_usage_blocked(&self) -> bool {
        self.block_ctoken_usage != false as u8
    }

    pub fn is_emergency_mode(&self) -> bool {
        self.emergency_mode != false as u8
    }


    pub fn get_debt_term_seconds(&self) -> Option<u64> {
        if self.debt_term_seconds == 0 {
            None
        } else {
            Some(self.debt_term_seconds)
        }
    }


    pub fn get_early_repay_penalty_remaining_interest_pct(&self) -> Fraction {
        Fraction::from_percent(self.early_repay_remaining_interest_pct)
    }


    pub fn get_debt_maturity_timestamp(&self) -> Option<u64> {
        if self.debt_maturity_timestamp == 0 {
            return None;
        }
        Some(self.debt_maturity_timestamp)
    }






    pub fn get_secs_since_debt_maturity_reached(&self, current_timestamp: u64) -> Option<u64> {
        self.get_debt_maturity_timestamp()
            .and_then(|debt_maturity_timestamp| {
                current_timestamp.checked_sub(debt_maturity_timestamp)
            })
    }


    pub fn max_borrow_rate_bps(&self) -> u32 {
        self.borrow_rate_curve
            .points
            .iter()
            .map(|point| point.borrow_rate_bps)
            .max()
            .expect("curve has a static >0 length")
    }


    pub fn max_borrowing_utilization_rate(&self) -> Option<Fraction> {
        if self.utilization_limit_block_borrowing_above_pct == 0 {
            return None;
        }
        Some(Fraction::from_percent(
            self.utilization_limit_block_borrowing_above_pct,
        ))
    }

    pub fn protocol_take_rate(&self) -> Fraction {
        Fraction::from_percent(self.protocol_take_rate_pct)
    }

    pub fn host_fixed_interest_rate(&self) -> Fraction {
        Fraction::from_bps(self.host_fixed_interest_rate_bps)
    }


    pub fn protocol_order_execution_fee_rate(&self) -> Fraction {
        Fraction::from_percent(self.protocol_order_execution_fee_pct)
    }


    pub fn from_customized(
        source: &ReserveConfig,
        customizations: ReserveConfigCustomizations,
    ) -> Self {
       
        let &ReserveConfig {
            status: _,
            padding_deprecated_asset_tier: _,
            host_fixed_interest_rate_bps,
            min_deleveraging_bonus_bps,
            block_ctoken_usage,
            emergency_mode,
            interest_rate_basis,
            reserved_1: _,      
            protocol_order_execution_fee_pct,
            protocol_take_rate_pct,
            protocol_liquidation_fee_pct,
            loan_to_value_pct,
            liquidation_threshold_pct,
            min_liquidation_bonus_bps,
            max_liquidation_bonus_bps,
            bad_debt_liquidation_bonus_bps,
            deleveraging_margin_call_period_secs,
            deleveraging_threshold_decrease_bps_per_day,
            fees,
            borrow_rate_curve,
            borrow_factor_pct,
            deposit_limit: _,
            borrow_limit: _, 
            token_info,
            deposit_withdrawal_cap,
            debt_withdrawal_cap,
            elevation_groups,
            disable_usage_as_coll_outside_emode,
            utilization_limit_block_borrowing_above_pct,
            autodeleverage_enabled,
            proposer_authority_locked: _,
            borrow_limit_outside_elevation_group,
            borrow_limit_against_this_collateral_in_elevation_group,
            deleveraging_bonus_increase_bps_per_day,
            debt_maturity_timestamp,
            debt_term_seconds,
            early_repay_remaining_interest_pct,
            rewards_amount_per_accrual_unit: _,
            permissioned_ops: _,
        } = source;

       
        let ReserveConfigCustomizations {
            overridden_fixed_rate_bps,
            overridden_debt_term_seconds,
            overridden_elevation_groups,
        } = customizations;

        Self {
            status: ReserveStatus::Hidden.into(),
            padding_deprecated_asset_tier: 0,    
            host_fixed_interest_rate_bps,
            min_deleveraging_bonus_bps,
            block_ctoken_usage,
            emergency_mode,
            interest_rate_basis,
            reserved_1: default_array(),
            protocol_order_execution_fee_pct,
            protocol_take_rate_pct,
            protocol_liquidation_fee_pct,
            loan_to_value_pct,
            liquidation_threshold_pct,
            min_liquidation_bonus_bps,
            max_liquidation_bonus_bps,
            bad_debt_liquidation_bonus_bps,
            deleveraging_margin_call_period_secs,
            deleveraging_threshold_decrease_bps_per_day,
            fees,
            borrow_rate_curve: overridden_fixed_rate_bps
                .map(BorrowRateCurve::new_flat)
                .unwrap_or(borrow_rate_curve),
            borrow_factor_pct,
            deposit_limit: 0,
            borrow_limit: 0, 
            token_info: crate::TokenInfo {
                padding_1: [0; 12],
                ..token_info
            },
            deposit_withdrawal_cap,
            debt_withdrawal_cap,
            elevation_groups: overridden_elevation_groups.unwrap_or(elevation_groups),
            disable_usage_as_coll_outside_emode,
            utilization_limit_block_borrowing_above_pct,
            autodeleverage_enabled,
            proposer_authority_locked: false as u8,
            borrow_limit_outside_elevation_group,
            borrow_limit_against_this_collateral_in_elevation_group,
            deleveraging_bonus_increase_bps_per_day,
            debt_maturity_timestamp,
            debt_term_seconds: overridden_debt_term_seconds.unwrap_or(debt_term_seconds),
            early_repay_remaining_interest_pct,
            rewards_amount_per_accrual_unit: 0,
            permissioned_ops: 0,
        }
    }
}

#[repr(u8)]
#[derive(
    AnchorSerialize,
    AnchorDeserialize,
    TryFromPrimitive,
    IntoPrimitive,
    PartialEq,
    Eq,
    Debug,
    Clone,
    Copy,
)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]

#[borsh(use_discriminant = false)]
pub enum ReserveStatus {
    Active = 0,
    Obsolete = 1,
    Hidden = 2,
}


#[derive(BorshDeserialize, BorshSerialize, PartialEq, Eq, Default, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[zero_copy]
#[repr(C)]
pub struct WithdrawalCaps {
    pub config_capacity: i64,
    #[cfg_attr(
        all(feature = "serde", not(feature = "serialize_caps_interval_values")),
        serde(skip)
    )]
    pub current_total: i64,
    #[cfg_attr(
        all(feature = "serde", not(feature = "serialize_caps_interval_values")),
        serde(skip)
    )]
    pub last_interval_start_timestamp: u64,
    pub config_interval_length_seconds: u64,
}






#[derive(BorshDeserialize, BorshSerialize, Default, PartialEq, Eq, Derivative)]
#[derivative(Debug)]
#[zero_copy]
#[repr(C)]
pub struct ReserveFees {






    pub origination_fee_sf: u64,


    pub flash_loan_fee_sf: u64,

    #[derivative(Debug = "ignore")]
    pub padding: [u8; 8],
}

#[cfg(feature = "serde")]
mod serde_reserve_fees {
    use std::{fmt, result::Result};

    use serde::{
        de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor},
        ser::Serialize,
    };

    use super::*;

    impl<'de> Deserialize<'de> for ReserveFees {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            #[derive(serde::Deserialize)]
            #[serde(field_identifier, rename_all = "snake_case")]
            enum Field {
                OriginationFee,
                FlashLoanFee,
            }

            struct ReserveFeesVisitor;
            impl<'de> Visitor<'de> for ReserveFeesVisitor {
                type Value = ReserveFees;

                fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                    formatter.write_str("struct ReserveFees")
                }

                fn visit_seq<V>(self, mut seq: V) -> Result<ReserveFees, V::Error>
                where
                    V: SeqAccess<'de>,
                {
                    let origination_fee_sf = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
                    let flash_loan_fee_sf = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                    Ok(ReserveFees {
                        origination_fee_sf,
                        flash_loan_fee_sf,
                        padding: [0; 8],
                    })
                }

                fn visit_map<V>(self, mut map: V) -> Result<ReserveFees, V::Error>
                where
                    V: MapAccess<'de>,
                {
                    let mut origination_fee_f: Option<Fraction> = None;
                    let mut flash_loan_fee_f: Option<Fraction> = None;
                    while let Some(key) = map.next_key()? {
                        match key {
                            Field::OriginationFee => {
                                if origination_fee_f.is_some() {
                                    return Err(de::Error::duplicate_field("origination_fee"));
                                }
                                origination_fee_f = Some(map.next_value()?);
                            }
                            Field::FlashLoanFee => {
                                if flash_loan_fee_f.is_some() {
                                    return Err(de::Error::duplicate_field("flash_loan_fee"));
                                }

                               

                                let flash_loan_fee_str: Option<String> = map.next_value()?;
                                match flash_loan_fee_str.as_deref() {
                                    Some("disabled") => {
                                        flash_loan_fee_f = None;
                                    }
                                    Some(x) => {
                                        flash_loan_fee_f =
                                            Some(Fraction::from_str(x).map_err(|_| {
                                                de::Error::custom(
                                                    "flash_loan_fee must be a fraction",
                                                )
                                            })?);
                                    }
                                    None => {
                                        return Err(de::Error::custom(
                                            "flash_loan_fee must be a fraction or 'disabled'",
                                        ));
                                    }
                                }
                            }
                        }
                    }

                    let origination_fee_f = origination_fee_f
                        .ok_or_else(|| de::Error::missing_field("origination_fee"))?;
                    let flash_loan_fee_f =
                        flash_loan_fee_f.unwrap_or(Fraction::from_bits(u64::MAX.into()));
                    Ok(ReserveFees {
                        origination_fee_sf: u64::try_from(origination_fee_f.to_bits()).map_err(
                            |_| de::Error::custom("origination_fee does not fit in u64"),
                        )?,
                        flash_loan_fee_sf: u64::try_from(flash_loan_fee_f.to_bits())
                            .map_err(|_| de::Error::custom("flash_loan_fee does not fit in u64"))?,
                        padding: [0; 8],
                    })
                }
            }

            const FIELDS: &[&str] = &["origination_fee", "flash_loan_fee"];
            deserializer.deserialize_struct("ReserveFees", FIELDS, ReserveFeesVisitor)
        }
    }

    impl Serialize for ReserveFees {
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            #[derive(serde::Serialize)]
            struct ReserveFeesSerde {
                origination_fee: Fraction,
                flash_loan_fee: String,
            }

            let origination_fee_f = Fraction::from_bits(self.origination_fee_sf.into());

            let flash_loan_fee = if self.flash_loan_fee_sf == u64::MAX {
                "disabled".to_string()
            } else {
                Fraction::from_bits(self.flash_loan_fee_sf.into()).to_string()
            };

            let fees = ReserveFeesSerde {
                origination_fee: origination_fee_f,
                flash_loan_fee,
            };
            fees.serialize(serializer)
        }
    }
}

impl ReserveFees {

    pub fn calculate_borrow_fees(
        &self,
        borrow_amount: Fraction,
        fee_calculation: FeeCalculation,
        referral_fee_bps: u16,
        has_referrer: bool,
    ) -> Result<(u64, u64)> {
        self.calculate_fees(
            borrow_amount,
            self.origination_fee_sf,
            fee_calculation,
            referral_fee_bps,
            has_referrer,
        )
    }


    pub fn calculate_flash_loan_fees(
        &self,
        flash_loan_amount_f: Fraction,
        referral_fee_bps: u16,
        has_referrer: bool,
    ) -> Result<(u64, u64)> {
        let (protocol_fee, referral_fee) = self.calculate_fees(
            flash_loan_amount_f,
            self.flash_loan_fee_sf,
            FeeCalculation::Exclusive,
            referral_fee_bps,
            has_referrer,
        )?;

        Ok((protocol_fee, referral_fee))
    }



    fn calculate_fees(
        &self,
        amount: Fraction,
        fee_sf: u64,
        fee_calculation: FeeCalculation,
        referral_fee_bps: u16,
        has_referrer: bool,
    ) -> Result<(u64, u64)> {
        let origination_fee_rate = Fraction::from_bits(fee_sf.into());
        let referral_fee_rate = Fraction::from_bps(referral_fee_bps);
        if origination_fee_rate > Fraction::ZERO && amount > Fraction::ZERO {
            let need_to_assess_referral_fee = referral_fee_rate > Fraction::ZERO && has_referrer;
            let minimum_fee = 1u64;

            let origination_fee_amount = match fee_calculation {
               
                FeeCalculation::Exclusive => amount.mul(origination_fee_rate),
               
                FeeCalculation::Inclusive => {
                    let origination_fee_rate =
                        origination_fee_rate.div(origination_fee_rate.add(Fraction::ONE));
                    amount.mul(origination_fee_rate)
                }
            };

            let origination_fee_f = origination_fee_amount.max(minimum_fee.into());
            if origination_fee_f >= amount {
                xmsg!("Borrow amount is too small to receive liquidity after fees");
                return err!(LendingError::BorrowTooSmall);
            }

            let origination_fee: u64 = origination_fee_f.to_round();
            let referral_fee = if need_to_assess_referral_fee {
               
                if referral_fee_bps == 10_000 {
                    origination_fee
                } else {
                    let referral_fee_f = origination_fee_f * referral_fee_rate;
                    referral_fee_f.to_floor::<u64>()
                }
            } else {
                0
            };

            let protocol_fee = origination_fee - referral_fee;

            Ok((protocol_fee, referral_fee))
        } else {
            Ok((0, 0))
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Debug, PartialEq, Eq)]

pub enum FeeCalculation {

    Exclusive,

    Inclusive,
}
























pub fn approximate_compounded_interest(rate: Fraction, duration: AccrualDuration) -> Fraction {
    let AccrualDuration {
        elapsed_units,
        units_per_year,
    } = duration;
    let base = rate / u128::from(units_per_year);

    match elapsed_units {
        0 => return Fraction::ONE,
        1 => return Fraction::ONE + base,
        2 => return (Fraction::ONE + base) * (Fraction::ONE + base),
        3 => return (Fraction::ONE + base) * (Fraction::ONE + base) * (Fraction::ONE + base),
        4 => {
            let pow_two = (Fraction::ONE + base) * (Fraction::ONE + base);
            return pow_two * pow_two;
        }
        _ => (),
    }

    let exp: u128 = elapsed_units.into();
   
    let exp_minus_one = exp.wrapping_sub(1);
    let exp_minus_two = exp.wrapping_sub(2);

    let first_term = base * exp;

    let second_term = (first_term * base * exp_minus_one) / 2;

    let third_term = (second_term * base * exp_minus_two) / 3;

    Fraction::ONE + first_term + second_term + third_term
}


pub struct ReserveConfigCustomizations {

    pub overridden_fixed_rate_bps: Option<u32>,


    pub overridden_debt_term_seconds: Option<u64>,


    pub overridden_elevation_groups: Option<[u8; 20]>,
}



















