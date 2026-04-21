use primitive_types::U256;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct Storage {
    data: HashMap<U256, U256>,
}

impl Storage {
    pub fn new() -> Self {
        Storage {
            data: HashMap::new(),
        }
    }

    pub fn write(&mut self, key: U256, value: U256) {
        self.data.insert(key, value);
    }

    pub fn read(&self, key: &U256) -> U256 {
        *self.data.get(key).unwrap_or(&U256::zero())
    }
}
