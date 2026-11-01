//! Diálogos de abrir/salvar arquivo abertos pelo próprio backend.
//!
//! O webview **nunca** informa um caminho: quem escolhe o arquivo é o usuário, na janela nativa
//! aberta aqui, e o comando só usa o caminho que o diálogo devolveu. Assim, um script injetado
//! na página não consegue ler nem gravar arquivos arbitrários pelos comandos do app.
//! (Os caminhos de `--perfil` e `--log` vêm da linha de comando, do usuário que iniciou o
//! processo, e não passam por aqui.)

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Resposta dos comandos que abrem um diálogo: cancelar não é erro.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "estado", rename_all = "lowercase")]
pub enum Desfecho<T> {
    /// O usuário fechou o diálogo sem escolher arquivo.
    Cancelado,
    Concluido { valor: T },
}

/// Descreve um diálogo de arquivo.
pub struct Pedido {
    pub titulo: &'static str,
    pub filtro_nome: &'static str,
    pub extensoes: &'static [&'static str],
    /// Só para salvar: nome sugerido.
    pub nome_sugerido: Option<&'static str>,
}

fn converter(caminho: tauri_plugin_dialog::FilePath) -> Result<PathBuf, String> {
    caminho
        .into_path()
        .map_err(|e| format!("caminho escolhido inválido: {e}"))
}

/// Abre o diálogo "Abrir" e devolve o arquivo escolhido (`None` se cancelado).
pub async fn escolher_para_abrir(
    app: &AppHandle,
    janela: &WebviewWindow,
    pedido: Pedido,
) -> Result<Option<PathBuf>, String> {
    let (app, janela) = (app.clone(), janela.clone());
    let escolhido = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(pedido.titulo)
            .add_filter(pedido.filtro_nome, pedido.extensoes)
            .set_parent(&janela)
            .blocking_pick_file()
    })
    .await
    .map_err(|e| format!("falha ao abrir o diálogo: {e}"))?;
    escolhido.map(converter).transpose()
}

/// Abre o diálogo "Salvar como" e devolve o arquivo escolhido (`None` se cancelado).
pub async fn escolher_para_salvar(
    app: &AppHandle,
    janela: &WebviewWindow,
    pedido: Pedido,
) -> Result<Option<PathBuf>, String> {
    let (app, janela) = (app.clone(), janela.clone());
    let escolhido = tauri::async_runtime::spawn_blocking(move || {
        let mut dialogo = app
            .dialog()
            .file()
            .set_title(pedido.titulo)
            .add_filter(pedido.filtro_nome, pedido.extensoes)
            .set_parent(&janela);
        if let Some(nome) = pedido.nome_sugerido {
            dialogo = dialogo.set_file_name(nome);
        }
        dialogo.blocking_save_file()
    })
    .await
    .map_err(|e| format!("falha ao abrir o diálogo: {e}"))?;
    escolhido.map(converter).transpose()
}

/// Se o usuário digitou um nome sem extensão, acrescenta `sufixo` (ex.: `.dexkit.json`).
pub fn garantir_extensao(caminho: PathBuf, sufixo: &str) -> PathBuf {
    if caminho.extension().is_some() {
        return caminho;
    }
    let mut texto = caminho.into_os_string();
    texto.push(sufixo);
    PathBuf::from(texto)
}

/// Só para mostrar ao usuário.
pub fn texto_do_caminho(caminho: &Path) -> String {
    caminho.display().to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cancelado_serializa_sem_erro() {
        let json = serde_json::to_string(&Desfecho::<String>::Cancelado).unwrap();
        assert_eq!(json, r#"{"estado":"cancelado"}"#);
    }

    #[test]
    fn concluido_leva_o_valor() {
        let json = serde_json::to_string(&Desfecho::Concluido { valor: 3 }).unwrap();
        assert_eq!(json, r#"{"estado":"concluido","valor":3}"#);
    }

    #[test]
    fn acrescenta_extensao_so_quando_falta() {
        assert_eq!(
            garantir_extensao(PathBuf::from(r"C:\x\meu"), ".dexkit.json"),
            PathBuf::from(r"C:\x\meu.dexkit.json")
        );
        assert_eq!(
            garantir_extensao(PathBuf::from(r"C:\x\meu.json"), ".dexkit.json"),
            PathBuf::from(r"C:\x\meu.json")
        );
        assert_eq!(
            garantir_extensao(PathBuf::from(r"C:\x\meu.dexkit.json"), ".dexkit.json"),
            PathBuf::from(r"C:\x\meu.dexkit.json")
        );
    }
}
