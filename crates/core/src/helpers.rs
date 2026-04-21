use std::collections::HashSet;

use crate::opcodes::Opcodes;
use evm_lib::types::Address;
use primitive_types::U256;
use tiny_keccak::{Hasher, Keccak};

// Helper functions
pub(crate) fn is_negative(x: U256) -> bool {
    x.bit(255)
}

pub(crate) fn neg(x: U256) -> U256 {
    (!x).overflowing_add(U256::one()).0
}

pub(crate) fn sdiv(a: U256, b: U256) -> U256 {
    if b.is_zero() {
        return U256::zero();
    }
    let min = U256::one() << 255;
    let neg_one = !U256::zero();
    if a == min && b == neg_one {
        return min;
    }
    let a_neg = is_negative(a);
    let b_neg = is_negative(b);
    let a_abs = if a_neg { neg(a) } else { a };
    let b_abs = if b_neg { neg(b) } else { b };
    let q = a_abs / b_abs;
    if a_neg ^ b_neg { neg(q) } else { q }
}

pub(crate) fn smod(a: U256, b: U256) -> U256 {
    if b.is_zero() {
        return U256::zero();
    }
    let a_neg = is_negative(a);
    let a_abs = if a_neg { neg(a) } else { a };
    let b_abs = if is_negative(b) { neg(b) } else { b };
    let r = a_abs % b_abs;
    if r.is_zero() || !a_neg { r } else { neg(r) }
}

pub(crate) fn exp_mod_256(mut base: U256, mut exp: U256) -> U256 {
    let mut result = U256::one();
    while !exp.is_zero() {
        if exp.bit(0) {
            result = result.overflowing_mul(base).0;
        }
        exp = exp >> 1;
        base = base.overflowing_mul(base).0;
    }
    result
}

pub(crate) fn sign_extend(b: U256, x: U256) -> U256 {
    if b >= U256::from(31u8) {
        return x;
    }
    let bit_index = b.low_u32() as usize * 8 + 7;
    let mask = (U256::one() << (bit_index + 1)) - U256::one();
    if x.bit(bit_index) {
        x | !mask
    } else {
        x & mask
    }
}

pub(crate) fn hash_code(code: &[u8]) -> [u8; 32] {
    let mut hasher = Keccak::v256();
    hasher.update(code);
    let mut output = [0u8; 32];
    hasher.finalize(&mut output);
    output
}

pub(crate) fn u256_to_address(value: U256) -> Address {
    let mut bytes = [0u8; 32];
    value.to_big_endian(&mut bytes);
    Address::from_slice(&bytes[12..])
}

/// RLP-encode a byte string (address or trimmed nonce) in-place.
fn rlp_encode_string(out: &mut Vec<u8>, bytes: &[u8]) {
    if bytes.len() == 1 && bytes[0] < 0x80 {
        out.push(bytes[0]);
    } else if bytes.len() <= 55 {
        out.push(0x80 + bytes.len() as u8);
        out.extend_from_slice(bytes);
    } else {
        let len_be = bytes.len().to_be_bytes();
        let first = len_be
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(len_be.len() - 1);
        let len_trim = &len_be[first..];
        out.push(0xb7 + len_trim.len() as u8);
        out.extend_from_slice(len_trim);
        out.extend_from_slice(bytes);
    }
}

pub(crate) fn read_calldata(data: &[u8], offset: U256, size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size];
    if offset < U256::from(data.len() as u64) {
        let start = offset.low_u64() as usize;
        let end = start.saturating_add(size).min(data.len());
        out[..end - start].copy_from_slice(&data[start..end]);
    }
    out
}

/// CREATE address: `keccak256(rlp([sender, nonce]))[12..]`.
pub(crate) fn compute_create_address(sender: Address, nonce: U256) -> Address {
    let mut encoded_addr = Vec::with_capacity(21);
    rlp_encode_string(&mut encoded_addr, sender.as_bytes());

    let mut nonce_bytes_buf = [0u8; 32];
    nonce.to_big_endian(&mut nonce_bytes_buf);
    let start = nonce_bytes_buf.iter().position(|b| *b != 0).unwrap_or(32);
    let nonce_trim: &[u8] = if start == 32 {
        &[]
    } else {
        &nonce_bytes_buf[start..]
    };
    let mut encoded_nonce = Vec::with_capacity(nonce_trim.len() + 1);
    rlp_encode_string(&mut encoded_nonce, nonce_trim);

    let payload_len = encoded_addr.len() + encoded_nonce.len();
    let mut rlp = Vec::with_capacity(payload_len + 2);
    if payload_len <= 55 {
        rlp.push(0xc0 + payload_len as u8);
    } else {
        let len_be = payload_len.to_be_bytes();
        let first = len_be
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(len_be.len() - 1);
        let len_trim = &len_be[first..];
        rlp.push(0xf7 + len_trim.len() as u8);
        rlp.extend_from_slice(len_trim);
    }
    rlp.extend_from_slice(&encoded_addr);
    rlp.extend_from_slice(&encoded_nonce);

    let hash = hash_code(&rlp);
    Address::from_slice(&hash[12..])
}

/// CREATE2 address: `keccak256(0xff ++ sender ++ salt ++ keccak(init_code))[12..]`.
pub(crate) fn compute_create2_address(sender: Address, salt: U256, init_code: &[u8]) -> Address {
    let code_hash = hash_code(init_code);
    let mut salt_bytes = [0u8; 32];
    salt.to_big_endian(&mut salt_bytes);
    let mut buf = Vec::with_capacity(1 + 20 + 32 + 32);
    buf.push(0xff);
    buf.extend_from_slice(sender.as_bytes());
    buf.extend_from_slice(&salt_bytes);
    buf.extend_from_slice(&code_hash);
    let hash = hash_code(&buf);
    Address::from_slice(&hash[12..])
}

pub(crate) fn compute_valid_jumpdests(code: &[u8]) -> HashSet<usize> {
    let mut dests = HashSet::new();
    let push1 = Opcodes::PUSH1 as u8;
    let push32 = Opcodes::PUSH32 as u8;
    let jumpdest = Opcodes::JUMPDEST as u8;
    let mut i = 0;
    while i < code.len() {
        let op = code[i];
        if op == jumpdest {
            dests.insert(i);
            i += 1;
        } else if (push1..=push32).contains(&op) {
            let n = (op - push1 + 1) as usize;
            i += 1 + n;
        } else {
            i += 1;
        }
    }
    dests
}
