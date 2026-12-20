use solana_instruction::Instruction;
use solana_pubkey::Pubkey;

use super::{
    common::{build_refresh_obligation, build_refresh_reserve},
    info::{ObligationInfo, ReserveInfo},
};
use crate::{util::writable, KLEND_PROGRAM_ID};

/// Build a single `refresh_reserve` instruction.
///
/// Returns: `refresh_reserve`
pub fn refresh_reserve(reserve: &ReserveInfo) -> Instruction {
    build_refresh_reserve(reserve)
}

/// Build a single `refresh_obligation` instruction with all required
/// remaining accounts (deposit reserves, borrow reserves, referrer token
/// states) derived from the obligation info.
///
/// `obligation_reserves` should contain [`ReserveInfo`] for every borrow
/// reserve on the obligation: for a referred obligation, the referrer token
/// states of the borrows accruing referral fees (i.e. whose reserve takes
/// protocol fees) must precede the others, and the reserve infos are what
/// tells them apart. Borrow reserves not found in `obligation_reserves` are
/// assumed to take protocol fees.
///
/// Returns: `refresh_obligation`
pub fn refresh_obligation(
    lending_market: &Pubkey,
    obligation: &ObligationInfo,
    obligation_reserves: &[ReserveInfo],
) -> Instruction {
    build_refresh_obligation(lending_market, obligation, obligation_reserves)
}

/// Build a `refresh_reserves_batch` instruction from a slice of reserve infos.
///
/// The remaining_accounts list is built automatically: for each reserve, the
/// reserve account (writable) is followed by its lending market (readonly).
/// When `skip_price_updates` is false, these are followed by three deprecated
/// positions (program-ID placeholders ignored by the program), then Scope prices (readonly).
/// When `skip_price_updates` is true, no oracle accounts are included.
///
/// Returns: `refresh_reserves_batch`
pub fn refresh_reserves_batch(reserves: &[ReserveInfo], skip_price_updates: bool) -> Instruction {
    let accounts_per_reserve = if skip_price_updates { 2 } else { 6 };
    let mut remaining = Vec::with_capacity(reserves.len() * accounts_per_reserve);
    for r in reserves {
        remaining.push(writable(r.address));
        remaining.push(crate::util::readonly(r.lending_market));
        if !skip_price_updates {
            remaining.push(crate::util::optional_account(
                &KLEND_PROGRAM_ID,
                None,
                false,
            ));
            remaining.push(crate::util::optional_account(
                &KLEND_PROGRAM_ID,
                None,
                false,
            ));
            remaining.push(crate::util::optional_account(
                &KLEND_PROGRAM_ID,
                None,
                false,
            ));
            remaining.push(crate::util::optional_account(
                &KLEND_PROGRAM_ID,
                r.scope_prices,
                false,
            ));
        }
    }
    crate::instructions::refresh::refresh_reserves_batch(skip_price_updates, remaining)
}

/// Build all refresh instructions needed for an obligation: refresh each
/// unique reserve (deposits + borrows), then refresh the obligation itself.
///
/// This is useful for bots that need to bring an entire obligation up-to-date
/// before scanning health or executing liquidations.
///
/// `reserve_infos` is a lookup function that returns `ReserveInfo` for a given
/// reserve address. All deposit and borrow reserves on the obligation must be
/// resolvable through this function.
///
/// Returns: `Ok([refresh_reserve * N, refresh_obligation])`
///
/// # Errors
///
/// Returns an error if any deposit or borrow reserve on the obligation cannot
/// be resolved through `reserve_infos`.
pub fn refresh_all_for_obligation(
    lending_market: &Pubkey,
    obligation: &ObligationInfo,
    reserve_infos: &dyn Fn(&Pubkey) -> Option<ReserveInfo>,
) -> Result<Vec<Instruction>, RefreshError> {
    // Collect unique reserves (deposits + borrows may overlap)
    let mut seen =
        Vec::with_capacity(obligation.deposit_reserves.len() + obligation.borrow_reserves.len());
    let mut infos = Vec::with_capacity(seen.capacity());
    let mut ixs = Vec::new();

    for r in obligation
        .deposit_reserves
        .iter()
        .chain(obligation.borrow_reserves.iter())
    {
        if !seen.contains(r) {
            seen.push(*r);
            let info = reserve_infos(r).ok_or(RefreshError::ReserveNotFound(*r))?;
            ixs.push(build_refresh_reserve(&info));
            infos.push(info);
        }
    }

    ixs.push(build_refresh_obligation(lending_market, obligation, &infos));
    Ok(ixs)
}

/// Error type for refresh operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshError {
    /// A reserve referenced by the obligation could not be resolved.
    ReserveNotFound(Pubkey),
}

impl std::fmt::Display for RefreshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RefreshError::ReserveNotFound(key) => {
                write!(f, "reserve not found: {key}")
            }
        }
    }
}

impl std::error::Error for RefreshError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::readonly;

    #[test]
    fn batch_refresh_accounts_match_price_update_mode() {
        let reserves: Vec<_> = (0..2)
            .map(|_| ReserveInfo {
                address: Pubkey::new_unique(),
                lending_market: Pubkey::new_unique(),
                liquidity_mint: Pubkey::new_unique(),
                liquidity_token_program: crate::TOKEN_PROGRAM_ID,
                scope_prices: Some(Pubkey::new_unique()),
                protocol_take_rate_pct: 10,
            })
            .collect();

        for skip_price_updates in [true, false] {
            let ix = refresh_reserves_batch(&reserves, skip_price_updates);
            let accounts_per_reserve = if skip_price_updates { 2 } else { 6 };
            assert_eq!(ix.accounts.len(), reserves.len() * accounts_per_reserve);
            for (accounts, reserve) in ix
                .accounts
                .chunks_exact(accounts_per_reserve)
                .zip(&reserves)
            {
                let mut expected =
                    vec![writable(reserve.address), readonly(reserve.lending_market)];
                if !skip_price_updates {
                    expected.extend([
                        readonly(KLEND_PROGRAM_ID),
                        readonly(KLEND_PROGRAM_ID),
                        readonly(KLEND_PROGRAM_ID),
                        readonly(reserve.scope_prices.unwrap()),
                    ]);
                }
                assert_eq!(accounts, expected);
            }
        }
    }
}
