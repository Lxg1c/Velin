fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../assets/velin.ico");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            // Some MinGW windres versions split -I paths containing spaces.
            let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
            std::fs::copy("../assets/velin.ico", dir.join("icon.ico")).unwrap();
            std::fs::write(dir.join("icon.rc"), "1 ICON \"icon.ico\"\n").unwrap();
            assert!(
                std::process::Command::new("windres")
                    .args(["icon.rc", "icon.o"])
                    .current_dir(&dir)
                    .status()
                    .unwrap()
                    .success()
            );
            println!("cargo:rustc-link-arg={}", dir.join("icon.o").display());
            return;
        }
        winresource::WindowsResource::new()
            .set_icon("../assets/velin.ico")
            .set("ProductName", "Velin")
            .set("FileDescription", "Velin")
            .compile()
            .expect("Windows resource compilation failed");
    }
}
