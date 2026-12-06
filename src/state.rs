use cosmwasm_std::Addr;
use cw_storage_plus::{Item, Map};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::msg::{Loan, Profile};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, JsonSchema)]
pub struct Config {
    pub admin: Addr,
}

pub const CONFIG: Item<Config> = Item::new("config");

/// Borrower address -> profile.
pub const PROFILES: Map<&Addr, Profile> = Map::new("profiles");

/// All borrower addresses, in registration order.
pub const BORROWER_IDS: Item<Vec<Addr>> = Item::new("borrower_ids");

/// loan id -> Loan.
pub const LOANS: Map<u64, Loan> = Map::new("loans");

/// Next loan id to assign.
pub const LOAN_SEQ: Item<u64> = Item::new("loan_seq");

/// (borrower, lender) -> consent granted. The borrower sets this; only a
/// granted lender (or the borrower) sees the score through GetScore.
pub const CONSENTS: Map<(&Addr, &Addr), bool> = Map::new("consents");

/// The native denom loans are denominated in.
pub const DENOM: &str = "umec";
