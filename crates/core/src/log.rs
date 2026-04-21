use evm_lib::types::Address;
use primitive_types::U256;

#[derive(Debug, Clone)]
pub struct Log {
    pub address: Address,
    pub topics: Vec<U256>,
    pub data: Vec<u8>,
}
