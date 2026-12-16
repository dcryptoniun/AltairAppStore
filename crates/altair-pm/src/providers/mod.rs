pub mod bun;
pub mod cargo_crates;
pub mod dotnet;
pub mod npm;
pub mod pip_vcpkg;
pub mod psgallery;
pub mod python_tools;

pub use bun::{BunProvider, parse_bun_global_package_json, parse_bun_pm_ls_output};
pub use cargo_crates::{
    CargoCrateHit, CargoProvider, parse_cargo_crates2_json, search_cargo_crates,
    validate_cargo_crate_id,
};
pub use dotnet::{
    DotNetToolHit, DotNetToolProvider, parse_dotnet_tool_list_global, validate_dotnet_tool_id,
};
pub use npm::{
    NpmPackageHit, NpmProvider, parse_npm_ls_json, parse_npm_outdated_json, search_npm_packages,
    validate_npm_package_id,
};
pub use pip_vcpkg::{
    PipProvider, VcpkgPortHit, VcpkgProvider, parse_pip_list_json, parse_pip_outdated_json,
    parse_vcpkg_list_json, parse_vcpkg_upgrade_plan, validate_vcpkg_port_id,
};
pub use psgallery::{
    PowerShellGalleryProvider, PsGalleryModuleHit, parse_psgallery_installed_json,
    search_psgallery_modules, validate_psgallery_module_id,
};
pub use python_tools::{
    PipxProvider, UvToolProvider, parse_pipx_list_json, parse_uv_tool_list,
    validate_python_tool_name,
};
