fn main() {
    // The catalog is compiled into the hub (catalog.rs, include_str!); rebuild when it changes.
    println!("cargo:rerun-if-changed=../catalog/apps.json");
    tauri_build::build()
}
