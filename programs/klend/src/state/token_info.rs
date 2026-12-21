use std::fmt::Formatter;

use anchor_lang::prelude::*;
use borsh::{BorshDeserialize, BorshSerialize};
#[cfg(feature = "serde")]
use serde;

#[cfg(feature = "serde")]
use super::serde_string;
use crate::utils::{NULL_PUBKEY, TOKEN_INFO_SIZE};

static_assertions::const_assert_eq!(TOKEN_INFO_SIZE, std::mem::size_of::<TokenInfo>());
static_assertions::const_assert_eq!(0, std::mem::size_of::<TokenInfo>() % 8);
#[derive(BorshDeserialize, BorshSerialize, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[zero_copy]
#[repr(C)]
pub struct TokenInfo {

    #[cfg_attr(feature = "serde", serde(with = "serde_name"))]
    pub name: [u8; 32],


    pub heuristic: PriceHeuristic,


    pub max_twap_divergence_bps: u64,

    pub max_age_price_seconds: u64,
    pub max_age_twap_seconds: u64,


    #[cfg_attr(feature = "serde", serde(default))]
    pub scope_configuration: ScopeConfiguration,


    #[cfg_attr(feature = "serde", serde(default))]
    pub padding_1: [u64; 12],

    pub block_price_usage: u8,

    #[cfg_attr(feature = "serde", serde(skip_serializing, default))]
    pub reserved: [u8; 7],

    #[cfg_attr(feature = "serde", serde(skip_serializing, default))]
    pub _padding: [u64; 19],
}

impl std::fmt::Debug for TokenInfo {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let name = std::str::from_utf8(&self.name).unwrap_or("InvalidTokenName");
        f.debug_struct("TokenInfo")
            .field("name", &name)
            .field("heuristic", &self.heuristic)
            .field("max_twap_divergence_bps", &self.max_twap_divergence_bps)
            .field("max_age_price_seconds", &self.max_age_price_seconds)
            .field("max_age_twap_seconds", &self.max_age_twap_seconds)
            .field("scope_configuration", &self.scope_configuration)
            .field("block_price_usage", &self.block_price_usage)
            .finish()
    }
}

impl TokenInfo {
    pub fn is_oracle_config_valid(&self) -> bool {
        self.is_scope_config_valid() && self.is_twap_config_valid()
    }

    pub(crate) fn is_scope_config_valid(&self) -> bool {
        self.scope_configuration.is_enabled()
            && ScopeConfiguration::is_chain_valid(self.scope_configuration.price_chain)
    }

    pub(crate) fn is_twap_config_valid(&self) -> bool {
        !self.is_twap_enabled()
            || (self.max_age_twap_seconds > 0 && self.scope_configuration.has_twap())
    }

    #[inline]
    pub fn is_twap_enabled(&self) -> bool {
        self.max_twap_divergence_bps > 0
    }

    pub fn symbol(&self) -> &str {
        std::str::from_utf8(&self.name)
            .unwrap_or("InvalidTokenName")
            .trim_end_matches('\0')
    }
}

#[derive(BorshDeserialize, BorshSerialize, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[zero_copy]
#[repr(C)]
pub struct PriceHeuristic {

    pub lower: u64,

    pub upper: u64,

    pub exp: u64,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[zero_copy]
#[repr(C)]
pub struct ScopeConfiguration {

    #[cfg_attr(feature = "serde", serde(with = "serde_string", default))]
    pub price_feed: Pubkey,

    #[cfg_attr(feature = "serde", serde(with = "serde_scope_chain"))]
    pub price_chain: [u16; 4],

    #[cfg_attr(feature = "serde", serde(with = "serde_scope_chain"))]
    pub twap_chain: [u16; 4],
}

impl Default for ScopeConfiguration {
    #[inline]
    fn default() -> ScopeConfiguration {
        ScopeConfiguration {
            price_feed: NULL_PUBKEY,
            price_chain: [u16::MAX; 4],
            twap_chain: [u16::MAX; 4],
        }
    }
}

impl ScopeConfiguration {
    pub fn is_enabled(&self) -> bool {
        self.price_feed != Pubkey::default() && self.price_feed != NULL_PUBKEY
    }

    pub fn is_chain_valid(chain: [u16; 4]) -> bool {
        if chain[0] == u16::MAX || chain == [0; 4] {
            return false;
        }
        let mut ended = false;
        for entry in chain {
            if entry == u16::MAX {
                ended = true;
            } else if ended || usize::from(entry) >= scope::MAX_ENTRIES {
                return false;
            }
        }
        true
    }

    pub fn has_twap(&self) -> bool {
        Self::is_chain_valid(self.twap_chain)
    }


    pub fn price_feed(&self) -> Option<Pubkey> {
        if self.is_enabled() {
            Some(self.price_feed)
        } else {
            None
        }
    }
}

#[cfg(feature = "serde")]
mod serde_name {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(name: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = std::str::from_utf8(name)
            .unwrap_or("InvalidTokenName")
            .trim_end_matches('\0');
        serializer.serialize_str(s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 32], D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        let mut name = [0u8; 32];
        let name_bytes = s.as_bytes();
        name[..name_bytes.len()].copy_from_slice(name_bytes);
        Ok(name)
    }
}

#[cfg(feature = "serde")]
mod serde_scope_chain {
    use serde::{ser::SerializeSeq, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(chain: &[u16; 4], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(None)?;
        for element in chain.iter().take_while(|&&e| e != u16::MAX) {
            seq.serialize_element(&element)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u16; 4], D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = Vec::<u16>::deserialize(deserializer)?;
        let mut chain = [u16::MAX; 4];
        for (source, chain_elem) in s.iter().zip(chain.iter_mut()) {
            *chain_elem = *source;
        }
        Ok(chain)
    }
}
