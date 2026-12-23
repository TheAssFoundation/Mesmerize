// SPDX-License-Identifier: GPL-3.0-only
//! Mesmerize process recovery: cosmic-session as the one supervisor of the
//! session's services. Policy: docs/architecture/process-recovery.md in the
//! Mesmerize repository.

pub mod engine;
pub mod ledger;
pub mod runtime;
pub mod services;

#[cfg(test)]
mod tests;
