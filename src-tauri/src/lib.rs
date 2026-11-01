mod elevacao;

use serde::{Deserialize, Serialize};
use tauri::Emitter;
use std::time::Duration;
use tokio::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[derive(Debug, Deserialize, Clone)]
pub struct AppToInstall {
    pub id: String,
    pub name: String,
    pub winget_id: String,
    #[serde(default)]
    pub choco_id: Option<String>,
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InstallStatus {
    Installing,
    Success,
    Failed,
    Skipped,
}

#[derive(Debug, Serialize, Clone)]
pub struct InstallProgressPayload {
    pub id: String,
    pub name: String,
    pub status: InstallStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub index: usize,
    pub total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
}

/// Checks that `winget` is installed and reachable, returning its version string.
#[tauri::command]
async fn check_winget() -> Result<String, String> {
    match hidden_command("winget").arg("--version").output().await {
        Ok(output) if output.status.success() => {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        }
        Ok(output) => Err(format!(
            "winget retornou código {}: {}",
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(e) => Err(format!("winget não encontrado no PATH: {e}")),
    }
}

/// Informa se o app está rodando como administrador (para exibir o banner no frontend).
#[tauri::command]
fn is_elevated() -> bool {
    elevacao::esta_elevado()
}

async fn choco_available() -> bool {
    hidden_command("choco")
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Códigos de saída do winget que significam "já está instalado / nada a fazer".
const WINGET_ALREADY_INSTALLED: [i32; 2] = [0x8A15_002Bu32 as i32, 0x8A15_0061u32 as i32];

/// Tempo máximo por aplicativo, para um instalador travado não prender a fila.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(30 * 60);

enum Outcome {
    Installed,
    AlreadyInstalled,
}

async fn run_winget_install(winget_id: &str) -> Result<Outcome, String> {
    let mut cmd = hidden_command("winget");
    cmd.args([
        "install",
        "--id",
        winget_id,
        "-e",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
        "--source",
        "winget",
    ]);
    let output = tokio::time::timeout(INSTALL_TIMEOUT, cmd.output())
        .await
        .map_err(|_| "tempo limite de 30 minutos excedido".to_string())?
        .map_err(|e| e.to_string())?;

    if output.status.success() {
        return Ok(Outcome::Installed);
    }
    if output
        .status
        .code()
        .is_some_and(|c| WINGET_ALREADY_INSTALLED.contains(&c))
    {
        return Ok(Outcome::AlreadyInstalled);
    }
    let mut detail = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if detail.is_empty() {
        detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    }
    Err(detail)
}

async fn run_choco_install(choco_id: &str) -> Result<(), String> {
    let mut cmd = hidden_command("choco");
    cmd.args(["install", choco_id, "-y", "--no-progress"]);
    let output = tokio::time::timeout(INSTALL_TIMEOUT, cmd.output())
        .await
        .map_err(|_| "tempo limite de 30 minutos excedido".to_string())?
        .map_err(|e| e.to_string())?;

    if output.status.success() {
        Ok(())
    } else {
        let mut detail = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if detail.is_empty() {
            detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        }
        Err(detail)
    }
}

/// Installs the given apps sequentially via winget, falling back to Chocolatey
/// when winget fails and a choco_id is available. Emits an `install-progress`
/// event to the frontend before and after each app.
#[tauri::command]
async fn install_apps(app: tauri::AppHandle, apps: Vec<AppToInstall>) -> Result<(), String> {
    let total = apps.len();
    let has_choco = choco_available().await;

    for (index, item) in apps.into_iter().enumerate() {
        let _ = app.emit(
            "install-progress",
            InstallProgressPayload {
                id: item.id.clone(),
                name: item.name.clone(),
                status: InstallStatus::Installing,
                message: None,
                index,
                total,
                engine: Some("winget".into()),
            },
        );

        match run_winget_install(&item.winget_id).await {
            Ok(outcome) => {
                let (status, message) = match outcome {
                    Outcome::Installed => (InstallStatus::Success, None),
                    Outcome::AlreadyInstalled => {
                        (InstallStatus::Skipped, Some("já instalado".to_string()))
                    }
                };
                let _ = app.emit(
                    "install-progress",
                    InstallProgressPayload {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        status,
                        message,
                        index,
                        total,
                        engine: Some("winget".into()),
                    },
                );
                continue;
            }
            Err(winget_err) => {
                let choco_id = match (&item.choco_id, has_choco) {
                    (Some(id), true) => Some(id.clone()),
                    _ => None,
                };

                if let Some(choco_id) = choco_id {
                    let _ = app.emit(
                        "install-progress",
                        InstallProgressPayload {
                            id: item.id.clone(),
                            name: item.name.clone(),
                            status: InstallStatus::Installing,
                            message: Some("winget falhou, tentando via Chocolatey...".into()),
                            index,
                            total,
                            engine: Some("choco".into()),
                        },
                    );

                    match run_choco_install(&choco_id).await {
                        Ok(()) => {
                            let _ = app.emit(
                                "install-progress",
                                InstallProgressPayload {
                                    id: item.id.clone(),
                                    name: item.name.clone(),
                                    status: InstallStatus::Success,
                                    message: None,
                                    index,
                                    total,
                                    engine: Some("choco".into()),
                                },
                            );
                        }
                        Err(choco_err) => {
                            let _ = app.emit(
                                "install-progress",
                                InstallProgressPayload {
                                    id: item.id.clone(),
                                    name: item.name.clone(),
                                    status: InstallStatus::Failed,
                                    message: Some(format!(
                                        "winget: {winget_err} | choco: {choco_err}"
                                    )),
                                    index,
                                    total,
                                    engine: Some("choco".into()),
                                },
                            );
                        }
                    }
                } else {
                    let _ = app.emit(
                        "install-progress",
                        InstallProgressPayload {
                            id: item.id.clone(),
                            name: item.name.clone(),
                            status: InstallStatus::Failed,
                            message: Some(winget_err),
                            index,
                            total,
                            engine: Some("winget".into()),
                        },
                    );
                }
            }
        }
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![check_winget, is_elevated, install_apps])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
