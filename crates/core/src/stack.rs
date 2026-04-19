use evm_lib::constants::MAX_STACK_SIZE;
use primitive_types::U256;

#[derive(Debug, Clone, Default)]
pub struct Stack {
    data: Vec<U256>,
}

impl Stack {
    pub fn new() -> Self {
        Stack {
            data: Vec::with_capacity(MAX_STACK_SIZE),
        }
    }

    pub fn push(&mut self, value: U256) -> Result<(), &'static str> {
        if self.data.len() >= MAX_STACK_SIZE {
            return Err("Stack overflow");
        }
        self.data.push(value);
        Ok(())
    }

    pub fn pop(&mut self) -> Option<U256> {
        self.data.pop()
    }

    pub fn peek(&self) -> Option<&U256> {
        self.data.last()
    }
}
