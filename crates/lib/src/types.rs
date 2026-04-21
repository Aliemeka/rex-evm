use crate::storage::Storage;
use primitive_types::{H160, U256};

pub type Address = H160;

#[derive(Debug, Clone, Default)]
pub struct Transaction {
    pub from: Address,
    pub to: Option<Address>,
    pub value: U256,
    pub data: Vec<u8>,
    pub gas_limit: u64,
    pub gas_price: u64,
}

#[derive(Debug, Clone, Default)]
pub struct BlockEnv {
    pub number: U256,
    pub timestamp: U256,
    pub difficulty: U256,
    pub base_fee: U256,
    pub gas_limit: U256,
    pub coinbase: Address,
    pub chain_id: U256,
    pub block_hash: U256,
}

#[derive(Debug, Clone, Default)]
pub struct Account {
    pub balance: U256,
    pub nonce: U256,
    pub code: Vec<u8>,
    pub storage: Storage,
}
