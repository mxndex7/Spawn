mod bcu;
mod busca;
mod cli;
mod console;
mod dialogos;
mod elevacao;
mod instalador;
mod log;
mod perfil;
mod restauracao;
mod runner;
mod saida;
mod tempo;
mod uninstall;
mod validacao;

use cli::{Configuracao, EstadoCli, Inicio, Saida};
use log::Logger;
use perfil::PerfilCarregado;
use serde::Serialize;
use tauri::Manager;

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

/// O que a linha de comando pediu: perfil a marcar e se a instalação deve começar sozinha.
#[derive(Serialize)]
struct InfoInicial {
    perfil: Option<PerfilCarregado>,
    auto: bool,
}

#[tauri::command]
fn get_startup(cli: tauri::State<'_, EstadoCli>) -> InfoInicial {
    InfoInicial {
        perfil: cli.config.perfil.clone(),
        auto: cli.config.auto,
    }
}

/// Trata a linha de comando antes de abrir a janela. Devolve o logger e a configuração, ou
/// encerra o processo (`--help`, argumentos inválidos, perfil inválido, `--dry-run`, ...).
fn iniciar_pela_linha_de_comando(args: Vec<String>) -> (Logger, Configuracao) {
    if args.is_empty() {
        return (Logger::padrao(), Configuracao::default());
    }

    // O exe é do subsistema "windows": sem isto, nada do que imprimimos apareceria no terminal.
    console::anexar_ao_console_do_pai();

    let argumentos = match cli::interpretar(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("erro: {e}\nUse --help para ver as opções.");
            std::process::exit(saida::PERFIL_INVALIDO);
        }
    };
    if argumentos.ajuda {
        print!("{}", cli::AJUDA);
        std::process::exit(saida::OK);
    }

    let logger = argumentos
        .log
        .clone()
        .map(Logger::novo)
        .unwrap_or_else(Logger::padrao);
    let mut imprimir = |msg: &str, erro: bool| {
        if erro {
            eprintln!("{msg}");
        } else {
            println!("{msg}");
        }
    };
    let inicio = cli::preparar(
        &argumentos,
        || tauri::async_runtime::block_on(instalador::verificar_winget()),
        elevacao::esta_elevado(),
        &mut Saida {
            logger: &logger,
            imprimir: &mut imprimir,
        },
    );
    match inicio {
        Inicio::Sair(codigo) => std::process::exit(codigo),
        Inicio::AbrirUi(config) => (logger, config),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (logger, config) = iniciar_pela_linha_de_comando(std::env::args().skip(1).collect());

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(logger)
        .manage(EstadoCli::novo(config))
        .manage(uninstall::EstadoDesinstalador::default())
        .invoke_handler(tauri::generate_handler![
            check_winget,
            is_elevated,
            get_startup,
            instalador::install_apps,
            perfil::save_profile,
            perfil::load_profile,
            busca::search_winget,
            perfil::export_winget,
            uninstall::list_installed_apps,
            uninstall::prepare_uninstall,
            uninstall::run_uninstall,
            uninstall::verify_uninstall
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, evento| {
            // Com --auto sem --fechar-ao-final a janela fica aberta; quando o usuário a fecha,
            // o processo sai com o resultado da instalação em vez de 0.
            if let tauri::RunEvent::Exit = evento {
                if let Some(codigo) = app.state::<EstadoCli>().codigo() {
                    std::process::exit(codigo);
                }
            }
        });
}
