use anchor_lang::prelude::*;

use crate::{
    state::{Reserve, ScopeEntryPrice, ScopeReading},
    utils::MAX_PRICE_DECIMALS_U256,
};

const FEED_BITS: u32 = 24;
const INDEX_BITS: u32 = 10;
const MAX_EXP: u32 = 63;
static_assertions::const_assert_eq!(u64::BITS, FEED_BITS + 4 * INDEX_BITS);
static_assertions::const_assert!(::scope::MAX_ENTRIES <= 1 << INDEX_BITS);
static_assertions::const_assert!(MAX_PRICE_DECIMALS_U256 < MAX_EXP);



#[derive(Debug, Default, PartialEq, Eq)]
#[zero_copy]
#[repr(C)]
pub struct SavedScopePrices {


    pub feed_and_indexes: u64,


    pub prices: [u32; 4],
}

impl SavedScopePrices {
    pub fn new(reserve: &Reserve) -> Self {
        let mut saved = Self::default();
        if reserve.last_update.get_price_status().is_empty() {
            return saved;
        }
        for ((i, saved_price), reading) in
            (0..).zip(&mut saved.prices).zip(reserve.scope_readings())
        {
            saved.feed_and_indexes |= pack_feed(&reading.entry.feed);
            saved.feed_and_indexes |= pack_index(reading.entry.index) << index_offset(i);
            *saved_price = pack_price(&reading.price);
        }
        saved
    }


    pub fn is_coherent_with(&self, reading: &ScopeReading) -> bool {
        if self.feed_and_indexes % (1 << FEED_BITS) != pack_feed(&reading.entry.feed) {
            return true;
        }
        let index = pack_index(reading.entry.index);
        let price = pack_price(&reading.price);
        (0..).zip(self.prices).all(|(i, saved_price)| {
            let saved_index = (self.feed_and_indexes >> index_offset(i)) % (1 << INDEX_BITS);
            saved_price == 0 || saved_index != index || saved_price == price
        })
    }
}

fn index_offset(i: u32) -> u32 {
    FEED_BITS + i * INDEX_BITS
}

fn pack_feed(feed: &Pubkey) -> u64 {
    let [a, b, c, ..] = feed.to_bytes();
    u64::from(u32::from_be_bytes([0, a, b, c]))
}

fn pack_index(index: u16) -> u64 {
    u64::from(index) % (1 << INDEX_BITS)
}






fn pack_price(price: &ScopeEntryPrice) -> u32 {
    let dropped_bits = (u64::BITS - price.value.leading_zeros()).saturating_sub(21);
    let value = (dropped_bits << 20) + (price.value >> dropped_bits) as u32;
    (price.exp.min(u64::from(MAX_EXP)) as u32) << 26 | value
}

