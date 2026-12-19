fn main() {
    println!("cargo:rerun-if-changed=assets/listok.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/listok.ico")
            .set("ProductName", "MD Converters Desktop")
            .set("FileDescription", "Convert documents to Markdown")
            .set("CompanyName", "Vitaly Pikov")
            .set("LegalCopyright", "Copyright (c) 2026 Vitaly Pikov")
            .set("OriginalFilename", "md-converters-rust.exe")
            .set("FileVersion", env!("CARGO_PKG_VERSION"))
            .set("ProductVersion", env!("CARGO_PKG_VERSION"))
            .compile()
            .expect("Could not compile the Windows application resources");
    }
}
