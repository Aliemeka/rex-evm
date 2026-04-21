use std::collections::HashMap;

use crate::frame::{CallFrame, ExecutionResult, ExecutionStatus::*, HaltReason, SubCallParams};
use crate::helpers::{
    compute_create_address, compute_create2_address, compute_valid_jumpdests, exp_mod_256,
    hash_code, is_negative, read_calldata, sdiv, sign_extend, smod, u256_to_address,
};
use crate::log::Log;
use crate::memory::Memory;
use crate::opcodes::Opcodes;
use crate::stack::Stack;
use crate::substate::Substate;
use evm_lib::{errors::EvmError, types::*};
use primitive_types::{U256, U512};

const MAX_CALL_DEPTH: u16 = 1024;

/// The EVM execution context.
#[derive(Debug, Clone, Default)]
pub struct Evm {
    /// The world state, mapping addresses to accounts.
    pub world_state: HashMap<Address, Account>,
    /// The block environment.
    pub block_env: BlockEnv,
    /// The transaction being executed
    pub transaction: Transaction,
    /// The accrued substate for the current transaction (logs, self-destructs, refunds, etc).
    pub substate: Substate,
    /// When true, print a per-opcode execution trace to stdout.
    pub trace: bool,
}

impl Evm {
    pub fn new(block_env: BlockEnv, transaction: Transaction) -> Self {
        Evm {
            world_state: HashMap::new(),
            block_env,
            transaction,
            substate: Substate::new(),
            trace: false,
        }
    }

    /// Entrypoint: builds the top-level frame from `self.transaction` and executes it.
    pub fn run(&mut self) -> Result<ExecutionResult, EvmError> {
        let callee = self.transaction.to.unwrap_or_default();
        let code = self.transaction.data.clone();
        let calldata = self.transaction.data.clone();
        let valid_jumpdests = compute_valid_jumpdests(&code);

        let mut frame = CallFrame {
            caller: self.transaction.from,
            callee,
            code_address: callee,
            code,
            calldata,
            value: self.transaction.value,
            is_static: false,
            depth: 0,
            gas_remaining: self.transaction.gas_limit,
            stack: Stack::new(),
            memory: Memory::new(),
            pc: 0,
            return_data: Vec::new(),
            valid_jumpdests,
        };

        self.execute_frame(&mut frame)
    }

    /// The dispatch loop. Called recursively for CALL / CREATE.
    pub fn execute_frame(&mut self, frame: &mut CallFrame) -> Result<ExecutionResult, EvmError> {
        use Opcodes::*;
        while frame.pc < frame.code.len() {
            let opcode_u8 = frame.code[frame.pc];
            let opcode =
                Opcodes::try_from(opcode_u8).map_err(|_| EvmError::InvalidOpcode(opcode_u8))?;

            // Display trace info before executing the opcode, so that we can show the state at the point of failure if an error occurs.
            if self.trace {
                println!(
                    "pc={:04} gas={:<10} depth={} stack={:<2} op={:?}",
                    frame.pc,
                    frame.gas_remaining,
                    frame.depth,
                    frame.stack.data.len(),
                    opcode
                );
            }
            frame.gas_remaining = frame
                .gas_remaining
                .checked_sub(opcode.estimated_gas_cost())
                .ok_or(EvmError::OutOfGas)?;
            match opcode {
                // Stop
                STOP => {
                    return Ok(ExecutionResult {
                        status: Success,
                        halt_reason: HaltReason::Stop,
                        return_data: Vec::new(),
                        gas_left: frame.gas_remaining,
                        final_stack: frame.stack.data.clone(),
                        created_address: None,
                    });
                }

                // Arithmetic operations
                ADD | MUL | SUB | DIV | SDIV | MOD | SMOD => {
                    let (a, b) = (frame.stack.pop()?, frame.stack.pop()?);
                    let result = match opcode {
                        ADD => a.overflowing_add(b).0,
                        MUL => a.overflowing_mul(b).0,
                        SUB => a.overflowing_sub(b).0,
                        DIV => {
                            if b.is_zero() {
                                U256::zero()
                            } else {
                                a / b
                            }
                        }
                        SDIV => sdiv(a, b),
                        MOD => {
                            if b.is_zero() {
                                U256::zero()
                            } else {
                                a % b
                            }
                        }
                        SMOD => smod(a, b),
                        _ => unreachable!(),
                    };
                    frame.stack.push(result)?;
                }
                ADDMOD => {
                    let (a, b, n) = (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                    frame.stack.push(if n.is_zero() {
                        U256::zero()
                    } else {
                        let sum = U512::from(a) + U512::from(b);
                        U256::try_from(sum % U512::from(n)).unwrap()
                    })?;
                }
                MULMOD => {
                    let (a, b, n) = (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                    frame.stack.push(if n.is_zero() {
                        U256::zero()
                    } else {
                        let prod = U512::from(a) * U512::from(b);
                        U256::try_from(prod % U512::from(n)).unwrap()
                    })?;
                }
                EXP => {
                    let (base, exp) = (frame.stack.pop()?, frame.stack.pop()?);
                    frame.stack.push(exp_mod_256(base, exp))?;
                }
                SIGNEXTEND => {
                    let (b, x) = (frame.stack.pop()?, frame.stack.pop()?);
                    frame.stack.push(sign_extend(b, x))?;
                }

                // Comparison operations
                LT | GT | EQ => {
                    let (a, b) = (frame.stack.pop()?, frame.stack.pop()?);
                    let result = match opcode {
                        LT => a < b,
                        GT => a > b,
                        EQ => a == b,
                        _ => unreachable!(),
                    };
                    frame
                        .stack
                        .push(if result { U256::one() } else { U256::zero() })?;
                }
                SLT | SGT => {
                    let (a, b) = (frame.stack.pop()?, frame.stack.pop()?);
                    let a_neg = is_negative(a);
                    let b_neg = is_negative(b);
                    let result = match opcode {
                        SLT => a_neg > b_neg || (a_neg == b_neg && a < b),
                        SGT => a_neg < b_neg || (a_neg == b_neg && a > b),
                        _ => unreachable!(),
                    };
                    frame
                        .stack
                        .push(if result { U256::one() } else { U256::zero() })?;
                }
                ISZERO => {
                    let a = frame.stack.pop()?;
                    frame.stack.push(if a.is_zero() {
                        U256::one()
                    } else {
                        U256::zero()
                    })?;
                }

                // Bitwise logic operations
                AND | OR | XOR => {
                    let (a, b) = (frame.stack.pop()?, frame.stack.pop()?);
                    let result = match opcode {
                        AND => a & b,
                        OR => a | b,
                        XOR => a ^ b,
                        _ => unreachable!(),
                    };
                    frame.stack.push(result)?;
                }
                NOT => {
                    let a = frame.stack.pop()?;
                    frame.stack.push(!a)?;
                }
                BYTE => {
                    let (i, x) = (frame.stack.pop()?, frame.stack.pop()?);
                    let byte = if i < U256::from(32u8) {
                        (x >> ((31 - i.low_u32() as usize) * 8)) & U256::from(0xFFu8)
                    } else {
                        U256::zero()
                    };
                    frame.stack.push(byte)?;
                }
                SHL | SHR | SAR => {
                    let (shift, value) = (frame.stack.pop()?, frame.stack.pop()?);
                    let result = match opcode {
                        SHL => {
                            if shift >= U256::from(256u64) {
                                U256::zero()
                            } else {
                                value << shift
                            }
                        }
                        SHR => {
                            if shift >= U256::from(256u64) {
                                U256::zero()
                            } else {
                                value >> shift
                            }
                        }
                        SAR => {
                            let s = shift.low_u32() as usize;
                            if is_negative(value) {
                                if shift >= U256::from(256u64) {
                                    U256::MAX
                                } else {
                                    let shifted = value >> shift;
                                    let mask = (U256::one() << (256 - s)) - U256::one();
                                    shifted | !mask
                                }
                            } else if shift >= U256::from(256u64) {
                                U256::zero()
                            } else {
                                value >> shift
                            }
                        }
                        _ => unreachable!(),
                    };
                    frame.stack.push(result)?;
                }

                // Hashing
                KECCAK256 => {
                    let offset = frame.stack.pop()?;
                    let size = frame.stack.pop()?;
                    let n = size.low_u32() as usize;
                    let data = frame.memory.read_bytes(offset.low_u32() as usize, n);
                    let hash = hash_code(&data);
                    frame.stack.push(U256::from_big_endian(&hash))?;
                }

                POP => {
                    frame.stack.pop()?;
                }
                MLOAD => {
                    let offset = frame.stack.pop()?;
                    let word = frame.memory.read_word(offset.low_u32() as usize);
                    frame.stack.push(word)?;
                }
                MSTORE => {
                    let offset = frame.stack.pop()?;
                    let word = frame.stack.pop()?;
                    frame.memory.store_word(offset.low_u32() as usize, word);
                }
                MSTORE8 => {
                    let offset = frame.stack.pop()?;
                    let value = frame.stack.pop()?;
                    frame
                        .memory
                        .store_byte(offset.low_u32() as usize, value.low_u32() as u8);
                }
                MSIZE => {
                    frame.stack.push(U256::from(frame.memory.size()))?;
                }
                MCOPY => {
                    let dest_offset = frame.stack.pop()?;
                    let src_offset = frame.stack.pop()?;
                    let size = frame.stack.pop()?;
                    let n = size.low_u32() as usize;
                    if n > 0 {
                        let src = src_offset.low_u32() as usize;
                        let dst = dest_offset.low_u32() as usize;
                        frame.memory.expand_if_needed(src, n);
                        let bytes = frame.memory.read_bytes(src, n);
                        frame.memory.store_bytes(dst, &bytes);
                    }
                }
                PUSH0 | PUSH1 | PUSH2 | PUSH3 | PUSH4 | PUSH5 | PUSH6 | PUSH7 | PUSH8 | PUSH9
                | PUSH10 | PUSH11 | PUSH12 | PUSH13 | PUSH14 | PUSH15 | PUSH16 | PUSH17
                | PUSH18 | PUSH19 | PUSH20 | PUSH21 | PUSH22 | PUSH23 | PUSH24 | PUSH25
                | PUSH26 | PUSH27 | PUSH28 | PUSH29 | PUSH30 | PUSH31 | PUSH32 => {
                    let num_bytes = (opcode_u8 - 0x5F) as usize;
                    if num_bytes == 0 {
                        frame.stack.push(U256::zero())?;
                    } else {
                        let start = frame.pc + 1;
                        let bytes = frame
                            .code
                            .get(start..start + num_bytes)
                            .ok_or(EvmError::InvalidByteCode)?;
                        frame.stack.push(U256::from_big_endian(bytes))?;
                        frame.pc += num_bytes;
                    }
                }

                DUP1 | DUP2 | DUP3 | DUP4 | DUP5 | DUP6 | DUP7 | DUP8 | DUP9 | DUP10 | DUP11
                | DUP12 | DUP13 | DUP14 | DUP15 | DUP16 => {
                    let depth = (opcode_u8 - 0x80) as usize;
                    let value = frame.stack.peek_at(depth)?;
                    frame.stack.push(value)?;
                }

                SWAP1 | SWAP2 | SWAP3 | SWAP4 | SWAP5 | SWAP6 | SWAP7 | SWAP8 | SWAP9 | SWAP10
                | SWAP11 | SWAP12 | SWAP13 | SWAP14 | SWAP15 | SWAP16 => {
                    let depth = (opcode_u8 - 0x8F) as usize;
                    frame.stack.swap(depth)?;
                }

                // Logging
                LOG0 | LOG1 | LOG2 | LOG3 | LOG4 => {
                    if frame.is_static {
                        return Err(EvmError::ExecutionError(
                            "Static code violation".to_string(),
                        ));
                    }
                    let num_topics = (opcode_u8 - 0xA0) as usize;
                    let offset = frame.stack.pop()?;
                    let size = frame.stack.pop()?;
                    let n = size.low_u32() as usize;
                    let data = frame.memory.read_bytes(offset.low_u32() as usize, n);
                    let mut topics = Vec::with_capacity(num_topics);
                    for _ in 0..num_topics {
                        topics.push(frame.stack.pop()?);
                    }
                    self.substate.logs.push(Log {
                        address: frame.callee,
                        topics,
                        data,
                    });
                }

                SLOAD => {
                    let key = frame.stack.pop()?;
                    let value = self
                        .world_state
                        .get(&frame.callee)
                        .map(|a| a.storage.read(&key))
                        .unwrap_or_default();
                    frame.stack.push(value)?;
                }
                SSTORE => {
                    if frame.is_static {
                        return Err(EvmError::ExecutionError(
                            "Static code violation".to_string(),
                        ));
                    }
                    let key = frame.stack.pop()?;
                    let value = frame.stack.pop()?;
                    let account = self.world_state.entry(frame.callee).or_default();
                    account.storage.write(key, value);
                }

                // Calldata
                CALLDATALOAD => {
                    let offset = frame.stack.pop()?;
                    let bytes = read_calldata(&frame.calldata, offset, 32);
                    frame.stack.push(U256::from_big_endian(&bytes))?;
                }
                CALLDATASIZE => {
                    frame.stack.push(U256::from(frame.calldata.len() as u64))?;
                }
                CALLDATACOPY => {
                    let (dest_offset, src_offset, size) =
                        (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                    let n = size.low_u32() as usize;
                    if n > 0 {
                        let bytes = read_calldata(&frame.calldata, src_offset, n);
                        frame
                            .memory
                            .store_bytes(dest_offset.low_u32() as usize, &bytes);
                    }
                }

                // Code
                CODESIZE => {
                    frame.stack.push(U256::from(frame.code.len() as u64))?;
                }
                CODECOPY => {
                    let (dest_offset, src_offset, size) =
                        (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                    let n = size.low_u32() as usize;
                    if n > 0 {
                        let src = src_offset.low_u32() as usize;
                        let dst = dest_offset.low_u32() as usize;
                        let mut out = vec![0u8; n];
                        if src < frame.code.len() {
                            let end = src.saturating_add(n).min(frame.code.len());
                            out[..end - src].copy_from_slice(&frame.code[src..end]);
                        }
                        frame.memory.store_bytes(dst, &out);
                    }
                }
                EXTCODESIZE | EXTCODECOPY => {
                    let addr = u256_to_address(frame.stack.pop()?);
                    let code: Vec<u8> = self
                        .world_state
                        .get(&addr)
                        .map(|a| a.code.clone())
                        .unwrap_or_default();
                    if opcode == EXTCODESIZE {
                        frame.stack.push(U256::from(code.len() as u64))?;
                    } else {
                        let (dest_offset, src_offset, size) =
                            (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                        let n = size.low_u32() as usize;
                        if n > 0 {
                            let src = src_offset.low_u32() as usize;
                            let dst = dest_offset.low_u32() as usize;
                            let mut out = vec![0u8; n];
                            if src < code.len() {
                                let end = src.saturating_add(n).min(code.len());
                                out[..end - src].copy_from_slice(&code[src..end]);
                            }
                            frame.memory.store_bytes(dst, &out);
                        }
                    }
                }
                EXTCODEHASH => {
                    let addr = u256_to_address(frame.stack.pop()?);
                    let code_hash = self
                        .world_state
                        .get(&addr)
                        .map(|a| hash_code(&a.code))
                        .unwrap_or([0u8; 32]);
                    frame.stack.push(U256::from_big_endian(&code_hash))?;
                }

                // Return data from last child call
                RETURNDATASIZE => {
                    frame
                        .stack
                        .push(U256::from(frame.return_data.len() as u64))?;
                }
                RETURNDATACOPY => {
                    let (dest_offset, src_offset, size) =
                        (frame.stack.pop()?, frame.stack.pop()?, frame.stack.pop()?);
                    let n = size.low_u32() as usize;
                    if n > 0 {
                        let src = src_offset.low_u32() as usize;
                        let data_slice = frame
                            .return_data
                            .get(src..src + n)
                            .ok_or(EvmError::InvalidByteCode)?;
                        frame
                            .memory
                            .store_bytes(dest_offset.low_u32() as usize, data_slice);
                    }
                }

                // Jumps
                JUMP => {
                    let dest = frame.stack.pop()?.low_u64() as usize;
                    if !frame.valid_jumpdests.contains(&dest) {
                        return Err(EvmError::InvalidJumpDestination(dest as u64));
                    }
                    frame.pc = dest;
                    continue;
                }
                JUMPI => {
                    let dest = frame.stack.pop()?;
                    let condition = frame.stack.pop()?;
                    if condition.is_zero() {
                        frame.pc += 1;
                        continue;
                    }
                    let dest = dest.low_u64() as usize;
                    if !frame.valid_jumpdests.contains(&dest) {
                        return Err(EvmError::InvalidJumpDestination(dest as u64));
                    }
                    frame.pc = dest;
                    continue;
                }
                JUMPDEST => {}
                PC => {
                    frame.stack.push(U256::from(frame.pc as u64))?;
                }

                // Transaction context
                ADDRESS => {
                    frame
                        .stack
                        .push(U256::from_big_endian(frame.callee.as_bytes()))?;
                }
                BALANCE => {
                    let addr = u256_to_address(frame.stack.pop()?);
                    let balance = self
                        .world_state
                        .get(&addr)
                        .map(|a| a.balance)
                        .unwrap_or_default();
                    frame.stack.push(balance)?;
                }
                ORIGIN => {
                    let origin = self.transaction.from;
                    frame.stack.push(U256::from_big_endian(origin.as_bytes()))?;
                }
                CALLER => {
                    frame
                        .stack
                        .push(U256::from_big_endian(frame.caller.as_bytes()))?;
                }
                CALLVALUE => {
                    frame.stack.push(frame.value)?;
                }
                GASPRICE => {
                    frame.stack.push(U256::from(self.transaction.gas_price))?;
                }
                GAS => {
                    frame.stack.push(U256::from(frame.gas_remaining))?;
                }
                BLOCKHASH => {
                    let block_number = frame.stack.pop()?;
                    let block_hash = if block_number < self.block_env.number
                        && block_number >= self.block_env.number - U256::from(256u64)
                    {
                        let mut hash_bytes = [0u8; 32];
                        block_number.to_big_endian(&mut hash_bytes);
                        hash_bytes
                    } else {
                        [0u8; 32]
                    };
                    frame.stack.push(U256::from_big_endian(&block_hash))?;
                }
                COINBASE => {
                    let coinbase = self.block_env.coinbase;
                    frame
                        .stack
                        .push(U256::from_big_endian(coinbase.as_bytes()))?;
                }
                TIMESTAMP => {
                    frame.stack.push(self.block_env.timestamp)?;
                }
                NUMBER => {
                    frame.stack.push(self.block_env.number)?;
                }
                GASLIMIT => {
                    frame.stack.push(self.block_env.gas_limit)?;
                }
                CHAINID => {
                    frame.stack.push(self.block_env.chain_id)?;
                }
                SELFBALANCE => {
                    let balance = self
                        .world_state
                        .get(&frame.callee)
                        .map(|a| a.balance)
                        .unwrap_or_default();
                    frame.stack.push(balance)?;
                }
                BASEFEE => {
                    frame.stack.push(self.block_env.base_fee)?;
                }

                // Calls
                CALL => {
                    let gas = frame.stack.pop()?.low_u64();
                    let to = u256_to_address(frame.stack.pop()?);
                    let value = frame.stack.pop()?;
                    let args_offset = frame.stack.pop()?.low_u32() as usize;
                    let args_size = frame.stack.pop()?.low_u32() as usize;
                    let ret_offset = frame.stack.pop()?.low_u32() as usize;
                    let ret_size = frame.stack.pop()?.low_u32() as usize;

                    if frame.is_static && !value.is_zero() {
                        return Err(EvmError::ExecutionError(
                            "Static code violation: CALL with value".to_string(),
                        ));
                    }

                    let args = frame.memory.read_bytes(args_offset, args_size);
                    let code = self
                        .world_state
                        .get(&to)
                        .map(|a| a.code.clone())
                        .unwrap_or_default();

                    let result = self.run_sub_call(SubCallParams {
                        caller: frame.callee,
                        callee: to,
                        code_address: to,
                        code,
                        calldata: args,
                        value,
                        is_static: frame.is_static,
                        depth: frame.depth + 1,
                        gas,
                        transfer_value: true,
                    })?;
                    frame
                        .memory
                        .write_return_bytes(ret_offset, ret_size, &result.return_data);
                    let ok = result.ok();
                    frame.return_data = result.return_data;
                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    frame
                        .stack
                        .push(if ok { U256::one() } else { U256::zero() })?;
                }
                CALLCODE => {
                    let gas = frame.stack.pop()?.low_u64();
                    let to = u256_to_address(frame.stack.pop()?);
                    let value = frame.stack.pop()?;
                    let args_offset = frame.stack.pop()?.low_u32() as usize;
                    let args_size = frame.stack.pop()?.low_u32() as usize;
                    let ret_offset = frame.stack.pop()?.low_u32() as usize;
                    let ret_size = frame.stack.pop()?.low_u32() as usize;

                    let args = frame.memory.read_bytes(args_offset, args_size);
                    let code = self
                        .world_state
                        .get(&to)
                        .map(|a| a.code.clone())
                        .unwrap_or_default();

                    let result = self.run_sub_call(SubCallParams {
                        caller: frame.callee,
                        callee: frame.callee,
                        code_address: to,
                        code,
                        calldata: args,
                        value,
                        is_static: frame.is_static,
                        depth: frame.depth + 1,
                        gas,
                        transfer_value: false,
                    })?;

                    frame
                        .memory
                        .write_return_bytes(ret_offset, ret_size, &result.return_data);
                    let ok = result.ok();
                    frame.return_data = result.return_data;
                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    frame
                        .stack
                        .push(if ok { U256::one() } else { U256::zero() })?;
                }
                DELEGATECALL => {
                    let gas = frame.stack.pop()?.low_u64();
                    let to = u256_to_address(frame.stack.pop()?);
                    let args_offset = frame.stack.pop()?.low_u32() as usize;
                    let args_size = frame.stack.pop()?.low_u32() as usize;
                    let ret_offset = frame.stack.pop()?.low_u32() as usize;
                    let ret_size = frame.stack.pop()?.low_u32() as usize;

                    let args = frame.memory.read_bytes(args_offset, args_size);
                    let code = self
                        .world_state
                        .get(&to)
                        .map(|a| a.code.clone())
                        .unwrap_or_default();

                    let result = self.run_sub_call(SubCallParams {
                        caller: frame.caller,
                        callee: frame.callee,
                        code_address: to,
                        code,
                        calldata: args,
                        value: frame.value,
                        is_static: frame.is_static,
                        depth: frame.depth + 1,
                        gas,
                        transfer_value: false,
                    })?;

                    frame
                        .memory
                        .write_return_bytes(ret_offset, ret_size, &result.return_data);
                    let ok = result.ok();
                    frame.return_data = result.return_data;
                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    frame
                        .stack
                        .push(if ok { U256::one() } else { U256::zero() })?;
                }
                STATICCALL => {
                    let gas = frame.stack.pop()?.low_u64();
                    let to = u256_to_address(frame.stack.pop()?);
                    let args_offset = frame.stack.pop()?.low_u32() as usize;
                    let args_size = frame.stack.pop()?.low_u32() as usize;
                    let ret_offset = frame.stack.pop()?.low_u32() as usize;
                    let ret_size = frame.stack.pop()?.low_u32() as usize;

                    let args = frame.memory.read_bytes(args_offset, args_size);
                    let code = self
                        .world_state
                        .get(&to)
                        .map(|a| a.code.clone())
                        .unwrap_or_default();

                    let result = self.run_sub_call(SubCallParams {
                        caller: frame.callee,
                        callee: to,
                        code_address: to,
                        code,
                        calldata: args,
                        value: U256::zero(),
                        is_static: true,
                        depth: frame.depth + 1,
                        gas,
                        transfer_value: false,
                    })?;

                    frame
                        .memory
                        .write_return_bytes(ret_offset, ret_size, &result.return_data);
                    let ok = result.ok();
                    frame.return_data = result.return_data;
                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    frame
                        .stack
                        .push(if ok { U256::one() } else { U256::zero() })?;
                }

                // Contract creation
                CREATE => {
                    if frame.is_static {
                        return Err(EvmError::ExecutionError(
                            "Static code violation: CREATE".to_string(),
                        ));
                    }
                    let value = frame.stack.pop()?;
                    let offset = frame.stack.pop()?.low_u32() as usize;
                    let size = frame.stack.pop()?.low_u32() as usize;
                    let init_code = frame.memory.read_bytes(offset, size);

                    let nonce = self
                        .world_state
                        .get(&frame.callee)
                        .map(|a| a.nonce)
                        .unwrap_or_default();
                    let new_addr = compute_create_address(frame.callee, nonce);

                    let result = self.run_create(frame, new_addr, init_code, value)?;
                    let ok = result.ok();
                    frame.return_data = match result.status {
                        Reverted => result.return_data,
                        _ => Vec::new(),
                    };

                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    let pushed = if ok {
                        U256::from_big_endian(new_addr.as_bytes())
                    } else {
                        U256::zero()
                    };
                    frame.stack.push(pushed)?;
                }
                CREATE2 => {
                    if frame.is_static {
                        return Err(EvmError::ExecutionError(
                            "Static code violation: CREATE2".to_string(),
                        ));
                    }
                    let value = frame.stack.pop()?;
                    let offset = frame.stack.pop()?.low_u32() as usize;
                    let size = frame.stack.pop()?.low_u32() as usize;
                    let salt = frame.stack.pop()?;
                    let init_code = frame.memory.read_bytes(offset, size);

                    let new_addr = compute_create2_address(frame.callee, salt, &init_code);

                    let result = self.run_create(frame, new_addr, init_code, value)?;
                    let ok = result.ok();

                    frame.return_data = match result.status {
                        Reverted => result.return_data,
                        _ => Vec::new(),
                    };

                    frame.gas_remaining = frame.gas_remaining.saturating_add(result.gas_left);
                    let pushed = if ok {
                        U256::from_big_endian(new_addr.as_bytes())
                    } else {
                        U256::zero()
                    };
                    frame.stack.push(pushed)?;
                }

                // Halting
                RETURN => {
                    let offset = frame.stack.pop()?.low_u32() as usize;
                    let size = frame.stack.pop()?.low_u32() as usize;
                    let data = frame.memory.read_bytes(offset, size);
                    return Ok(ExecutionResult {
                        status: Success,
                        halt_reason: HaltReason::Return,
                        return_data: data,
                        gas_left: frame.gas_remaining,
                        final_stack: frame.stack.data.clone(),
                        created_address: None,
                    });
                }
                REVERT => {
                    let offset = frame.stack.pop()?.low_u32() as usize;
                    let size = frame.stack.pop()?.low_u32() as usize;
                    let data = frame.memory.read_bytes(offset, size);
                    return Ok(ExecutionResult {
                        status: Reverted,
                        halt_reason: HaltReason::Revert,
                        return_data: data,
                        gas_left: frame.gas_remaining,
                        final_stack: frame.stack.data.clone(),
                        created_address: None,
                    });
                }
                INVALID => {
                    return Err(EvmError::InvalidOpcode(opcode_u8));
                }

                SELFDESTRUCT => {
                    if frame.is_static {
                        return Err(EvmError::ExecutionError(
                            "Static code violation".to_string(),
                        ));
                    }
                    let beneficiary = u256_to_address(frame.stack.pop()?);
                    let balance = self
                        .world_state
                        .get(&frame.callee)
                        .map(|a| a.balance)
                        .unwrap_or_default();
                    let ben = self.world_state.entry(beneficiary).or_default();
                    ben.balance = ben.balance.saturating_add(balance);
                    if let Some(acc) = self.world_state.get_mut(&frame.callee) {
                        acc.balance = U256::zero();
                    }
                    self.substate.selfdestruct_set.insert(frame.callee);
                    return Ok(ExecutionResult {
                        status: Success,
                        halt_reason: HaltReason::SelfDestruct,
                        return_data: Vec::new(),
                        gas_left: frame.gas_remaining,
                        final_stack: frame.stack.data.clone(),
                        created_address: None,
                    });
                }

                _ => return Err(EvmError::InvalidOpcode(opcode_u8)),
            }

            frame.pc += 1;
        }

        // Ran off the end of code — treat as STOP.
        Ok(ExecutionResult {
            status: Success,
            halt_reason: HaltReason::Stop,
            return_data: Vec::new(),
            gas_left: frame.gas_remaining,
            final_stack: frame.stack.data.clone(),
            created_address: None,
        })
    }

    /// Build a child frame, snapshot host state, run it, restore on revert.
    fn run_sub_call(&mut self, p: SubCallParams) -> Result<ExecutionResult, EvmError> {
        if p.depth > MAX_CALL_DEPTH {
            return Ok(ExecutionResult {
                status: Failure,
                gas_left: p.gas,
                ..ExecutionResult::default()
            });
        }

        let ws_snapshot = self.world_state.clone();
        let ss_snapshot = self.substate.clone();

        if p.transfer_value && !p.value.is_zero() {
            let caller_balance = self
                .world_state
                .get(&p.caller)
                .map(|a| a.balance)
                .unwrap_or_default();
            if caller_balance < p.value {
                return Ok(ExecutionResult {
                    status: Failure,
                    gas_left: p.gas,
                    ..ExecutionResult::default()
                });
            }
            self.world_state.entry(p.caller).or_default().balance = caller_balance - p.value;
            let callee_acc = self.world_state.entry(p.callee).or_default();
            callee_acc.balance = callee_acc.balance.saturating_add(p.value);
        }

        let valid_jumpdests = compute_valid_jumpdests(&p.code);
        let mut child = CallFrame {
            caller: p.caller,
            callee: p.callee,
            code_address: p.code_address,
            code: p.code,
            calldata: p.calldata,
            value: p.value,
            is_static: p.is_static,
            depth: p.depth,
            gas_remaining: p.gas,
            stack: Stack::new(),
            memory: Memory::new(),
            pc: 0,
            return_data: Vec::new(),
            valid_jumpdests,
        };

        let result = match self.execute_frame(&mut child) {
            Ok(r) => r,
            Err(_) => ExecutionResult {
                status: Reverted,
                halt_reason: HaltReason::Revert,
                ..ExecutionResult::default()
            },
        };

        match result.status {
            Reverted => {
                self.world_state = ws_snapshot;
                self.substate = ss_snapshot;
            }
            _ => {}
        }

        Ok(result)
    }

    /// CREATE / CREATE2 shared path: transfer value, run init code, install returned bytes as code.
    fn run_create(
        &mut self,
        parent: &CallFrame,
        new_addr: Address,
        init_code: Vec<u8>,
        value: U256,
    ) -> Result<ExecutionResult, EvmError> {
        if parent.depth + 1 > MAX_CALL_DEPTH {
            return Ok(ExecutionResult {
                status: Failure,
                ..ExecutionResult::default()
            });
        }

        let caller_balance = self
            .world_state
            .get(&parent.callee)
            .map(|a| a.balance)
            .unwrap_or_default();
        if caller_balance < value {
            return Ok(ExecutionResult {
                status: Failure,
                ..ExecutionResult::default()
            });
        }

        let ws_snapshot = self.world_state.clone();
        let ss_snapshot = self.substate.clone();

        {
            let sender = self.world_state.entry(parent.callee).or_default();
            sender.nonce = sender.nonce.saturating_add(U256::one());
            sender.balance = sender.balance - value;
        }
        {
            let new_acc = self.world_state.entry(new_addr).or_default();
            new_acc.balance = new_acc.balance.saturating_add(value);
        }
        self.substate.created_contracts.insert(new_addr);

        let valid_jumpdests = compute_valid_jumpdests(&init_code);
        let mut child = CallFrame {
            caller: parent.callee,
            callee: new_addr,
            code_address: new_addr,
            code: init_code,
            calldata: Vec::new(),
            value,
            is_static: false,
            depth: parent.depth + 1,
            gas_remaining: parent.gas_remaining,
            stack: Stack::new(),
            memory: Memory::new(),
            pc: 0,
            return_data: Vec::new(),
            valid_jumpdests,
        };

        let result = match self.execute_frame(&mut child) {
            Ok(r) => r,
            Err(_) => ExecutionResult {
                status: Reverted,
                halt_reason: HaltReason::Revert,
                ..ExecutionResult::default()
            },
        };

        match result.status {
            Success => {
                self.world_state.entry(new_addr).or_default().code = result.return_data.clone();
                return Ok(ExecutionResult {
                    status: Success,
                    halt_reason: HaltReason::Return,
                    gas_left: result.gas_left,
                    created_address: Some(new_addr),
                    ..ExecutionResult::default()
                });
            }
            Reverted => {
                self.world_state = ws_snapshot;
                self.substate = ss_snapshot;
            }
            _ => {}
        }
        Ok(result)
    }
}
