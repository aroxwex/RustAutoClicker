fn app_version() -> String {
    let tag = std::env::var("GITHUB_REF_TYPE")
        .ok()
        .filter(|kind| kind == "tag")
        .and_then(|_| std::env::var("GITHUB_REF_NAME").ok());
    match tag {
        Some(t) => t.trim_start_matches('v').to_string(),
        None => std::env::var("CARGO_PKG_VERSION").unwrap_or_default(),
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_REF_TYPE");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");
    let version = app_version();
    println!("cargo:rustc-env=APP_VERSION={version}");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "RustAutoClicker");
        res.set("FileVersion", &version);
        res.set("ProductVersion", &version);
        res.set(
            "FileDescription",
            "RustAutoClicker - lightweight auto clicker",
        );
        res.set("OriginalFilename", "RustAutoClicker.exe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=exe icon not embedded: {e}");
        }
    }
}
