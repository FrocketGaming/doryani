fn main() {
    // The installer ships Path of Building from pob/ (staged by `npm run bundle-pob`). Tauri
    // refuses to build if a resource folder is missing, so make an empty one for source builds;
    // the app then uses the upstream checkout instead.
    let _ = std::fs::create_dir_all("pob");
    tauri_build::build()
}
