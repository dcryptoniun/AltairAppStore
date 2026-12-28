//! Preview-first Storage & Maintenance Cleaner engine across Tiers 1, 2, and 3.

mod executor;
mod receipt;
mod scanner;
mod targets;

#[cfg(test)]
mod tests;

pub use executor::{
    CleanerExecutionOutcome, PathCleanStats, execute_cleaner_plan, execute_elevated_cleaner_op,
};
pub use receipt::{
    MAX_CLEANER_RECEIPTS, cleaner_receipts_dir, clear_cleaner_receipts, format_receipt_summary,
    load_cleaner_receipts, next_cleaner_receipt_id, save_cleaner_receipt,
};
pub use scanner::{scan_all_cleaner_targets, scan_single_category};
pub use targets::{
    CleanerEnv, CleanerTargetRoot, is_forbidden_cleaner_path, is_strict_child_of,
    is_symlink_or_reparse, resolve_category_roots, validate_cleaner_path,
    validate_elevated_cleaner_path,
};
