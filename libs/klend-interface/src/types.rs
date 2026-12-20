use borsh::{BorshDeserialize, BorshSerialize};
use solana_pubkey::Pubkey;

use crate::KVAULT_PROGRAM_ID;

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct InitObligationArgs {
    pub tag: u8,
    pub id: u8,
}

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct BorrowOrderConfigArgs {
    pub remaining_debt_amount: u64,
    pub max_borrow_rate_bps: u32,
    pub min_debt_term_seconds: u64,
    pub fillable_until_timestamp: u64,
    pub enable_auto_rollover_on_filled_borrows: bool,
}

#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ObligationOrder {
    pub condition_threshold_sf: u128,
    pub opportunity_parameter_sf: u128,
    pub min_execution_bonus_bps: u16,
    pub max_execution_bonus_bps: u16,
    pub condition_type: u8,
    pub opportunity_type: u8,
    pub padding1: [u8; 2],
    pub max_borrow_rate_bps: u32,
    pub min_debt_term_seconds: u32,
    pub debt_mint_address: Pubkey,
    pub collateral_mint_address: Pubkey,
    pub padding2: [u128; 1],
}

#[derive(BorshSerialize, BorshDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
// Borsh 0.10 encoded the variant index and ignored explicit values; keep that wire format.
#[borsh(use_discriminant = false)]
pub enum ProgressCallbackType {
    #[default]
    None = 0,
    KlendQueueAccountingHandlerOnKvault = 1,
}

impl ProgressCallbackType {
    /// The target program to be called-back, matching the on-chain validation.
    pub fn program_address(&self) -> Pubkey {
        match self {
            ProgressCallbackType::None => Pubkey::default(),
            ProgressCallbackType::KlendQueueAccountingHandlerOnKvault => KVAULT_PROGRAM_ID,
        }
    }
}

/// Optional customizations applied after cloning a reserve config.
#[derive(BorshSerialize, BorshDeserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ReserveConfigCustomizationArgs {
    /// Gate flag for `fixed_borrow_rate_bps` (0 = don't override).
    pub override_fixed_rate_bps: u8,
    /// Fixed borrow rate to apply (only effective when `override_fixed_rate_bps != 0`).
    pub fixed_borrow_rate_bps: u32,
    /// Gate flag for `debt_term_seconds` (0 = don't override).
    pub override_debt_term_seconds: u8,
    /// Debt term override value (only effective when `override_debt_term_seconds != 0`).
    pub debt_term_seconds: u64,
    /// Whether to clear elevation groups from the cloned config.
    pub clear_elevation_groups: u8,
}

/// Mode for the `update_obligation_config` instruction.
#[derive(BorshSerialize, BorshDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
// Borsh 0.10 encoded the variant index and ignored explicit values; keep that wire format.
#[borsh(use_discriminant = false)]
pub enum UpdateObligationConfigMode {
    FixedTermRolloverEnabled = 0,
    FixedTermRolloverMaxBorrowRateBps = 1,
    FixedTermRolloverMinDebtTermSeconds = 2,
    FixedTermRolloverOpenTermAllowed = 3,
    MigrationToFixedEnabled = 4,
    FixedTermRolloverWindowDurationDays = 5,
}

#[cfg(test)]
mod tests {
    //! Borsh 1 must produce the bytes Borsh 0.10 did. Each expected value is built by hand from the
    //! field types, never with the same derive.

    use borsh::BorshDeserialize;

    use super::*;
    use crate::instructions::ctoken_exchange_rate::ExchangeRateWithDecimals;

    // Borsh encoding of the instruction argument types:
    // - [x] `ProgressCallbackType`: each variant as its position (`use_discriminant = false`)
    // - [x] `UpdateObligationConfigMode`: each variant as its position
    // - [x] an enum byte past the last variant is rejected
    // - [x] `ObligationOrder`: the fields in order, little-endian, with no padding
    // - [x] `InitObligationArgs`: the fields in order
    // - [x] `BorrowOrderConfigArgs`: the fields in order, little-endian, the bool as one byte
    // - [x] `ReserveConfigCustomizationArgs`: the fields in order, little-endian
    // - [x] `ExchangeRateWithDecimals` (return data): the fields in order, little-endian
    #[test]
    fn test_borsh_encoding() {
        {
            // - `ProgressCallbackType`: each variant as its position (`use_discriminant = false`)
            for (variant, byte) in [
                (ProgressCallbackType::None, 0),
                (ProgressCallbackType::KlendQueueAccountingHandlerOnKvault, 1),
            ] {
                assert_eq!(borsh::to_vec(&variant).unwrap(), [byte]);
                assert_eq!(
                    ProgressCallbackType::try_from_slice(&[byte]).unwrap(),
                    variant
                );
            }
        }
        {
            // - `UpdateObligationConfigMode`: each variant as its position
            for (variant, byte) in [
                (UpdateObligationConfigMode::FixedTermRolloverEnabled, 0),
                (
                    UpdateObligationConfigMode::FixedTermRolloverMaxBorrowRateBps,
                    1,
                ),
                (
                    UpdateObligationConfigMode::FixedTermRolloverMinDebtTermSeconds,
                    2,
                ),
                (
                    UpdateObligationConfigMode::FixedTermRolloverOpenTermAllowed,
                    3,
                ),
                (UpdateObligationConfigMode::MigrationToFixedEnabled, 4),
                (
                    UpdateObligationConfigMode::FixedTermRolloverWindowDurationDays,
                    5,
                ),
            ] {
                assert_eq!(borsh::to_vec(&variant).unwrap(), [byte]);
                assert_eq!(
                    UpdateObligationConfigMode::try_from_slice(&[byte]).unwrap(),
                    variant
                );
            }
        }
        {
            // - an enum byte past the last variant is rejected
            assert_eq!(
                ProgressCallbackType::try_from_slice(&[2])
                    .unwrap_err()
                    .kind(),
                std::io::ErrorKind::InvalidData,
            );
            assert_eq!(
                UpdateObligationConfigMode::try_from_slice(&[6])
                    .unwrap_err()
                    .kind(),
                std::io::ErrorKind::InvalidData,
            );
        }
        {
            // - `ObligationOrder`: the fields in order, little-endian, with no padding
            let debt_mint = Pubkey::new_from_array([7; 32]);
            let collateral_mint = Pubkey::new_from_array([9; 32]);
            let order = ObligationOrder {
                condition_threshold_sf: 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10,
                opportunity_parameter_sf: u128::MAX - 1,
                min_execution_bonus_bps: 0x1112,
                max_execution_bonus_bps: 0x1314,
                condition_type: 0x15,
                opportunity_type: 0x16,
                padding1: [0x17, 0x18],
                max_borrow_rate_bps: 0x191a_1b1c,
                min_debt_term_seconds: 0x1d1e_1f20,
                debt_mint_address: debt_mint,
                collateral_mint_address: collateral_mint,
                padding2: [0x2122_2324],
            };

            let mut expected = Vec::new();
            expected.extend_from_slice(&order.condition_threshold_sf.to_le_bytes());
            expected.extend_from_slice(&order.opportunity_parameter_sf.to_le_bytes());
            expected.extend_from_slice(&order.min_execution_bonus_bps.to_le_bytes());
            expected.extend_from_slice(&order.max_execution_bonus_bps.to_le_bytes());
            expected.push(order.condition_type);
            expected.push(order.opportunity_type);
            expected.extend_from_slice(&order.padding1);
            expected.extend_from_slice(&order.max_borrow_rate_bps.to_le_bytes());
            expected.extend_from_slice(&order.min_debt_term_seconds.to_le_bytes());
            expected.extend_from_slice(&[7; 32]);
            expected.extend_from_slice(&[9; 32]);
            expected.extend_from_slice(&order.padding2[0].to_le_bytes());
            assert_eq!(
                expected.len(),
                16 + 16 + 2 + 2 + 1 + 1 + 2 + 4 + 4 + 32 + 32 + 16
            );

            assert_eq!(borsh::to_vec(&order).unwrap(), expected);
            assert_eq!(ObligationOrder::try_from_slice(&expected).unwrap(), order);
        }
        {
            // - `InitObligationArgs`: the fields in order
            let args = InitObligationArgs {
                tag: 0x01,
                id: 0x02,
            };
            let expected = [0x01, 0x02];

            assert_eq!(borsh::to_vec(&args).unwrap(), expected);
            assert_eq!(InitObligationArgs::try_from_slice(&expected).unwrap(), args);
        }
        {
            // - `BorrowOrderConfigArgs`: the fields in order, little-endian, the bool as one byte
            let args = BorrowOrderConfigArgs {
                remaining_debt_amount: 0x0102_0304_0506_0708,
                max_borrow_rate_bps: 0x090a_0b0c,
                min_debt_term_seconds: 0x1112_1314_1516_1718,
                fillable_until_timestamp: 0x2122_2324_2526_2728,
                enable_auto_rollover_on_filled_borrows: true,
            };

            let mut expected = Vec::new();
            expected.extend_from_slice(&args.remaining_debt_amount.to_le_bytes());
            expected.extend_from_slice(&args.max_borrow_rate_bps.to_le_bytes());
            expected.extend_from_slice(&args.min_debt_term_seconds.to_le_bytes());
            expected.extend_from_slice(&args.fillable_until_timestamp.to_le_bytes());
            expected.push(1);
            assert_eq!(expected.len(), 8 + 4 + 8 + 8 + 1);

            assert_eq!(borsh::to_vec(&args).unwrap(), expected);
            assert_eq!(
                BorrowOrderConfigArgs::try_from_slice(&expected).unwrap(),
                args
            );
        }
        {
            // - `ReserveConfigCustomizationArgs`: the fields in order, little-endian
            let args = ReserveConfigCustomizationArgs {
                override_fixed_rate_bps: 0x01,
                fixed_borrow_rate_bps: 0x0203_0405,
                override_debt_term_seconds: 0x06,
                debt_term_seconds: 0x1112_1314_1516_1718,
                clear_elevation_groups: 0x07,
            };

            let mut expected = Vec::new();
            expected.push(args.override_fixed_rate_bps);
            expected.extend_from_slice(&args.fixed_borrow_rate_bps.to_le_bytes());
            expected.push(args.override_debt_term_seconds);
            expected.extend_from_slice(&args.debt_term_seconds.to_le_bytes());
            expected.push(args.clear_elevation_groups);
            assert_eq!(expected.len(), 1 + 4 + 1 + 8 + 1);

            assert_eq!(borsh::to_vec(&args).unwrap(), expected);
            assert_eq!(
                ReserveConfigCustomizationArgs::try_from_slice(&expected).unwrap(),
                args
            );
        }
        {
            // - `ExchangeRateWithDecimals` (return data): the fields in order, little-endian
            let rate = ExchangeRateWithDecimals {
                exchange_rate_sf: 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10,
                mint_decimals: 0x11,
            };

            let mut expected = Vec::new();
            expected.extend_from_slice(&rate.exchange_rate_sf.to_le_bytes());
            expected.push(rate.mint_decimals);
            assert_eq!(expected.len(), 16 + 1);

            assert_eq!(borsh::to_vec(&rate).unwrap(), expected);
            assert_eq!(
                ExchangeRateWithDecimals::try_from_slice(&expected).unwrap(),
                rate
            );
        }
    }
}
