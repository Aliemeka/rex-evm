//! End-to-end tests for small programs that exercise several opcodes together.
mod common;

use common::{as_u256, run};
use primitive_types::U256;

#[test]
fn sum_one_through_five_via_loop() {
    // Computes 1+2+3+4+5 = 15 with a countdown loop.
    //   mem[0]  = acc (starts 0)
    //   mem[32] = i   (starts 5)
    // loop:
    //   if i == 0: return mem[0..32]
    //   acc += i
    //   i   -= 1
    //   goto loop
    //
    // Offsets:
    //  0..4   init: mem[32] = 5
    //  5..9   init: mem[0]  = 0
    // 10      JUMPDEST (LOOP)
    // 11..18  load i, test zero, JUMPI to END (37)
    // 19..26  acc += i, store
    // 27..33  i -= 1, store
    // 34..36  JUMP back to LOOP (10)
    // 37      JUMPDEST (END)
    // 38..42  RETURN mem[0..32]
    let code = vec![
        0x60, 0x05, // PUSH1 5
        0x60, 0x20, // PUSH1 32
        0x52, // MSTORE    mem[32] = 5
        0x60, 0x00, // PUSH1 0
        0x60, 0x00, // PUSH1 0
        0x52, // MSTORE    mem[0] = 0
        0x5b, // JUMPDEST (LOOP @ 10)
        0x60, 0x20, // PUSH1 32
        0x51, // MLOAD     -> i
        0x80, // DUP1      -> [i, i]
        0x15, // ISZERO    -> [iszero, i]
        0x60, 0x25, // PUSH1 37 (END)
        0x57, // JUMPI     jump if i==0
        0x60, 0x00, // PUSH1 0
        0x51, // MLOAD     -> [acc, i]
        0x81, // DUP2      -> [i, acc, i]
        0x01, // ADD       -> [acc+i, i]
        0x60, 0x00, // PUSH1 0
        0x52, // MSTORE    mem[0] = acc+i
        0x60, 0x01, // PUSH1 1     -> [1, i]
        0x90, // SWAP1        -> [i, 1]
        0x03, // SUB          -> [i-1]
        0x60, 0x20, // PUSH1 32
        0x52, // MSTORE    mem[32] = i-1
        0x60, 0x0a, // PUSH1 10 (LOOP)
        0x56, // JUMP
        0x5b, // JUMPDEST (END @ 37)
        0x60, 0x20, // PUSH1 32
        0x60, 0x00, // PUSH1 0
        0xf3, // RETURN mem[0..32]
    ];
    let result = run(code).unwrap();
    assert!(result.ok());
    assert_eq!(as_u256(&result.return_data), U256::from(15u64));
}
