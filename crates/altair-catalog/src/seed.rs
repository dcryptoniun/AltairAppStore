use altair_core::{CatalogApp, StarterPack};
use anyhow::Context;
use serde::Deserialize;

const CURATED_TOML: &str = include_str!("../../../assets/catalog/curated.toml");
const STARTER_PACKS_TOML: &str = include_str!("../../../assets/catalog/starter_packs.toml");

#[derive(Debug, Deserialize)]
struct CuratedCatalogFile {
    apps: Vec<CatalogApp>,
}

#[derive(Debug, Deserialize)]
struct StarterPacksFile {
    packs: Vec<StarterPack>,
}

/// Parses the bundled curated app manifests (`assets/catalog/curated.toml`).
pub fn load_bundled_curated_apps() -> anyhow::Result<Vec<CatalogApp>> {
    let parsed: CuratedCatalogFile =
        toml::from_str(CURATED_TOML).context("Failed to parse bundled curated.toml")?;
    Ok(parsed.apps)
}

/// Parses the bundled starter packs (`assets/catalog/starter_packs.toml`).
pub fn load_bundled_starter_packs() -> anyhow::Result<Vec<StarterPack>> {
    let parsed: StarterPacksFile =
        toml::from_str(STARTER_PACKS_TOML).context("Failed to parse bundled starter_packs.toml")?;
    Ok(parsed.packs)
}
