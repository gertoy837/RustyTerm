use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_app_icon)");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if Path::new("assets/icon.png").exists() {
        println!("cargo:rustc-cfg=has_app_icon");
    }

    #[cfg(windows)]
    {
        if Path::new("assets/icon.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            if let Err(err) = res.compile() {
                println!("cargo:warning=Failed to embed Windows icon resource: {err}");
            }
        }
    }
}
