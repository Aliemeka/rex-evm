mod common;

use common::{as_u256, return_top, run};
use evm_lib::errors::EvmError;
use primitive_types::U256;

#[test]
fn push1_value() {
    // PUSH1 0x2a -> 42
    let code = return_top(vec![0x60, 0x2a]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(42u64));
}

#[test]
fn push0_pushes_zero() {
    // PUSH0 -> 0
    let code = return_top(vec![0x5f]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn push32_max_value() {
    let mut code = vec![0x7f];
    code.extend_from_slice(&[0xffu8; 32]);
    let result = run(return_top(code)).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::MAX);
}

#[test]
fn pop_discards_top() {
    // PUSH1 1, PUSH1 2, POP -> top is 1
    let code = return_top(vec![0x60, 0x01, 0x60, 0x02, 0x50]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn dup1_duplicates_top() {
    // PUSH1 7, DUP1, ADD -> 14
    let code = return_top(vec![0x60, 0x07, 0x80, 0x01]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(14u64));
}

#[test]
fn swap1_swaps_top_two() {
    // PUSH1 1, PUSH1 2, SWAP1 -> top is 1, next is 2. SUB -> 1 - 2 wraps
    // Simpler: after SWAP, top == 1, pop it via return_top gives 1
    let code = return_top(vec![0x60, 0x01, 0x60, 0x02, 0x90]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn mstore_mload_roundtrip() {
    // PUSH1 0xaa, PUSH1 0, MSTORE, PUSH1 0, MLOAD
    let code = return_top(vec![0x60, 0xaa, 0x60, 0x00, 0x52, 0x60, 0x00, 0x51]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(0xaau64));
}

#[test]
fn mstore8_stores_single_byte() {
    // PUSH1 0xff, PUSH1 0, MSTORE8, PUSH1 0, MLOAD
    // -> memory[0] = 0xff, bytes 1..32 zero. MLOAD reads word -> 0xff00...00
    let code = return_top(vec![0x60, 0xff, 0x60, 0x00, 0x53, 0x60, 0x00, 0x51]);
    let result = run(code).unwrap();
    let expected = U256::from(0xffu64) << 248;
    assert_eq!(as_u256(&result.return_data), expected);
}

#[test]
fn msize_after_mstore_is_32() {
    // PUSH1 1, PUSH1 0, MSTORE, MSIZE
    let code = return_top(vec![0x60, 0x01, 0x60, 0x00, 0x52, 0x59]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(32u64));
}

#[test]
fn stack_overflow_on_1025th_push() {
    // 1024 × PUSH1 0 fills the stack; the 1025th push exceeds MAX_STACK_SIZE.
    let mut code = Vec::with_capacity(1025 * 2);
    for _ in 0..1025 {
        code.push(0x60); // PUSH1
        code.push(0x00);
    }
    let err = run(code).unwrap_err();
    assert!(matches!(err, EvmError::StackOverflow));
}

#[test]
fn msize_rounds_up_to_word() {
    // Store one byte at offset 33 -> memory grows to 64 bytes (2 words).
    // PUSH1 1, PUSH1 33, MSTORE8, MSIZE
    let code = return_top(vec![0x60, 0x01, 0x60, 0x21, 0x53, 0x59]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(64u64));
}
