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
    /// Emitted logs (LOG0-LOG4) during execution.
    pub logs: Vec<Log>,
    /// Accounts marked for deletion via SELFDESTRUCT.
    /// Deleted at the end of the transaction if the top-level frame succeeded, or
    /// ignored if it reverted.
    pub selfdestruct_set: HashSet<Address>,
    /// Accounts that have been touched during execution.
    pub touched_accounts: HashSet<Address>,
    /// Addresses that have been accessed during execution.
    pub accessed_addresses: HashSet<Address>,
    /// Storage keys that have been accessed during execution.
    pub accessed_storage_keys: HashSet<(Address, U256)>,
    /// Contracts that have been created during execution.
    pub created_contracts: HashSet<Address>,
    /// Gas refunds accrued during execution (e.g. from SSTORE or SELFDESTRUCT).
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
