mod common;

use common::{run, run_with};
use evm_lib::errors::EvmError;
use primitive_types::U256;

#[test]
fn stop_alone_costs_nothing() {
    // STOP — gas_left == gas_limit
    let result = run(vec![0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000);
}

#[test]
fn push1_costs_verylow() {
    // PUSH1 1, STOP — charge 3 for PUSH1, 0 for STOP
    let result = run(vec![0x60, 0x01, 0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000 - 3);
}

#[test]
fn add_charges_three_pushes_and_add() {
    // PUSH1 1, PUSH1 2, ADD, STOP -> 3+3+3 = 9
    let result = run(vec![0x60, 0x01, 0x60, 0x02, 0x01, 0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000 - 9);
}

#[test]
fn jumpdest_costs_one() {
    // JUMPDEST, STOP -> 1
    let result = run(vec![0x5b, 0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000 - 1);
}

#[test]
fn out_of_gas_on_push() {
    // gas_limit = 2, PUSH1 (costs 3) -> OOG
    let err = run_with(vec![0x60, 0x01], U256::zero(), 2).unwrap_err();
    assert!(matches!(err, EvmError::OutOfGas));
}

#[test]
fn out_of_gas_midway_through_program() {
    // PUSH1 1 (3), PUSH1 2 (3), ADD (3) = 9 needed; give 8
    let err = run_with(vec![0x60, 0x01, 0x60, 0x02, 0x01], U256::zero(), 8).unwrap_err();
    assert!(matches!(err, EvmError::OutOfGas));
}

#[test]
fn exact_gas_succeeds() {
    // Same program, give exactly 9
    let result = run_with(vec![0x60, 0x01, 0x60, 0x02, 0x01], U256::zero(), 9).unwrap();
    assert_eq!(result.gas_left, 0);
}

#[test]
fn exp_costs_exponential() {
    // PUSH1 2, PUSH1 2, EXP, STOP -> 3 + 3 + 10 = 16
    let result = run(vec![0x60, 0x02, 0x60, 0x02, 0x0a, 0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000 - 16);
}

#[test]
fn dup_and_swap_cost_verylow() {
    // PUSH1 1 (3), DUP1 (3), SWAP1 (3), STOP -> 9
    let result = run(vec![0x60, 0x01, 0x80, 0x90, 0x00]).unwrap();
    assert_eq!(result.gas_left, 1_000_000 - 9);
}
