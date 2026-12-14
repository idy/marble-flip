fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_some() {
        let library = std::env::var("GIZLET_RAYLIB_LIB")
            .expect("Set GIZLET_RAYLIB_LIB to the Gizlet OS Runtime 1 raylib directory");
        println!("cargo:rustc-link-search=native={library}");
    }
}
