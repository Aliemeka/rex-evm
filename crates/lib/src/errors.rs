use thiserror::Error;

#[derive(Error, Debug)]
pub enum EvmError {
    #[error("Invalid opcode: {0}")]
    InvalidOpcode(u8),
    #[error("Invalid byte code")]
    InvalidByteCode,
    #[error("Stack underflow")]
    StackUnderflow,
    #[error("Stack overflow")]
    StackOverflow,
    #[error("Out of gas")]
    OutOfGas,
    #[error("Invalid memory access")]
    InvalidMemoryAccess,
    #[error("Invalid jump destination: {0}")]
    InvalidJumpDestination(u64),
    #[error("Revert with reason: {0}")]
    RevertWithReason(String),
    #[error("Execution error: {0}")]
    ExecutionError(String),
}
