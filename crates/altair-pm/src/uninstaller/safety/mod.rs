pub mod confidence;
pub mod ownership_graph;
pub mod protected_paths;

pub use confidence::{
    ConfidenceRecord, ConfidenceScore, ConfidenceTier, match_product_name, sift4_distance,
    size_confidence_adjustment,
};
pub use ownership_graph::OwnershipGraph;
pub use protected_paths::{
    GENERIC_STOPWORDS, PROTECTED_DIR_BASENAMES, PROTECTED_REG_KEY_NAMES, PROTECTED_REGISTRY_ROOTS,
    is_generic_token, is_protected_path, is_protected_registry_key, is_shared_runtime_package,
    normalize_path_str, normalize_registry_path,
};
