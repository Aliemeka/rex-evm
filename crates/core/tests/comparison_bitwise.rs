mod common;

use common::{as_u256, return_top, run};
use primitive_types::U256;

#[test]
fn lt_true() {
    // LT: pops a, b -> a < b. PUSH1 2, PUSH1 1, LT -> 1
    let code = return_top(vec![0x60, 0x02, 0x60, 0x01, 0x10]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn lt_false() {
    // PUSH1 1, PUSH1 2, LT -> 0
    let code = return_top(vec![0x60, 0x01, 0x60, 0x02, 0x10]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn gt_true() {
    // GT: pops a, b -> a > b. PUSH1 1, PUSH1 2, GT -> 1
    let code = return_top(vec![0x60, 0x01, 0x60, 0x02, 0x11]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn eq_true() {
    // PUSH1 5, PUSH1 5, EQ -> 1
    let code = return_top(vec![0x60, 0x05, 0x60, 0x05, 0x14]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn iszero_on_zero() {
    // PUSH1 0, ISZERO -> 1
    let code = return_top(vec![0x60, 0x00, 0x15]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::one());
}

#[test]
fn iszero_on_nonzero() {
    // PUSH1 7, ISZERO -> 0
    let code = return_top(vec![0x60, 0x07, 0x15]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn and_mask() {
    // PUSH1 0x0f, PUSH1 0xf0, AND -> 0
    let code = return_top(vec![0x60, 0x0f, 0x60, 0xf0, 0x16]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn or_combines() {
    // PUSH1 0x0f, PUSH1 0xf0, OR -> 0xff
    let code = return_top(vec![0x60, 0x0f, 0x60, 0xf0, 0x17]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(0xffu64));
}

#[test]
fn xor_same_is_zero() {
    // PUSH1 0xaa, PUSH1 0xaa, XOR -> 0
    let code = return_top(vec![0x60, 0xaa, 0x60, 0xaa, 0x18]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}

#[test]
fn not_flips_bits() {
    // PUSH1 0, NOT -> MAX
    let code = return_top(vec![0x60, 0x00, 0x19]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::MAX);
}

#[test]
fn shl_by_four() {
    // SHL: stack top is shift, below is value. Push value << shift.
    // We need value on top *after* the push sequence to be shift=4, below=1.
    // Push value first (1), then shift (4); at SHL, top=4, below=1.
    let code = return_top(vec![0x60, 0x01, 0x60, 0x04, 0x1b]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(16u64));
}

#[test]
fn shr_by_four() {
    // Push value=0x100 first, then shift=4.  SHR -> 0x10.
    let code = return_top(vec![0x61, 0x01, 0x00, 0x60, 0x04, 0x1c]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::from(0x10u64));
}

#[test]
fn sar_on_negative_sign_extends() {
    // value = -16 (two's complement 0xff..f0), shift = 2. SAR -> -4.
    let mut neg_sixteen = [0xffu8; 32];
    neg_sixteen[31] = 0xf0;
    let mut code = vec![0x7f]; // PUSH32 value
    code.extend_from_slice(&neg_sixteen);
    code.extend_from_slice(&[0x60, 0x02, 0x1d]); // PUSH1 2 (shift), SAR
    let result = run(return_top(code)).unwrap();
    let expected = U256::MAX - U256::from(3u64); // -4
    assert_eq!(as_u256(&result.return_data), expected);
}

#[test]
fn shl_shift_past_256_is_zero() {
    // value = 1, shift = 256 -> 0
    let code = return_top(vec![0x60, 0x01, 0x61, 0x01, 0x00, 0x1b]);
    let result = run(code).unwrap();
    assert_eq!(as_u256(&result.return_data), U256::zero());
}
