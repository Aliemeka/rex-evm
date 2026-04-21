use std::collections::HashSet;

use evm_lib::types::Address;
use primitive_types::U256;

use crate::memory::Memory;
use crate::stack::Stack;

/// A single EVM call frame.
///
/// Each CALL / CREATE pushes a new CallFrame onto `Evm.call_frames`; per-frame
/// state (stack, memory, pc, gas, calldata, value, code) lives here. Host
/// state (world_state, substate) stays on the outer Evm.
#[derive(Debug, Clone, Default)]
pub struct CallFrame {
    /// msg.sender — the address that initiated this call.
    pub caller: Address,
    /// The address whose storage is being modified (ADDRESS opcode).
    /// Equals `code_address` for CALL/CREATE but equals the *parent's* callee
    /// for DELEGATECALL / CALLCODE.
    pub callee: Address,
    /// The address whose code is currently executing. Differs from `callee`
    /// only for DELEGATECALL / CALLCODE.
    pub code_address: Address,
    pub code: Vec<u8>,
    pub calldata: Vec<u8>,
    pub value: U256,
    pub is_static: bool,
    pub depth: u16,
    pub gas_remaining: u64,
    pub stack: Stack,
    pub memory: Memory,
    pub pc: usize,
    /// Return data from the most recent child call (RETURNDATASIZE / RETURNDATACOPY).
    pub return_data: Vec<u8>,
    /// Pre-computed set of valid JUMPDEST offsets for `code`.
    pub valid_jumpdests: HashSet<usize>,
}

#[derive(Debug, Clone, Default)]
pub enum ExecutionStatus {
    Success,
    Reverted,
    Failure,
    #[default]
    Default,
}

/// Outcome of executing a frame.
#[derive(Debug, Clone, Default)]
pub struct ExecutionResult {
    pub status: ExecutionStatus,
    pub return_data: Vec<u8>,
    pub gas_left: u64,
    /// Populated only for CREATE / CREATE2.
    pub created_address: Option<Address>,
}

impl ExecutionResult {
    pub fn ok(&self) -> bool {
        match self.status {
            ExecutionStatus::Success => true,
            _ => false,
        }
    }
}

/// Parameters for a sub-call, used by CALL / DELEGATECALL / CALLCODE / CREATE.
#[derive(Debug, Clone, Default)]
pub(crate) struct SubCallParams {
    pub caller: Address,
    pub callee: Address,
    pub code_address: Address,
    pub code: Vec<u8>,
    pub calldata: Vec<u8>,
    pub value: U256,
    pub is_static: bool,
    pub depth: u16,
    pub gas: u64,
    pub transfer_value: bool,
}
