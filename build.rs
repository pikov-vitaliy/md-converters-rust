fn main() {
    println!("cargo:rerun-if-changed=assets/listok.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/listok.ico")
            .set("ProductName", "Листок")
            .set("FileDescription", "Листок · Документы в Markdown")
            .set("OriginalFilename", "listok.exe")
            .compile()
            .expect("Не удалось собрать ресурсы приложения Windows");
    }
}
