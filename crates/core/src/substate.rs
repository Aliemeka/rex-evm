use std::collections::HashSet;

use evm_lib::types::Address;
use primitive_types::U256;

use crate::log::Log;

/// Accrued transaction substate (Yellow Paper A).
///
/// Collects side-effects that must be committed atomically when a frame
/// succeeds and discarded when it reverts: logs, self-destructs, access-list
/// warmings, gas refunds.
#[derive(Debug, Clone, Default)]
pub struct Substate {
    pub logs: Vec<Log>,
    pub selfdestruct_set: HashSet<Address>,
    pub touched_accounts: HashSet<Address>,
    pub accessed_addresses: HashSet<Address>,
    pub accessed_storage_keys: HashSet<(Address, U256)>,
    pub created_contracts: HashSet<Address>,
    pub refund_counter: i64,
}

impl Substate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append an emitted log.
    pub fn add_log(&mut self, log: Log) {
        self.logs.push(log);
    }

    /// Mark a contract as scheduled for deletion.
    pub fn mark_selfdestruct(&mut self, address: Address) {
        self.selfdestruct_set.insert(address);
    }

    /// Record a newly-created contract.
    pub fn mark_created(&mut self, address: Address) {
        self.created_contracts.insert(address);
    }
}
