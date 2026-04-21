use primitive_types::U256;

#[derive(Debug, Clone, Default)]
pub struct Memory {
    data: Vec<u8>,
}

impl Memory {
    /// Creates a new, empty memory instance.
    pub fn new() -> Self {
        Memory { data: Vec::new() }
    }

    /// Creates a new memory instance initialized with the provided data.
    pub fn new_with_data(data: Vec<u8>) -> Self {
        Memory { data }
    }

    /// Current memory size in bytes (always a multiple of 32 after any expansion).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Expands the memory if the required size exceeds the current size.
    /// Memory grows in 32-byte words per EVM spec.
    pub fn expand_if_needed(&mut self, offset: usize, size: usize) {
        if size == 0 {
            return;
        }
        let required_bytes = offset + size;
        let required_words = required_bytes.div_ceil(32);
        let rounded = required_words * 32;
        if rounded > self.data.len() {
            self.data.resize(rounded, 0);
        }
    }

    /// Stores a 32-byte word at the specified offset in memory.
    pub fn store_word(&mut self, offset: usize, word: U256) {
        self.expand_if_needed(offset, 32);
        let mut word_as_bytes = [0u8; 32];
        word.to_big_endian(&mut word_as_bytes);
        self.data[offset..offset + 32].copy_from_slice(&word_as_bytes);
    }

    /// Stores a byte array at the specified offset in memory.
    pub fn store_bytes(&mut self, offset: usize, bytes: &[u8]) {
        self.expand_if_needed(offset, bytes.len());
        self.data[offset..offset + bytes.len()].copy_from_slice(bytes);
    }

    /// Stores a single byte at the specified offset in memory.
    pub fn store_byte(&mut self, offset: usize, byte: u8) {
        self.expand_if_needed(offset, 1);
        self.data[offset] = byte;
    }

    pub fn write_return_bytes(self: &mut Self, ret_offset: usize, ret_size: usize, data: &[u8]) {
        if ret_size == 0 {
            return;
        }
        let n = ret_size.min(data.len());
        if n == 0 {
            return;
        }
        self.store_bytes(ret_offset, &data[..n]);
    }

    /// Reads a 32-byte word from the specified offset in memory.
    pub fn read_word(&self, offset: usize) -> U256 {
        if offset + 32 > self.data.len() {
            return U256::zero();
        }
        U256::from_big_endian(&self.data[offset..offset + 32])
    }

    /// Reads a byte array of the specified size from the specified offset in memory.
    pub fn read_bytes(&self, offset: usize, size: usize) -> Vec<u8> {
        if offset + size > self.data.len() {
            return vec![0u8; size];
        }
        self.data[offset..offset + size].to_vec()
    }

    /// Reads a single byte from the specified offset in memory.
    pub fn read_byte(&self, offset: usize) -> u8 {
        if offset >= self.data.len() {
            return 0;
        }
        self.data[offset]
    }
}
