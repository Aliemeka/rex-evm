mod common;

use common::{as_u256, run};
use evm_core::frame::ExecutionStatus;
use evm_lib::errors::EvmError;
use primitive_types::U256;

#[test]
fn stop_halts_cleanly() {
    // PUSH1 1, STOP — execution halts, return data is empty
    let result = run(vec![0x60, 0x01, 0x00]).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
    assert!(result.return_data.is_empty());
}

#[test]
fn end_of_code_is_stop() {
    // No STOP at the end — running off the code is treated as a clean halt
    let result = run(vec![0x60, 0x01]).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
    assert!(result.return_data.is_empty());
}

#[test]
fn return_emits_data() {
    // PUSH1 0xaa, PUSH1 0, MSTORE, PUSH1 32, PUSH1 0, RETURN
    let code = vec![0x60, 0xaa, 0x60, 0x00, 0x52, 0x60, 0x20, 0x60, 0x00, 0xf3];
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
    assert_eq!(as_u256(&result.return_data), U256::from(0xaau64));
}

#[test]
fn revert_is_reported() {
    // PUSH1 0xaa, PUSH1 0, MSTORE, PUSH1 32, PUSH1 0, REVERT
    let code = vec![0x60, 0xaa, 0x60, 0x00, 0x52, 0x60, 0x20, 0x60, 0x00, 0xfd];
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Reverted));
    assert_eq!(as_u256(&result.return_data), U256::from(0xaau64));
    assert!(!result.ok());
}

#[test]
fn revert_with_message_bytes() {
    // PUSH32 <"fail" in the high bytes, zeros after>, PUSH1 0, MSTORE
    // PUSH1 4 (size), PUSH1 0 (offset), REVERT — return the 4 ASCII bytes.
    let mut word = [0u8; 32];
    word[..4].copy_from_slice(b"fail");
    let mut code = vec![0x7f]; // PUSH32
    code.extend_from_slice(&word);
    code.extend_from_slice(&[
        0x60, 0x00, // PUSH1 0 (offset)
        0x52, // MSTORE
        0x60, 0x04, // PUSH1 4 (size)
        0x60, 0x00, // PUSH1 0 (offset)
        0xfd, // REVERT
    ]);
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Reverted));
    assert_eq!(result.return_data, b"fail");
}

#[test]
fn jump_to_valid_dest() {
    // PUSH1 4, JUMP, INVALID(0xfe), JUMPDEST, PUSH1 7, STOP
    // A successful JUMP skips the 0xfe at offset 3.
    let code = vec![0x60, 0x04, 0x56, 0xfe, 0x5b, 0x60, 0x07, 0x00];
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
}

#[test]
fn jump_to_invalid_dest_errors() {
    // PUSH1 3, JUMP, STOP — dest 3 is not a JUMPDEST
    let code = vec![0x60, 0x03, 0x56, 0x00];
    let err = run(code).unwrap_err();
    assert!(matches!(err, EvmError::InvalidJumpDestination(_)));
}

#[test]
fn jumpi_taken() {
    // PUSH1 1 (condition), PUSH1 6 (dest), JUMPI, INVALID, JUMPDEST, STOP
    let code = vec![0x60, 0x01, 0x60, 0x06, 0x57, 0xfe, 0x5b, 0x00];
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
}

#[test]
fn jumpi_to_invalid_dest_when_taken() {
    // PUSH1 1 (condition true), PUSH1 3 (invalid dest — lands on JUMPI's own push),
    // JUMPI -> must error because we actually take the jump.
    let code = vec![0x60, 0x01, 0x60, 0x03, 0x57, 0x00];
    let err = run(code).unwrap_err();
    assert!(matches!(err, EvmError::InvalidJumpDestination(_)));
}

#[test]
fn jumpi_not_taken() {
    // PUSH1 0 (condition), PUSH1 99 (dest — invalid but unreached), JUMPI, STOP
    let code = vec![0x60, 0x00, 0x60, 0x63, 0x57, 0x00];
    let result = run(code).unwrap();
    assert!(matches!(result.status, ExecutionStatus::Success));
}

#[test]
fn invalid_opcode_errors() {
    // 0xfe is the designated INVALID opcode
    let err = run(vec![0xfe]).unwrap_err();
    assert!(matches!(err, EvmError::InvalidOpcode(0xfe)));
}

#[test]
fn unknown_opcode_errors() {
    // 0x0c is unassigned
    let err = run(vec![0x0c]).unwrap_err();
    assert!(matches!(err, EvmError::InvalidOpcode(0x0c)));
}

#[test]
fn push_missing_immediate_data_errors() {
    // PUSH2 with only one follow-up byte — run off the end of code for the immediate
    let err = run(vec![0x61, 0x01]).unwrap_err();
    assert!(matches!(err, EvmError::InvalidByteCode));
}

#[test]
fn stack_underflow_on_pop() {
    // POP on an empty stack
    let err = run(vec![0x50]).unwrap_err();
    assert!(matches!(err, EvmError::StackUnderflow));
}
