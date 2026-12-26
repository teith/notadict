fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android") {
        // Functions that came out the same are kept once: a start has less to read.
        println!("cargo:rustc-link-arg-cdylib=-Wl,--icf=all");
    }
    tauri_build::build()
}
