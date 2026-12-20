use borsh::BorshSerialize;
use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;

use crate::{discriminators, util::*, KLEND_PROGRAM_ID};

// ---------------------------------------------------------------------------
// refresh_reserve
// ---------------------------------------------------------------------------

pub struct RefreshReserveAccounts {
    pub reserve: Pubkey,
    pub lending_market: Pubkey,
    pub scope_prices: Option<Pubkey>,
}

/// The three deprecated oracle positions contain program-ID placeholders and are ignored
/// by the program. Only Scope prices are read.
pub fn refresh_reserve(accounts: RefreshReserveAccounts) -> Instruction {
    let data = discriminators::REFRESH_RESERVE.to_vec();

    Instruction {
        program_id: KLEND_PROGRAM_ID,
        accounts: vec![
            writable(accounts.reserve),
            readonly(accounts.lending_market),
            optional_account(&KLEND_PROGRAM_ID, None, false),
            optional_account(&KLEND_PROGRAM_ID, None, false),
            optional_account(&KLEND_PROGRAM_ID, None, false),
            optional_account(&KLEND_PROGRAM_ID, accounts.scope_prices, false),
        ],
        data,
    }
}

// ---------------------------------------------------------------------------
// refresh_reserves_batch
// ---------------------------------------------------------------------------

pub fn refresh_reserves_batch(
    skip_price_updates: bool,
    remaining_accounts: Vec<AccountMeta>,
) -> Instruction {
    #[derive(BorshSerialize)]
    struct Args {
        skip_price_updates: bool,
    }

    let args = Args { skip_price_updates };
    let mut data = discriminators::REFRESH_RESERVES_BATCH.to_vec();
    args.serialize(&mut data).unwrap();

    Instruction {
        program_id: KLEND_PROGRAM_ID,
        accounts: remaining_accounts,
        data,
    }
}

// ---------------------------------------------------------------------------
// refresh_obligation
// ---------------------------------------------------------------------------

pub struct RefreshObligationAccounts {
    pub lending_market: Pubkey,
    pub obligation: Pubkey,
}

/// `remaining_accounts` must contain: the deposit reserves (in deposit order), the borrow
/// reserves (in borrow order), and - only when the obligation has a referrer - exactly one
/// referrer token state per borrow. The program consumes one token state per borrow accruing
/// referral fees (i.e. whose reserve takes protocol fees, when the market's referral fee is on),
/// in borrow order, from the front of that final group; the remaining entries only pad the
/// expected account count. Prefer [`crate::helpers::refresh_obligation`], which builds this list.
pub fn refresh_obligation(
    accounts: RefreshObligationAccounts,
    remaining_accounts: Vec<AccountMeta>,
) -> Instruction {
    let data = discriminators::REFRESH_OBLIGATION.to_vec();

    let mut account_metas = vec![
        readonly(accounts.lending_market),
        writable(accounts.obligation),
    ];
    account_metas.extend(remaining_accounts);

    Instruction {
        program_id: KLEND_PROGRAM_ID,
        accounts: account_metas,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_refresh_preserves_deprecated_positions() {
        let reserve = Pubkey::new_unique();
        let lending_market = Pubkey::new_unique();
        for scope_prices in [None, Some(Pubkey::new_unique())] {
            let ix = refresh_reserve(RefreshReserveAccounts {
                reserve,
                lending_market,
                scope_prices,
            });
            assert_eq!(ix.program_id, KLEND_PROGRAM_ID);
            assert_eq!(ix.data, discriminators::REFRESH_RESERVE);
            assert_eq!(
                ix.accounts,
                vec![
                    writable(reserve),
                    readonly(lending_market),
                    readonly(KLEND_PROGRAM_ID),
                    readonly(KLEND_PROGRAM_ID),
                    readonly(KLEND_PROGRAM_ID),
                    readonly(scope_prices.unwrap_or(KLEND_PROGRAM_ID)),
                ]
            );
        }
    }
}
