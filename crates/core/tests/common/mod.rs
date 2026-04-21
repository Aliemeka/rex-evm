//! Shared helpers for integration tests.
use evm_core::evm::Evm;
use evm_core::frame::ExecutionResult;
use evm_lib::errors::EvmError;
use evm_lib::types::{BlockEnv, Transaction};
use primitive_types::U256;

pub fn run(bytecode: Vec<u8>) -> Result<ExecutionResult, EvmError> {
    run_with(bytecode, U256::zero(), 1_000_000)
}

pub fn run_with(
    bytecode: Vec<u8>,
    value: U256,
    gas_limit: u64,
) -> Result<ExecutionResult, EvmError> {
    let tx = Transaction {
        from: Default::default(),
        to: Some(Default::default()),
        value,
        data: bytecode,
        gas_limit,
        gas_price: 0,
    };
    let mut evm = Evm::new(BlockEnv::default(), tx);
    evm.run()
}

/// Wrap a payload so the top stack value at the time of RETURN becomes the
/// 32-byte big-endian return data. Assumes the payload ends with the desired
/// value on top of the stack and does not itself return/stop.
#[allow(dead_code)] // Just a workaround
pub fn return_top(mut payload: Vec<u8>) -> Vec<u8> {
    // MSTORE top-of-stack at offset 0
    payload.extend_from_slice(&[
        0x60, 0x00, // PUSH1 0   (offset)
        0x52, // MSTORE
        0x60, 0x20, // PUSH1 32  (size)
        0x60, 0x00, // PUSH1 0   (offset)
        0xf3, // RETURN
    ]);
    payload
}

/// Interpret 32-byte big-endian return data as a U256.
#[allow(dead_code)] // Just a workaround
pub fn as_u256(bytes: &[u8]) -> U256 {
    assert_eq!(bytes.len(), 32, "expected 32-byte return data");
    U256::from_big_endian(bytes)
}
