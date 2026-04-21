use evm_lib::{constants::MAX_STACK_SIZE, errors::EvmError};
use primitive_types::U256;

#[derive(Debug, Clone, Default)]
pub struct Stack {
    pub data: Vec<U256>,
}

impl Stack {
    pub fn new() -> Self {
        Stack {
            data: Vec::with_capacity(MAX_STACK_SIZE),
        }
    }

    pub fn push(&mut self, value: U256) -> Result<(), EvmError> {
        if self.data.len() >= MAX_STACK_SIZE {
            return Err(EvmError::StackOverflow);
        }
        self.data.push(value);
        Ok(())
    }

    pub fn pop(&mut self) -> Result<U256, EvmError> {
        self.data.pop().ok_or(EvmError::StackUnderflow)
    }

    pub fn peek(&self) -> Result<U256, EvmError> {
        self.data
            .last()
            .copied()
            .ok_or(EvmError::InvalidMemoryAccess)
    }

    pub fn peek_at(&self, depth: usize) -> Result<U256, EvmError> {
        if depth >= self.data.len() {
            return Err(EvmError::StackUnderflow);
        }
        Ok(self.data[self.data.len() - 1 - depth])
    }

    /// Swaps the top of the stack with the item `depth` slots below it.
    pub fn swap(&mut self, depth: usize) -> Result<(), EvmError> {
        let len = self.data.len();
        if depth >= len {
            return Err(EvmError::StackUnderflow);
        }
        self.data.swap(len - 1, len - 1 - depth);
        Ok(())
    }
}
