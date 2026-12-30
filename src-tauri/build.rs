fn main() {
    for lib in [
        "x11",
        "xext",
        "xcomposite",
        "xdamage",
        "xtst",
        "x11-xcb",
        "xcb-dri3",
        "egl",
        "gl",
    ] {
        pkg_config::Config::new()
            .probe(lib)
            .unwrap_or_else(|e| panic!("Required system library `{lib}` not found: {e}"));
    }

    tauri_build::build();
}
