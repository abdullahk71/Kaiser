fn main() {
    // The icon is baked into the program, so a new one needs a new build.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build();
}
