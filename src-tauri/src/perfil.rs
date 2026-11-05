//! Perfis de seleção (`.spawn.json`) e exportação para `winget import`.
//!
//! O perfil vem de um arquivo externo, então tudo é validado antes de virar argumento de
//! linha de comando (veja `validacao`).

use crate::dialogos::{self, Desfecho, Pedido};
use crate::instalador;
use crate::tempo::DataHora;
use crate::validacao;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use tauri::{AppHandle, WebviewWindow};

pub const VERSAO_SUPORTADA: u32 = 1;
pub const MAX_APPS: usize = 500;
/// Perfil legítimo tem poucos KB; isso só evita ler um arquivo gigante por engano.
const MAX_BYTES_ARQUIVO: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppDoPerfil {
    pub id: String,
    pub nome: String,
    pub winget_id: String,
    #[serde(default)]
    pub choco_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Perfil {
    pub versao: u32,
    pub nome: String,
    #[serde(default)]
    pub criado_em: String,
    pub apps: Vec<AppDoPerfil>,
}

/// App do catálogo embutido (só os campos que importam para resolver um perfil).
#[derive(Debug, Clone, Deserialize)]
struct AppDoCatalogo {
    id: String,
    nome: String,
    winget_id: String,
    #[serde(default)]
    choco_id: Option<String>,
}

#[derive(Deserialize)]
struct CategoriaDoCatalogo {
    apps: Vec<AppDoCatalogo>,
}

#[derive(Deserialize)]
struct ArquivoDoCatalogo {
    categorias: Vec<CategoriaDoCatalogo>,
}

/// Mesmo `catalogo.json` que o frontend usa, embutido no binário para que a resolução de
/// perfis (e o `--dry-run`) enxergue exatamente o que a UI instalaria.
const CATALOGO_JSON: &str = include_str!("../../src/data/catalogo.json");

fn catalogo_embutido() -> &'static [AppDoCatalogo] {
    static CATALOGO: OnceLock<Vec<AppDoCatalogo>> = OnceLock::new();
    CATALOGO.get_or_init(|| {
        let arquivo: ArquivoDoCatalogo =
            serde_json::from_str(CATALOGO_JSON).expect("catalogo.json embutido é inválido");
        arquivo.categorias.into_iter().flat_map(|c| c.apps).collect()
    })
}

/// Valida um perfil já desserializado.
pub fn validar(perfil: &Perfil) -> Result<(), String> {
    if perfil.versao != VERSAO_SUPORTADA {
        return Err(versao_nao_suportada(perfil.versao as u64));
    }
    if !validacao::nome_valido(&perfil.nome) {
        return Err("perfil: nome inválido (vazio, longo demais ou com caracteres de controle)".into());
    }
    if perfil.criado_em.chars().count() > 64 {
        return Err("perfil: criado_em longo demais".into());
    }
    if perfil.apps.len() > MAX_APPS {
        return Err(format!(
            "perfil com {} apps; o limite é {MAX_APPS}",
            perfil.apps.len()
        ));
    }
    for (i, app) in perfil.apps.iter().enumerate() {
        let rotulo = format!("apps[{i}]");
        validacao::validar_ids(&rotulo, &app.id, &app.winget_id, app.choco_id.as_deref())?;
        if !validacao::nome_valido(&app.nome) {
            return Err(format!("{rotulo}: nome inválido"));
        }
    }
    Ok(())
}

fn versao_nao_suportada(versao: u64) -> String {
    format!("versão {versao} do perfil não é suportada (suportada: {VERSAO_SUPORTADA})")
}

/// Interpreta e valida o texto de um perfil. A versão é checada antes do resto, para que um
/// perfil de versão futura (com outro formato) receba o erro certo.
pub fn interpretar(texto: &str) -> Result<Perfil, String> {
    let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
    let valor: serde_json::Value =
        serde_json::from_str(texto).map_err(|e| format!("JSON inválido: {e}"))?;
    match valor.get("versao").and_then(|v| v.as_u64()) {
        None => return Err("perfil sem o campo numérico 'versao'".into()),
        Some(v) if v != VERSAO_SUPORTADA as u64 => return Err(versao_nao_suportada(v)),
        Some(_) => {}
    }
    let perfil: Perfil =
        serde_json::from_value(valor).map_err(|e| format!("perfil inválido: {e}"))?;
    validar(&perfil)?;
    Ok(perfil)
}

pub fn ler_arquivo(caminho: &Path) -> Result<Perfil, String> {
    let rotulo = caminho.display();
    let tamanho = fs::metadata(caminho)
        .map_err(|e| format!("não foi possível ler {rotulo}: {e}"))?
        .len();
    if tamanho > MAX_BYTES_ARQUIVO {
        return Err(format!("{rotulo}: arquivo grande demais para ser um perfil"));
    }
    let texto = fs::read_to_string(caminho)
        .map_err(|e| format!("não foi possível ler {rotulo}: {e}"))?;
    interpretar(&texto).map_err(|e| format!("{rotulo}: {e}"))
}

/// App pronto para instalar, já combinado com o catálogo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppResolvido {
    pub id: String,
    pub nome: String,
    pub winget_id: String,
    pub choco_id: Option<String>,
    /// `true` quando o id não existe no catálogo e os dados vieram do próprio perfil.
    pub customizado: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerfilCarregado {
    pub nome: String,
    pub criado_em: String,
    pub apps: Vec<AppResolvido>,
}

fn resolver_com(perfil: &Perfil, catalogo: &[AppDoCatalogo]) -> PerfilCarregado {
    let mut vistos = HashSet::new();
    let apps = perfil
        .apps
        .iter()
        .filter(|a| vistos.insert(a.id.clone()))
        .map(|a| match catalogo.iter().find(|c| c.id == a.id) {
            // Ids do catálogo usam os dados atuais dele; o winget_id gravado no perfil só
            // vale para ids que o catálogo desconhece.
            Some(c) => AppResolvido {
                id: c.id.clone(),
                nome: c.nome.clone(),
                winget_id: c.winget_id.clone(),
                choco_id: c.choco_id.clone(),
                customizado: false,
            },
            None => AppResolvido {
                id: a.id.clone(),
                nome: a.nome.clone(),
                winget_id: a.winget_id.clone(),
                choco_id: a.choco_id.clone(),
                customizado: true,
            },
        })
        .collect();
    PerfilCarregado {
        nome: perfil.nome.clone(),
        criado_em: perfil.criado_em.clone(),
        apps,
    }
}

/// Resolve o perfil contra o catálogo embutido.
pub fn resolver(perfil: &Perfil) -> PerfilCarregado {
    resolver_com(perfil, catalogo_embutido())
}

/// Nome do perfil a partir do arquivo: `meu.spawn.json` -> `meu`. Também aceita a extensão
/// legada `.dexkit.json` (perfis salvos quando o app se chamava Dex WinKit).
fn nome_pelo_arquivo(caminho: &Path) -> String {
    let base = caminho
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = base
        .strip_suffix(".spawn")
        .or_else(|| base.strip_suffix(".dexkit"))
        .unwrap_or(&base)
        .trim();
    if base.is_empty() { "Perfil".into() } else { base.to_string() }
}

pub fn salvar_em(caminho: &Path, nome: Option<String>, apps: Vec<AppDoPerfil>) -> Result<(), String> {
    let nome = nome
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| nome_pelo_arquivo(caminho));
    let perfil = Perfil {
        versao: VERSAO_SUPORTADA,
        nome,
        criado_em: DataHora::agora_utc().iso_utc(),
        apps,
    };
    validar(&perfil)?;
    let mut texto = serde_json::to_string_pretty(&perfil).map_err(|e| e.to_string())?;
    texto.push('\n');
    fs::write(caminho, texto)
        .map_err(|e| format!("não foi possível gravar {}: {e}", caminho.display()))
}

/// Valida os apps antes de abrir o diálogo, para não pedir um arquivo e depois recusar o conteúdo.
fn validar_apps_para_salvar(apps: &[AppDoPerfil]) -> Result<(), String> {
    validar(&Perfil {
        versao: VERSAO_SUPORTADA,
        nome: "Perfil".into(),
        criado_em: String::new(),
        apps: apps.to_vec(),
    })
}

/// Pergunta ao usuário onde salvar (diálogo nativo aberto aqui) e grava o perfil com os apps
/// selecionados. Devolve o caminho gravado, ou `cancelado` se o diálogo foi fechado.
#[tauri::command]
pub async fn save_profile(
    app: AppHandle,
    window: WebviewWindow,
    nome: Option<String>,
    apps: Vec<AppDoPerfil>,
) -> Result<Desfecho<String>, String> {
    validar_apps_para_salvar(&apps)?;
    let pedido = Pedido {
        titulo: "Salvar perfil",
        filtro_nome: "Perfil Spawn",
        extensoes: &["json"],
        nome_sugerido: Some("perfil.spawn.json"),
    };
    let Some(caminho) = dialogos::escolher_para_salvar(&app, &window, pedido).await? else {
        return Ok(Desfecho::Cancelado);
    };
    let caminho = dialogos::garantir_extensao(caminho, ".spawn.json");
    salvar_em(&caminho, nome, apps)?;
    Ok(Desfecho::Concluido { valor: dialogos::texto_do_caminho(&caminho) })
}

/// Pergunta ao usuário qual perfil abrir (diálogo nativo aberto aqui), valida e resolve (contra
/// o catálogo). Devolve `cancelado` se o diálogo foi fechado.
#[tauri::command]
pub async fn load_profile(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Desfecho<PerfilCarregado>, String> {
    let pedido = Pedido {
        titulo: "Carregar perfil",
        filtro_nome: "Perfil Spawn",
        extensoes: &["json"],
        nome_sugerido: None,
    };
    let Some(caminho) = dialogos::escolher_para_abrir(&app, &window, pedido).await? else {
        return Ok(Desfecho::Cancelado);
    };
    let perfil = ler_arquivo(&caminho)?;
    Ok(Desfecho::Concluido { valor: resolver(&perfil) })
}

// ---- Exportação para `winget import` ------------------------------------------------------

/// Estrutura copiada de um `winget export` real (winget 1.29.380): indentação com TAB,
/// `"chave" : valor`, LF e sem quebra de linha final. Só a origem `winget` é emitida, que é
/// a única usada pelo instalador (`--source winget`).
const WINGET_SCHEMA: &str = "https://aka.ms/winget-packages.schema.2.0.json";
const WINGET_FONTE_ARGUMENTO: &str = "https://cdn.winget.microsoft.com/cache";
const WINGET_FONTE_IDENTIFICADOR: &str = "Microsoft.Winget.Source_8wekyb3d8bbwe";
const WINGET_FONTE_NOME: &str = "winget";
const WINGET_FONTE_TIPO: &str = "Microsoft.PreIndexed.Package";

fn json_texto(valor: &str) -> String {
    serde_json::to_string(valor).expect("string sempre serializa")
}

/// Gera o conteúdo no mesmo formato do `winget export`, só com os `PackageIdentifier` dados.
pub fn montar_export_winget(ids: &[String], versao_winget: &str, agora: &DataHora) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!("\t\"$schema\" : {},\n", json_texto(WINGET_SCHEMA)));
    s.push_str(&format!(
        "\t\"CreationDate\" : {},\n",
        json_texto(&agora.creation_date_winget())
    ));
    s.push_str("\t\"Sources\" : \n\t[\n\t\t{\n\t\t\t\"Packages\" : \n\t\t\t[\n");
    for (i, id) in ids.iter().enumerate() {
        s.push_str("\t\t\t\t{\n");
        s.push_str(&format!("\t\t\t\t\t\"PackageIdentifier\" : {}\n", json_texto(id)));
        s.push_str(if i + 1 == ids.len() { "\t\t\t\t}\n" } else { "\t\t\t\t},\n" });
    }
    s.push_str("\t\t\t],\n\t\t\t\"SourceDetails\" : \n\t\t\t{\n");
    s.push_str(&format!("\t\t\t\t\"Argument\" : {},\n", json_texto(WINGET_FONTE_ARGUMENTO)));
    s.push_str(&format!("\t\t\t\t\"Identifier\" : {},\n", json_texto(WINGET_FONTE_IDENTIFICADOR)));
    s.push_str(&format!("\t\t\t\t\"Name\" : {},\n", json_texto(WINGET_FONTE_NOME)));
    s.push_str(&format!("\t\t\t\t\"Type\" : {}\n", json_texto(WINGET_FONTE_TIPO)));
    s.push_str("\t\t\t}\n\t\t}\n\t],\n");
    s.push_str(&format!("\t\"WinGetVersion\" : {}\n}}", json_texto(versao_winget)));
    s
}

/// `v1.29.380` -> `1.29.380`
fn normalizar_versao_winget(saida: &str) -> String {
    saida.trim().trim_start_matches('v').to_string()
}

/// Valida os ids pedidos para exportar e remove repetidos (mantendo a ordem).
fn preparar_ids_para_exportar(winget_ids: Vec<String>) -> Result<Vec<String>, String> {
    let mut vistos = HashSet::new();
    let mut ids = Vec::new();
    for id in winget_ids {
        if !validacao::id_pacote_valido(&id) {
            return Err(format!("winget_id inválido {id:?}"));
        }
        if vistos.insert(id.clone()) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("nenhum app selecionado para exportar".into());
    }
    Ok(ids)
}

fn gravar_export(caminho: &Path, ids: &[String], versao_winget: &str) -> Result<(), String> {
    let conteudo = montar_export_winget(ids, versao_winget, &DataHora::agora_utc());
    fs::write(caminho, conteudo)
        .map_err(|e| format!("não foi possível gravar {}: {e}", caminho.display()))
}

#[derive(Debug, Serialize)]
pub struct ResumoDaExportacao {
    pub caminho: String,
    pub total: usize,
}

/// Pergunta ao usuário onde salvar (diálogo nativo aberto aqui) e gera um arquivo compatível com
/// `winget import` com os `winget_id` dados. Devolve `cancelado` se o diálogo foi fechado.
#[tauri::command]
pub async fn export_winget(
    app: AppHandle,
    window: WebviewWindow,
    winget_ids: Vec<String>,
) -> Result<Desfecho<ResumoDaExportacao>, String> {
    let ids = preparar_ids_para_exportar(winget_ids)?;
    let versao = normalizar_versao_winget(&instalador::verificar_winget().await?);
    let pedido = Pedido {
        titulo: "Exportar para winget",
        filtro_nome: "JSON",
        extensoes: &["json"],
        nome_sugerido: Some("winget-import.json"),
    };
    let Some(caminho) = dialogos::escolher_para_salvar(&app, &window, pedido).await? else {
        return Ok(Desfecho::Cancelado);
    };
    let caminho = dialogos::garantir_extensao(caminho, ".json");
    gravar_export(&caminho, &ids, &versao)?;
    Ok(Desfecho::Concluido {
        valor: ResumoDaExportacao { caminho: dialogos::texto_do_caminho(&caminho), total: ids.len() },
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perfil_json(versao: u32, winget_id: &str) -> String {
        format!(
            r#"{{"versao":{versao},"nome":"Teste","criado_em":"2026-11-01T14:00:00Z","apps":[
                {{"id":"x","nome":"X","winget_id":"{winget_id}","choco_id":null}}]}}"#
        )
    }

    #[test]
    fn perfil_valido() {
        let p = interpretar(&perfil_json(1, "Vendor.App")).unwrap();
        assert_eq!(p.apps.len(), 1);
        assert_eq!(p.apps[0].choco_id, None);
    }

    #[test]
    fn aceita_bom_e_choco_ausente() {
        let texto = "\u{feff}{\"versao\":1,\"nome\":\"n\",\"apps\":[{\"id\":\"a\",\"nome\":\"A\",\"winget_id\":\"A.B\"}]}";
        assert!(interpretar(texto).is_ok());
    }

    #[test]
    fn rejeita_versao_errada() {
        let erro = interpretar(&perfil_json(2, "Vendor.App")).unwrap_err();
        assert!(erro.contains("versão 2") && erro.contains("não é suportada"), "{erro}");
        // Mesmo que o formato futuro seja outro, o erro é de versão.
        let erro = interpretar(r#"{"versao":9,"coisa":1}"#).unwrap_err();
        assert!(erro.contains("versão 9"), "{erro}");
        assert!(interpretar(r#"{"nome":"x","apps":[]}"#).unwrap_err().contains("versao"));
    }

    #[test]
    fn rejeita_id_malicioso() {
        for ruim in ["--foo", "-e", "A B", "A.B;calc", "", "A&B", "A|B"] {
            let erro = interpretar(&perfil_json(1, ruim)).unwrap_err();
            assert!(erro.contains("winget_id inválido"), "{ruim:?} -> {erro}");
        }
        let com_choco_ruim = r#"{"versao":1,"nome":"n","apps":[{"id":"a","nome":"A","winget_id":"A.B","choco_id":"--force"}]}"#;
        assert!(interpretar(com_choco_ruim).unwrap_err().contains("choco_id inválido"));
    }

    #[test]
    fn aceita_id_com_mais() {
        assert!(interpretar(&perfil_json(1, "Notepad++.Notepad++")).is_ok());
        assert!(interpretar(&perfil_json(1, "Microsoft.VCRedist.2015+.x64")).is_ok());
    }

    #[test]
    fn limita_quantidade_de_apps() {
        let app = |i: usize| AppDoPerfil {
            id: format!("a{i}"),
            nome: "A".into(),
            winget_id: "A.B".into(),
            choco_id: None,
        };
        let mut perfil = Perfil {
            versao: 1,
            nome: "n".into(),
            criado_em: String::new(),
            apps: (0..MAX_APPS).map(app).collect(),
        };
        assert!(validar(&perfil).is_ok());
        perfil.apps.push(app(MAX_APPS));
        assert!(validar(&perfil).unwrap_err().contains("limite"));
    }

    #[test]
    fn json_quebrado_e_campos_faltando() {
        assert!(interpretar("{").unwrap_err().contains("JSON inválido"));
        let erro = interpretar(r#"{"versao":1,"nome":"n"}"#).unwrap_err();
        assert!(erro.contains("apps"), "{erro}");
    }

    #[test]
    fn resolve_catalogo_e_customizados() {
        let catalogo = vec![AppDoCatalogo {
            id: "git".into(),
            nome: "Git".into(),
            winget_id: "Git.Git".into(),
            choco_id: Some("git".into()),
        }];
        let perfil = Perfil {
            versao: 1,
            nome: "n".into(),
            criado_em: String::new(),
            apps: vec![
                // Id conhecido, com dados antigos no perfil: vale o catálogo.
                AppDoPerfil { id: "git".into(), nome: "Git antigo".into(), winget_id: "Velho.Git".into(), choco_id: None },
                AppDoPerfil { id: "outro".into(), nome: "Outro".into(), winget_id: "Vendor.Outro".into(), choco_id: Some("outro".into()) },
                // Duplicado: ignorado.
                AppDoPerfil { id: "git".into(), nome: "Git".into(), winget_id: "Git.Git".into(), choco_id: None },
            ],
        };
        let r = resolver_com(&perfil, &catalogo);
        assert_eq!(r.apps.len(), 2);
        assert_eq!(r.apps[0].winget_id, "Git.Git");
        assert_eq!(r.apps[0].nome, "Git");
        assert!(!r.apps[0].customizado);
        assert_eq!(r.apps[1].winget_id, "Vendor.Outro");
        assert!(r.apps[1].customizado);
    }

    #[test]
    fn catalogo_embutido_e_valido() {
        let catalogo = catalogo_embutido();
        assert!(!catalogo.is_empty());
        let mut ids = HashSet::new();
        for app in catalogo {
            validacao::validar_ids(&app.id, &app.id, &app.winget_id, app.choco_id.as_deref())
                .unwrap();
            assert!(ids.insert(&app.id), "id repetido no catálogo: {}", app.id);
        }
    }

    #[test]
    fn salvar_e_carregar_de_volta() {
        let pasta = std::env::temp_dir().join(format!("spawn-teste-perfil-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("meu setup.spawn.json");
        let apps = vec![AppDoPerfil {
            id: "npp".into(),
            nome: "Notepad++".into(),
            winget_id: "Notepad++.Notepad++".into(),
            choco_id: Some("notepadplusplus".into()),
        }];
        salvar_em(&arquivo, None, apps.clone()).unwrap();
        let lido = ler_arquivo(&arquivo).unwrap();
        assert_eq!(lido.nome, "meu setup");
        assert_eq!(lido.apps, apps);
        assert!(lido.criado_em.ends_with('Z') && lido.criado_em.len() == 20);

        // Perfil adulterado com id malicioso é rejeitado ao carregar.
        let texto = fs::read_to_string(&arquivo).unwrap().replace("Notepad++.Notepad++", "--foo");
        fs::write(&arquivo, texto).unwrap();
        assert!(ler_arquivo(&arquivo).unwrap_err().contains("winget_id inválido"));
        assert!(ler_arquivo(&pasta.join("nao-existe.json")).is_err());
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn perfil_legado_dexkit_continua_abrindo() {
        assert_eq!(nome_pelo_arquivo(Path::new(r"C:\x\meu.spawn.json")), "meu");
        assert_eq!(nome_pelo_arquivo(Path::new(r"C:\x\meu.dexkit.json")), "meu");
        assert_eq!(nome_pelo_arquivo(Path::new(r"C:\x\meu.json")), "meu");
        assert_eq!(nome_pelo_arquivo(Path::new(r"C:\x\.spawn.json")), "Perfil");

        // Arquivo .dexkit.json salvo pela versão antiga: mesmo formato (versão 1), carrega igual.
        let pasta = std::env::temp_dir().join(format!("spawn-teste-legado-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("antigo.dexkit.json");
        let apps = vec![AppDoPerfil { id: "vlc".into(), nome: "VLC".into(), winget_id: "VideoLAN.VLC".into(), choco_id: None }];
        salvar_em(&arquivo, None, apps.clone()).unwrap();
        let lido = ler_arquivo(&arquivo).unwrap();
        assert_eq!(lido.nome, "antigo");
        assert_eq!(lido.versao, VERSAO_SUPORTADA);
        assert_eq!(lido.apps, apps);
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn app_da_busca_volta_do_perfil_como_customizado() {
        // Chave `winget:<id>` (apps adicionados pela busca): o `:` só vale nesse prefixo.
        let pasta = std::env::temp_dir().join(format!("spawn-teste-busca-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("busca.spawn.json");
        let apps = vec![
            AppDoPerfil { id: "vlc".into(), nome: "VLC antigo".into(), winget_id: "Velho.VLC".into(), choco_id: None },
            AppDoPerfil {
                id: "winget:CrySer66.JellyfinVlcBridge".into(),
                nome: "Jellyfin VLC Bridge".into(),
                winget_id: "CrySer66.JellyfinVlcBridge".into(),
                choco_id: None,
            },
        ];
        salvar_em(&arquivo, Some("Com busca".into()), apps).unwrap();
        let carregado = resolver(&ler_arquivo(&arquivo).unwrap());
        assert_eq!(carregado.apps.len(), 2);
        // Id do catálogo: vale o catálogo (winget_id atual), não o gravado no perfil.
        assert_eq!(carregado.apps[0].winget_id, "VideoLAN.VLC");
        assert!(!carregado.apps[0].customizado);
        // Chave da busca: fora do catálogo, mantém os dados do perfil.
        assert_eq!(carregado.apps[1].id, "winget:CrySer66.JellyfinVlcBridge");
        assert_eq!(carregado.apps[1].winget_id, "CrySer66.JellyfinVlcBridge");
        assert!(carregado.apps[1].customizado);

        // Chave com prefixo e id malicioso continua rejeitada.
        let texto = fs::read_to_string(&arquivo).unwrap().replace("winget:CrySer66", "winget:--foo");
        fs::write(&arquivo, texto).unwrap();
        assert!(ler_arquivo(&arquivo).unwrap_err().contains("id inválido"));
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn salvar_nao_grava_perfil_invalido() {
        let arquivo = std::env::temp_dir().join(format!("spawn-invalido-{}.json", std::process::id()));
        let apps = vec![AppDoPerfil { id: "x".into(), nome: "X".into(), winget_id: "--foo".into(), choco_id: None }];
        assert!(salvar_em(&arquivo, None, apps).is_err());
        assert!(!arquivo.exists());
    }

    #[test]
    fn export_winget_tem_o_formato_do_winget_export() {
        let agora = DataHora::de_unix_milis(1_730_642_538_279);
        let ids = vec!["Git.Git".to_string(), "Notepad++.Notepad++".to_string()];
        let texto = montar_export_winget(&ids, "1.29.380", &agora);
        let esperado = concat!(
            "{\n",
            "\t\"$schema\" : \"https://aka.ms/winget-packages.schema.2.0.json\",\n",
            "\t\"CreationDate\" : \"2024-11-03T14:02:18.279-00:00\",\n",
            "\t\"Sources\" : \n",
            "\t[\n",
            "\t\t{\n",
            "\t\t\t\"Packages\" : \n",
            "\t\t\t[\n",
            "\t\t\t\t{\n",
            "\t\t\t\t\t\"PackageIdentifier\" : \"Git.Git\"\n",
            "\t\t\t\t},\n",
            "\t\t\t\t{\n",
            "\t\t\t\t\t\"PackageIdentifier\" : \"Notepad++.Notepad++\"\n",
            "\t\t\t\t}\n",
            "\t\t\t],\n",
            "\t\t\t\"SourceDetails\" : \n",
            "\t\t\t{\n",
            "\t\t\t\t\"Argument\" : \"https://cdn.winget.microsoft.com/cache\",\n",
            "\t\t\t\t\"Identifier\" : \"Microsoft.Winget.Source_8wekyb3d8bbwe\",\n",
            "\t\t\t\t\"Name\" : \"winget\",\n",
            "\t\t\t\t\"Type\" : \"Microsoft.PreIndexed.Package\"\n",
            "\t\t\t}\n",
            "\t\t}\n",
            "\t],\n",
            "\t\"WinGetVersion\" : \"1.29.380\"\n",
            "}"
        );
        assert_eq!(texto, esperado);
        // E continua sendo JSON válido com a estrutura esperada pelo `winget import`.
        let v: serde_json::Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(v["Sources"][0]["Packages"][1]["PackageIdentifier"], "Notepad++.Notepad++");
        assert_eq!(v["Sources"][0]["SourceDetails"]["Name"], "winget");
    }

    #[test]
    fn valida_os_apps_antes_de_abrir_o_dialogo() {
        let ok = AppDoPerfil { id: "x".into(), nome: "X".into(), winget_id: "A.B".into(), choco_id: None };
        assert!(validar_apps_para_salvar(&[ok.clone()]).is_ok());
        let ruim = AppDoPerfil { winget_id: "--foo".into(), ..ok };
        assert!(validar_apps_para_salvar(&[ruim]).unwrap_err().contains("winget_id inválido"));
    }

    #[test]
    fn prepara_ids_para_exportar() {
        let ids = preparar_ids_para_exportar(vec!["A.B".into(), "C.D".into(), "A.B".into()]).unwrap();
        assert_eq!(ids, ["A.B", "C.D"]);
        assert!(preparar_ids_para_exportar(vec![]).unwrap_err().contains("nenhum app"));
        assert!(preparar_ids_para_exportar(vec!["A.B".into(), "--foo".into()]).is_err());
        assert!(preparar_ids_para_exportar(vec!["Notepad++.Notepad++".into()]).is_ok());
    }

    #[test]
    fn grava_o_export_no_caminho_dado() {
        let arquivo = std::env::temp_dir().join(format!("spawn-export-{}.json", std::process::id()));
        gravar_export(&arquivo, &["Git.Git".to_string()], "1.29.380").unwrap();
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&arquivo).unwrap()).unwrap();
        assert_eq!(v["Sources"][0]["Packages"][0]["PackageIdentifier"], "Git.Git");
        assert_eq!(v["WinGetVersion"], "1.29.380");
        let _ = fs::remove_file(&arquivo);
        // Pasta inexistente: erro claro em vez de pânico.
        let ruim = std::env::temp_dir().join("spawn-pasta-inexistente").join("x.json");
        assert!(gravar_export(&ruim, &["Git.Git".to_string()], "1").unwrap_err().contains("não foi possível gravar"));
    }

    #[test]
    fn normaliza_versao_do_winget() {
        assert_eq!(normalizar_versao_winget("v1.29.380\r\n"), "1.29.380");
    }
}
