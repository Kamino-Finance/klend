use bytemuck::{Pod, Zeroable};
use litesvm::LiteSVM;
use solana_account::Account;
use solana_clock::Clock;
use solana_pubkey::{pubkey, Pubkey};

/// Mainnet Scope program ID, the owner required for the injected account.
pub const SCOPE_PROGRAM_ID: Pubkey = pubkey!("HFn8GnPADiny6XqUoWE8uRPPxb29ikn4yTuPa9MF2fWJ");

/// Number of price entries in a scope `OraclePrices` account
/// (matches `scope::MAX_ENTRIES`).
const MAX_ENTRIES: usize = 512;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct ScopePrice {
    value: u64,
    exp: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct DatedPrice {
    price: ScopePrice,
    last_updated_slot: u64,
    unix_timestamp: u64,
    generic_data: [u8; 24],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OraclePrices {
    oracle_mappings: Pubkey,
    prices: [DatedPrice; MAX_ENTRIES],
}

/// Anchor account discriminator for `scope::OraclePrices`:
/// `sha256("account:OraclePrices")[..8]`.
fn oracle_prices_discriminator() -> [u8; 8] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"account:OraclePrices");
    let hash = h.finalize();
    let mut d = [0u8; 8];
    d.copy_from_slice(&hash[..8]);
    d
}

/// Create a mock scope `OraclePrices` account with a single price written at
/// index zero, and inject it into the SVM. Returns the account's pubkey.
///
/// The price uses eight decimals and the current LiteSVM slot and timestamp.
pub fn create_scope_prices_account(svm: &mut LiteSVM, price: f64) -> Pubkey {
    let key = Pubkey::new_unique();

    let mut prices = OraclePrices {
        oracle_mappings: Pubkey::default(),
        prices: [DatedPrice::default(); MAX_ENTRIES],
    };

    let entry = &mut prices.prices[0];
    entry.price.value = (price * 1e8) as u64;
    entry.price.exp = 8;
    let clock: Clock = svm.get_sysvar::<Clock>();
    entry.last_updated_slot = clock.slot;
    entry.unix_timestamp = u64::try_from(clock.unix_timestamp).unwrap();

    let mut data = Vec::with_capacity(8 + std::mem::size_of::<OraclePrices>());
    data.extend_from_slice(&oracle_prices_discriminator());
    data.extend_from_slice(bytemuck::bytes_of(&prices));

    let account = Account {
        lamports: u32::MAX as u64,
        data,
        owner: SCOPE_PROGRAM_ID,
        executable: false,
        rent_epoch: 0,
    };

    svm.set_account(key, account).unwrap();
    key
}
