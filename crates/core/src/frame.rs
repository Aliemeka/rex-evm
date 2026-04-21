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
    /// The code being executed in this frame. Differs from the code at `code_address`
    /// only for DELEGATECALL / CALLCODE.
    pub code: Vec<u8>,
    /// The input data for this call (i.e. the bytes passed to CALL / CREATE,
    /// or the transaction calldata for the top-level frame).
    pub calldata: Vec<u8>,
    /// The value (in wei) sent with this call.
    pub value: U256,
    /// Whether this call is executing in a static context
    /// (i.e. whether it was initiated by a STATICCALL or is within a STATICCALL).
    pub is_static: bool,
    /// The call depth (0 for the top-level frame, incremented by 1 for each CALL / CREATE).
    pub depth: u16,
    /// The gas available to this call. Decremented by opcode gas costs as execution proceeds.
    pub gas_remaining: u64,
    /// The execution stack for this call frame.
    pub stack: Stack,
    /// The memory for this call frame.
    /// Note that memory is *not* shared between frames: each call gets its own separate memory.
    pub memory: Memory,
    /// The program counter for this call frame.
    pub pc: usize,
    /// Return data from the most recent child call (RETURNDATASIZE / RETURNDATACOPY).
    pub return_data: Vec<u8>,
    /// Pre-computed set of valid JUMPDEST offsets for `code`.
    pub valid_jumpdests: HashSet<usize>,
}

/// Status of a call frame execution.
///
/// Success and Reverted are both "successful" executions from the EVM's perspective,
/// but Reverted indicates that the execution reverted (e.g. due to a REVERT opcode or an out-of-gas error)
/// and that state changes should be discarded.
/// Failure indicates an exceptional halt (e.g. invalid opcode) that should also discard state changes,
/// but is not a "successful" execution from the EVM's perspective.
#[derive(Debug, Clone, Default)]
pub enum ExecutionStatus {
    Success,
    Reverted,
    Failure,
    #[default]
    Default,
}

/// Why the frame stopped executing (the opcode that halted it, or end-of-code).
#[derive(Debug, Clone, Default)]
pub enum HaltReason {
    #[default]
    Stop,
    Return,
    Revert,
    SelfDestruct,
}

impl HaltReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            HaltReason::Stop => "STOP",
            HaltReason::Return => "RETURN",
            HaltReason::Revert => "REVERT",
            HaltReason::SelfDestruct => "SELFDESTRUCT",
        }
    }
}

/// Outcome of executing a frame.
#[derive(Debug, Clone, Default)]
pub struct ExecutionResult {
    pub status: ExecutionStatus,
    pub halt_reason: HaltReason,
    pub return_data: Vec<u8>,
    pub gas_left: u64,
    /// Stack snapshot at halt (top-of-stack last).
    pub final_stack: Vec<U256>,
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
