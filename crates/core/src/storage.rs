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

    /// Writes a value to the storage at the specified key.
    pub fn write(&mut self, key: U256, value: U256) {
        self.data.insert(key, value);
    }

    /// Reads a value from the storage at the specified key.
    /// If the key does not exist, it returns zero.
    pub fn read(&self, key: &U256) -> U256 {
        *self.data.get(key).unwrap_or(&U256::zero())
    }
}
