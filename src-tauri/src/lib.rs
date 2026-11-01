mod elevacao;
mod instalador;
mod log;
mod perfil;
mod runner;
mod saida;
mod tempo;
mod validacao;

/// Verifica se o `winget` está instalado e acessível, devolvendo a versão.
#[tauri::command]
async fn check_winget() -> Result<String, String> {
    instalador::verificar_winget().await
}

/// Informa se o app está rodando como administrador (para exibir o banner no frontend).
#[tauri::command]
fn is_elevated() -> bool {
    elevacao::esta_elevado()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(log::Logger::padrao())
        .invoke_handler(tauri::generate_handler![
            check_winget,
            is_elevated,
            instalador::install_apps,
            perfil::save_profile,
            perfil::load_profile,
            perfil::export_winget
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
