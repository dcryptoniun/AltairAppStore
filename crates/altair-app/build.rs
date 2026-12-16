fn main() {
    #[cfg(windows)]
    {
        let is_debug = std::env::var("PROFILE").as_deref() == Ok("debug");
        let icon_path = if is_debug {
            "../../assets/icons/altair-dev.ico"
        } else {
            "../../assets/icons/altair.ico"
        };
        let product_name = if is_debug {
            "Altair App Store (Dev)"
        } else {
            "Altair App Store"
        };

        println!("cargo:rerun-if-env-changed=PROFILE");
        println!("cargo:rerun-if-changed=../../assets/icons/altair.ico");
        println!("cargo:rerun-if-changed=../../assets/icons/altair-dev.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon_path);
        res.set("ProductName", product_name);
        res.set("FileDescription", product_name);
        res.set("LegalCopyright", "MIT / Apache-2.0");
        res.compile()
            .expect("Failed to embed Windows icon resource");

        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg=/STACK:8388608");
        }
    }
}
