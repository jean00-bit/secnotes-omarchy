pub mod app;
pub mod crypto;
pub mod hypr;
pub mod local;
pub mod note;
pub mod sanitize;
pub mod store;
pub mod theme;
pub mod vault;

pub fn run() {
    let shared = app::Shared::init();
    tauri::Builder::default()
        // Must be the first plugin registered.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| app::on_second_instance(app)))
        .plugin(tauri_plugin_dialog::init())
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            app::estado_inicial,
            app::escolher_pasta,
            app::criar_cofre,
            app::desbloquear,
            app::listar,
            app::ler_nota,
            app::salvar_nota,
            app::nova_nota,
            app::abrir_nota,
            app::excluir_nota,
            app::fechar_pelo_x,
            app::abrir_lista,
            app::bloquear,
            theme::tema,
        ])
        .on_window_event(app::on_window_event)
        .setup(|app| {
            app::init_data_dir(app.handle());
            theme::spawn_watch(app.handle().clone());
            app::open_unlock(app.handle()).map_err(std::io::Error::other)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o aplicativo")
        .run(app::on_run_event);
}
