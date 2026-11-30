fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/icons/altair.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/altair.ico");
        res.set("ProductName", "Altair App Store");
        res.set(
            "FileDescription",
            "Native GPU-Accelerated Windows App Store",
        );
        res.set("LegalCopyright", "MIT / Apache-2.0");
        res.compile()
            .expect("Failed to embed Windows icon resource");
    }
}
