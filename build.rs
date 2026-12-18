fn main() {
    println!("cargo:rerun-if-changed=assets/listok.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/listok.ico")
            .set("ProductName", "Листок")
            .set("FileDescription", "Листок · Документы в Markdown")
            .set("OriginalFilename", "Листок.exe")
            .set("FileVersion", env!("CARGO_PKG_VERSION"))
            .set("ProductVersion", env!("CARGO_PKG_VERSION"))
            .compile()
            .expect("Не удалось собрать ресурсы приложения Windows");
    }
}
