pub mod crypto;
pub mod hypr;
pub mod local;
pub mod note;
pub mod sanitize;
pub mod store;
pub mod vault;

use tauri::{WebviewUrl, WebviewWindowBuilder};

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            WebviewWindowBuilder::new(app, "unlock", WebviewUrl::App("unlock.html".into()))
                .title("Notas Seguras")
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erro ao executar o aplicativo");
}
