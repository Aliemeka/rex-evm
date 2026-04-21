mod common;

use common::{as_u256, return_top, run};
use primitive_types::U256;

#[test]
fn add_simple() {
    // PUSH1 2, PUSH1 1, ADD  -> 3
    let code = return_top(vec![0x60, 0x02, 0x60, 0x01, 0x01]);
    let result = run(code).unwrap();
    assert!(result.ok());
    assert_eq!(as_u256(&result.return_data), U256::from(3u64));
}

#[test]
fn add_wraps_on_overflow() {
    // PUSH32 MAX, PUSH1 1, ADD  -> 0
    let mut code = vec![0x7f]; // PUSH32
    code.extend_from_slice(&[0xffu8; 32]);
    code.extend_from_slice(&[0x60, 0x01, 0x01]); // PUSH1 1, ADD
    let result = run(return_top(code)).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn sub_operand_order() {
    // SUB pops a then b and pushes a - b. PUSH1 3, PUSH1 10, SUB -> 7
    let code = return_top(vec![0x60, 0x03, 0x60, 0x0a, 0x03]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(7u64));
}

#[test]
fn mul_simple() {
    // PUSH1 6, PUSH1 7, MUL -> 42
    let code = return_top(vec![0x60, 0x06, 0x60, 0x07, 0x02]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(42u64));
}

#[test]
fn div_by_zero_returns_zero() {
    // PUSH1 0, PUSH1 10, DIV -> 0 (EVM semantics, not a trap)
    let code = return_top(vec![0x60, 0x00, 0x60, 0x0a, 0x04]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn mod_simple() {
    // PUSH1 3, PUSH1 10, MOD -> 1
    let code = return_top(vec![0x60, 0x03, 0x60, 0x0a, 0x06]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn addmod_simple() {
    // PUSH1 8, PUSH1 10, PUSH1 10, ADDMOD -> (10+10) % 8 = 4
    let code = return_top(vec![0x60, 0x08, 0x60, 0x0a, 0x60, 0x0a, 0x08]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(4u64));
}

#[test]
fn mulmod_simple() {
    // PUSH1 8, PUSH1 10, PUSH1 10, MULMOD -> (10*10) % 8 = 4
    let code = return_top(vec![0x60, 0x08, 0x60, 0x0a, 0x60, 0x0a, 0x09]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(4u64));
}

#[test]
fn exp_simple() {
    // PUSH1 8, PUSH1 2, EXP -> 2^8 = 256
    let code = return_top(vec![0x60, 0x08, 0x60, 0x02, 0x0a]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(256u64));
}

#[test]
fn mul_wraps_on_overflow() {
    // PUSH32 MAX, PUSH1 2, MUL -> MAX * 2 mod 2^256 = MAX - 1
    let mut code = vec![0x7f];
    code.extend_from_slice(&[0xffu8; 32]);
    code.extend_from_slice(&[0x60, 0x02, 0x02]);
    let result = run(return_top(code)).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::MAX - U256::one());
}

#[test]
fn sub_underflow_wraps() {
    // PUSH1 2, PUSH1 1, SUB -> 1 - 2 = -1 in two's complement = MAX
    let code = return_top(vec![0x60, 0x02, 0x60, 0x01, 0x03]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::MAX);
}

#[test]
fn sdiv_negative_dividend() {
    // -6 / 2 == -3. Encode -6 as PUSH32 of two's complement.
    let mut neg_six = [0xffu8; 32];
    neg_six[31] = 0xfa; // 256 - 6 in last byte; upper bytes all 0xff
    let mut code = vec![0x60, 0x02]; // PUSH1 2  (divisor)
    code.push(0x7f); // PUSH32 (dividend)
    code.extend_from_slice(&neg_six);
    code.push(0x05); // SDIV
    let result = run(return_top(code)).unwrap();
    // -3 in two's complement is MAX - 2
    let expected = U256::MAX - U256::from(2u64);
    assert_eq!(as_u256(&result.return_data), expected);
}
