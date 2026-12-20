# klend-interface

Instruction builders and zero-copy account deserialization for
Kamino Lending (Klend). No `anchor-lang` dependency. Its `Pubkey` and
`Instruction` are the Solana 4 types, which Anchor 1.x and the Solana 3
crates also use (see [Compatibility](#compatibility)).

Reserve price updates use Scope. Refresh builders fill the three deprecated oracle
account positions with program-ID placeholders; the program ignores these positions.
Use this version only with a klend program that ignores these positions. On an earlier
program, a refresh of a reserve that still stores a Pyth or Switchboard key fails with
error 54 or 55.

## Quick start

Add to your `Cargo.toml`:

```toml
[dependencies]
# Without a `tag` (a release tag, `release/v<version>`), `cargo update` moves to every new
# release, breaking ones included.
klend-interface = { git = "https://github.com/Kamino-Finance/klend" }
solana-pubkey = "4"
solana-instruction = "3.5.1"
solana-sdk = "4"
# Needs Rust 1.97.1 (4.4 needs 1.98.1, 4.5 needs 1.99.1).
solana-client = "~4.3"
spl-associated-token-account-interface = "2"
```

## Compatibility

- **Rust:** 1.89 or later for this crate (the Solana 4 client crates need more; see the
  Quick start). `fixed` 1.31 and later need Rust 1.93; on an older Rust, run
  `cargo update -p fixed --precise 1.30.0`.
- **Solana 4 crates** (`solana-pubkey` 4, `solana-address` 2, `solana-instruction` 4):
  the same types as this crate's (it requires `solana-instruction` 3.5.1, which re-exports
  4.x).
- **Solana 3 crates and Anchor 1.x** (either `solana-v3` or `solana-v4`): the same types,
  when the lockfile has `solana-address` 1.1.0 or later (it re-exports 2.x). With 1.0.x in
  the lockfile, run `cargo update -p solana-address@<that version>`.
- **Solana 2.x crates and Anchor 0.x:** not supported; use 0.12 from crates.io:
  `klend-interface = "0.12"`.
- Arguments are serialized with `borsh` 1, byte for byte as with `borsh` 0.10.
- The `solana-account` feature was removed in 0.13.0: `solana-account` 3, 4 and 5 are distinct
  types. To read an account fetched as a `solana_account::Account`, pass its data:
  `ReserveInfo::try_from((address, account.data.as_slice()))`.

## Two-level API

The crate provides two levels of instruction building:

- **Low-level** ([`instructions`]): one function per Klend instruction, returning a single
  [`solana_instruction::Instruction`]. You supply every account address manually.

- **High-level** ([`helpers`]): workflow builders that return `Vec<Instruction>` with required
  `refresh_reserve` / `refresh_obligation` instructions prepended automatically. Uses
  [`ReserveInfo`] and [`ObligationContext`] to auto-derive PDAs.

## Core types

| Type | Purpose |
|------|---------|
| [`ReserveInfo`] | On-chain reserve metadata; built via [`ReserveInfo::from_account_data`]. |
| [`ObligationContext`] | Bundles an obligation with all its reserves; provides `.deposit()`, `.borrow()`, `.repay()`, `.withdraw()`. |
| [`state::Reserve`] | Zero-copy deserialization of the on-chain Reserve account (8616 bytes). |
| [`state::Obligation`] | Zero-copy deserialization of the on-chain Obligation account (3336 bytes). |
| [`state::LendingMarket`] | Zero-copy deserialization of the on-chain LendingMarket account (4656 bytes). |

## Typical flow with `ObligationContext`

```rust,no_run
use klend_interface::{ObligationContext, pda, KLEND_PROGRAM_ID};
use solana_pubkey::Pubkey;
# fn example(rpc: &solana_client::rpc_client::RpcClient, owner: Pubkey) -> Result<(), Box<dyn std::error::Error>> {

let lending_market: Pubkey = "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF".parse()?;
let reserve: Pubkey = "D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59".parse()?;

// 1. Derive the obligation PDA
let (obligation_pubkey, _) = pda::obligation(
    &KLEND_PROGRAM_ID, 0, 0, &owner, &lending_market,
    &Pubkey::default(), &Pubkey::default(),
);

// 2. Fetch the obligation, discover its reserves, fetch them
let obligation_data = rpc.get_account(&obligation_pubkey)?;
let reserve_addrs = ObligationContext::reserve_addresses_for_obligation(&obligation_data.data)?;
let reserve_accounts = rpc.get_multiple_accounts(&reserve_addrs)?;

// 3. Build the context
let reserves: Vec<(Pubkey, &[u8])> = reserve_addrs.iter()
    .zip(reserve_accounts.iter())
    .filter_map(|(addr, acc)| acc.as_ref().map(|a| (*addr, a.data.as_slice())))
    .collect();
let ctx = ObligationContext::from_account_data(obligation_pubkey, &obligation_data.data, &reserves)?;

// 4. Build instructions — refreshes are prepended automatically
let user_ata = spl_associated_token_account_interface::address::get_associated_token_address(&owner, &"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".parse()?);
let ixs = ctx.deposit(owner, &reserve, user_ata, 1_000_000)?;
# Ok(())
# }
```

## Scaled fraction fields (`_sf`)

All on-chain fields ending in `_sf` (e.g. `market_price_sf`, `borrowed_amount_sf`) are
128-bit fixed-point numbers stored as raw `u128` bits. Use [`Fraction`] (`U68F60` from the
`fixed` crate) to interpret them:

```rust
use klend_interface::Fraction;

let raw_sf: u128 = 1_152_921_504_606_846_976; // 1.0 encoded
let value = Fraction::from_bits(raw_sf);
let float_value: f64 = value.to_num();
```

## Examples

The `examples/` directory contains runnable examples matching the
[Kamino developer documentation](https://kamino.com/docs/build/developers/overview):

| Example | Description |
|---------|-------------|
| `deposit_lending` | Deposit liquidity and receive cTokens directly (no obligation). |
| `deposit_borrowing` | Deposit as collateral into an obligation using `ObligationContext`. |
| `borrow` | Borrow liquidity against an obligation. |
| `repay` | Repay borrowed liquidity. |
| `withdraw_obligation` | Withdraw collateral from an obligation and redeem for liquidity. |
| `redeem_ctokens` | Redeem cTokens for the underlying liquidity (no obligation). |
| `flash_loan` | Flash-borrow and repay within a single transaction. |
| `market_data` | Fetch and inspect lending market and reserve data. |
| `user_position` | Read an obligation and display deposit/borrow positions. |
| `cpi_deposit_and_borrow` | CPI from an Anchor program: deposit collateral and borrow (reference only, not runnable). |

Full source for each example is included in the [crate documentation](https://docs.rs/klend-interface)
or in the public [GitHub repository](https://github.com/Kamino-Finance/klend).

## License

Licensed under Business Source License 1.1 with an Additional Use Grant
permitting unmodified use as a dependency. See the LICENSE file for full terms.
