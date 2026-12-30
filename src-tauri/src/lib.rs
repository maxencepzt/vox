pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("impossible de lancer Vox");
}
