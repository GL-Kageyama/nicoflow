fn main() {
    println!("cargo:rerun-if-env-changed=NICOFLOW_UPDATER_ENDPOINT");
    println!("cargo:rerun-if-env-changed=NICOFLOW_UPDATER_PUBKEY");
    tauri_build::build()
}
