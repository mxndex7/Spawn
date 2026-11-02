//! Bulk Crap Uninstaller (BCU): localização, download com versão e hash fixos, conferência dos
//! arquivos e as chamadas **de leitura** do `BCU-console` (listagem e dry-run). Quem desinstala
//! é a janela do próprio BCU, aberta pelo `uninstall.rs`. Evidências em `docs/bcu-spike.md`.

use crate::runner;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const VERSAO: &str = "6.3.0";
pub const NOME_ZIP: &str = "BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip";
pub const URL_ZIP: &str = "https://github.com/BCUninstaller/Bulk-Crap-Uninstaller/releases/download/v6.3/BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip";
/// SHA-256 do zip, conferido na Fase 0 contra o `digest` da API do GitHub.
pub const SHA256_ZIP: &str = "4bfa602517b0cd4e81519ae12f4fdb087625aa93f2fed5c99f5c049117ce5c17";
const TAMANHO_ZIP: usize = 12_362_694;

/// Hash de cada arquivo do zip. O exe do BCU não é assinado e roda elevado (o Dex WinKit roda
/// como administrador), então a pasta inteira é conferida antes de cada uso: um DLL trocado ou
/// acrescentado por outro processo do usuário seria carregado com privilégio de administrador.
const MANIFESTO: &str = include_str!("bcu-6.3.0.sha256");

pub const CONSOLE: &str = "BCU-console.exe";
pub const GUI: &str = "BCUninstaller.exe";

/// Arquivos extras tolerados na pasta (o BCU pode gravar configurações e logs ao lado do exe).
/// Qualquer outro arquivo fora do manifesto (dll, exe, json...) impede o uso.
const EXTENSOES_EXTRAS_TOLERADAS: &[&str] = &["log", "txt", "xml", "settings", "config", "bcul"];

const LIMITE_DOWNLOAD: Duration = Duration::from_secs(10 * 60);
const LIMITE_EXTRACAO: Duration = Duration::from_secs(2 * 60);
/// `list` levou 11-35 s na máquina do spike.
const LIMITE_LEITURA: Duration = Duration::from_secs(5 * 60);

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `Err` com os dois valores quando o hash não confere.
pub fn conferir_sha256(bytes: &[u8], esperado: &str) -> Result<(), String> {
    let obtido = sha256_hex(bytes);
    if obtido.eq_ignore_ascii_case(esperado) {
        Ok(())
    } else {
        Err(format!("SHA-256 divergente: esperado {esperado}, obtido {obtido}"))
    }
}

/// Caminho relativo (com `/`) -> SHA-256.
pub fn interpretar_manifesto(texto: &str) -> Result<BTreeMap<String, String>, String> {
    let mut arquivos = BTreeMap::new();
    for linha in texto.lines().map(str::trim) {
        if linha.is_empty() || linha.starts_with('#') {
            continue;
        }
        let (hash, caminho) = linha
            .split_once(' ')
            .ok_or_else(|| format!("linha inválida no manifesto: {linha}"))?;
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("hash inválido no manifesto: {linha}"));
        }
        arquivos.insert(caminho.to_ascii_lowercase(), hash.to_ascii_lowercase());
    }
    Ok(arquivos)
}

fn arquivos_da_pasta(raiz: &Path, pasta: &Path, saida: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    let entradas = fs::read_dir(pasta).map_err(|e| format!("não foi possível ler {}: {e}", pasta.display()))?;
    for entrada in entradas {
        let entrada = entrada.map_err(|e| format!("erro ao ler {}: {e}", pasta.display()))?;
        let caminho = entrada.path();
        let tipo = entrada.file_type().map_err(|e| format!("erro ao ler {}: {e}", caminho.display()))?;
        if tipo.is_dir() {
            arquivos_da_pasta(raiz, &caminho, saida)?;
        } else {
            let relativo = caminho
                .strip_prefix(raiz)
                .map_err(|_| format!("caminho fora da pasta: {}", caminho.display()))?
                .to_string_lossy()
                .replace('\\', "/");
            saida.push((relativo, caminho));
        }
    }
    Ok(())
}

/// Confere a pasta contra o manifesto: todo arquivo listado precisa existir com o hash certo, e
/// arquivos a mais só são aceitos com extensão não executável (`EXTENSOES_EXTRAS_TOLERADAS`).
pub fn verificar_pasta(pasta: &Path, manifesto: &BTreeMap<String, String>) -> Result<(), String> {
    let mut encontrados = Vec::new();
    arquivos_da_pasta(pasta, pasta, &mut encontrados)?;
    let mut vistos = 0usize;
    for (relativo, caminho) in &encontrados {
        match manifesto.get(&relativo.to_ascii_lowercase()) {
            Some(esperado) => {
                let bytes = fs::read(caminho).map_err(|e| format!("não foi possível ler {relativo}: {e}"))?;
                conferir_sha256(&bytes, esperado).map_err(|e| format!("{relativo}: {e}"))?;
                vistos += 1;
            }
            None => {
                let extensao = Path::new(relativo)
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if !EXTENSOES_EXTRAS_TOLERADAS.contains(&extensao.as_str()) {
                    return Err(format!("arquivo inesperado na pasta do BCU: {relativo}"));
                }
            }
        }
    }
    if vistos != manifesto.len() {
        let faltando: Vec<&str> = manifesto
            .keys()
            .filter(|k| !encontrados.iter().any(|(r, _)| r.eq_ignore_ascii_case(k)))
            .map(String::as_str)
            .take(5)
            .collect();
        return Err(format!("arquivos do BCU faltando: {}", faltando.join(", ")));
    }
    Ok(())
}

fn manifesto() -> BTreeMap<String, String> {
    interpretar_manifesto(MANIFESTO).expect("manifesto embutido do BCU é válido (testado)")
}

/// Uma cópia do BCU já conferida contra o manifesto.
#[derive(Debug, Clone)]
pub struct Bcu {
    pub pasta: PathBuf,
}

impl Bcu {
    pub fn console(&self) -> PathBuf {
        self.pasta.join(CONSOLE)
    }

    /// Repete a conferência (chamada logo antes de abrir a janela do BCU).
    pub fn reconferir(&self) -> Result<(), String> {
        verificar_pasta(&self.pasta, &manifesto())
    }
}

/// `<pasta do exe>\tools\bcu\` (cópia distribuída junto do app).
pub fn pasta_junto_ao_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("tools").join("bcu"))
}

fn base_local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("DexWinKit")
        .join("tools")
        .join("bcu")
}

/// `%LOCALAPPDATA%\DexWinKit\tools\bcu\<versão>\` (cópia baixada pelo app).
pub fn pasta_local() -> PathBuf {
    base_local().join(VERSAO)
}

/// Procura o BCU (primeiro junto ao exe, depois em `%LOCALAPPDATA%`) e confere os arquivos.
/// `Ok(None)` = não há cópia; `Err` = há uma cópia, mas ela não confere (não cai para a outra,
/// para não esconder uma pasta adulterada).
pub fn localizar() -> Result<Option<Bcu>, String> {
    for pasta in pasta_junto_ao_exe().into_iter().chain([pasta_local()]) {
        if pasta.join(CONSOLE).is_file() {
            verificar_pasta(&pasta, &manifesto())
                .map_err(|e| format!("a cópia do BCU em {} não confere: {e}", pasta.display()))?;
            return Ok(Some(Bcu { pasta }));
        }
    }
    Ok(None)
}

fn programa_do_sistema(nome: &str) -> PathBuf {
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    raiz.join("System32").join(nome)
}

pub fn curl() -> PathBuf {
    programa_do_sistema("curl.exe")
}

fn tar() -> PathBuf {
    programa_do_sistema("tar.exe")
}

pub fn argumentos_download() -> Vec<String> {
    [
        "-fsSL",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
        "50000000",
        URL_ZIP,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn texto_do_erro(bytes: &[u8]) -> String {
    let texto = String::from_utf8_lossy(bytes);
    let linhas: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    linhas[linhas.len().saturating_sub(5)..].join(" | ")
}

/// Baixa o zip (ou reaproveita o que já foi baixado), confere o SHA-256 **antes** de gravar,
/// extrai numa pasta temporária, confere cada arquivo e só então a renomeia para a pasta final.
/// Nada é apagado: se algo falhar, a pasta temporária fica para inspeção.
pub async fn baixar(registrar: &(dyn Fn(&str) + Sync)) -> Result<Bcu, String> {
    let base = base_local();
    fs::create_dir_all(&base).map_err(|e| format!("não foi possível criar {}: {e}", base.display()))?;
    let zip = base.join(NOME_ZIP);

    let ja_baixado = fs::read(&zip).ok().filter(|b| conferir_sha256(b, SHA256_ZIP).is_ok());
    if ja_baixado.is_some() {
        registrar(&format!("zip do BCU já baixado e conferido: {}", zip.display()));
    } else {
        registrar(&format!("baixando {URL_ZIP}"));
        let c = runner::capturar(&curl().to_string_lossy(), &argumentos_download(), LIMITE_DOWNLOAD).await?;
        if c.expirou {
            return Err("o download do BCU excedeu o tempo limite".into());
        }
        if c.codigo != Some(0) {
            return Err(format!("o download do BCU falhou (curl {:?}): {}", c.codigo, texto_do_erro(&c.erro)));
        }
        if c.saida.len() != TAMANHO_ZIP {
            return Err(format!(
                "o zip do BCU veio com {} bytes; esperado {TAMANHO_ZIP}",
                c.saida.len()
            ));
        }
        conferir_sha256(&c.saida, SHA256_ZIP).map_err(|e| format!("download do BCU abortado: {e}"))?;
        fs::write(&zip, &c.saida).map_err(|e| format!("não foi possível gravar {}: {e}", zip.display()))?;
        registrar(&format!("zip conferido (SHA-256 {SHA256_ZIP}) e gravado em {}", zip.display()));
    }

    let temporaria = base.join(format!(
        "{VERSAO}.extraindo-{}",
        crate::tempo::DataHora::agora_local().para_arquivo()
    ));
    fs::create_dir_all(&temporaria)
        .map_err(|e| format!("não foi possível criar {}: {e}", temporaria.display()))?;
    // O tar do Windows (bsdtar) recusa caminhos absolutos e com `..` sem `-P`.
    let args = vec![
        "-xf".to_string(),
        zip.to_string_lossy().into_owned(),
        "-C".to_string(),
        temporaria.to_string_lossy().into_owned(),
    ];
    let c = runner::capturar(&tar().to_string_lossy(), &args, LIMITE_EXTRACAO).await?;
    if c.expirou || c.codigo != Some(0) {
        return Err(format!(
            "falha ao extrair o BCU em {} (tar {:?}): {}",
            temporaria.display(),
            c.codigo,
            texto_do_erro(&c.erro)
        ));
    }
    verificar_pasta(&temporaria, &manifesto())
        .map_err(|e| format!("o BCU extraído em {} não confere: {e}", temporaria.display()))?;

    let final_ = pasta_local();
    fs::rename(&temporaria, &final_).map_err(|e| {
        format!(
            "não foi possível mover {} para {}: {e}. Se a pasta de destino já existir incompleta, remova-a manualmente.",
            temporaria.display(),
            final_.display()
        )
    })?;
    registrar(&format!("BCU {VERSAO} pronto em {}", final_.display()));
    Ok(Bcu { pasta: final_ })
}

/// O zip é dependente de framework: precisa de `Microsoft.NETCore.App` e
/// `Microsoft.WindowsDesktop.App` 8.0.x (sem `rollForward`, .NET 9/10 não servem).
pub fn runtime_8_em(raiz_dotnet: &Path) -> bool {
    let tem_8 = |framework: &str| {
        fs::read_dir(raiz_dotnet.join("shared").join(framework))
            .map(|entradas| {
                entradas
                    .flatten()
                    .any(|e| e.path().is_dir() && e.file_name().to_string_lossy().starts_with("8."))
            })
            .unwrap_or(false)
    };
    tem_8("Microsoft.NETCore.App") && tem_8("Microsoft.WindowsDesktop.App")
}

/// Lugares onde o apphost procura o .NET: `DOTNET_ROOT`, o local registrado pelo instalador
/// do .NET e `%ProgramFiles%\dotnet`.
pub fn runtime_desktop_8_presente() -> bool {
    let mut raizes: Vec<PathBuf> = Vec::new();
    if let Some(r) = std::env::var_os("DOTNET_ROOT") {
        raizes.push(r.into());
    }
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};
        // O instalador grava essa chave na visão de 32 bits.
        if let Ok(k) = winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SOFTWARE\dotnet\Setup\InstalledVersions\x64", KEY_READ | KEY_WOW64_32KEY)
        {
            if let Ok(local) = k.get_value::<String, _>("InstallLocation") {
                raizes.push(local.into());
            }
        }
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        raizes.push(PathBuf::from(pf).join("dotnet"));
    }
    raizes.iter().any(|r| runtime_8_em(r))
}

/// Campos do `list /F=json` usados para conferir a seleção.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct AppBcu {
    pub display_name: Option<String>,
    pub registry_key_name: Option<String>,
    pub registry_path: Option<String>,
}

pub fn interpretar_lista_json(bytes: &[u8]) -> Result<Vec<AppBcu>, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("JSON do BCU inválido: {e}"))
}

pub fn argumentos_lista() -> Vec<String> {
    vec!["list".into(), "/F=json".into()]
}

/// Dry-run do BCU: `/N` simula (o desinstalador nunca é iniciado) e `/F=json` deixa a saída
/// em UTF-8 no stderr. Sem `/U` e sem `/J`.
pub fn argumentos_pre_checagem(bcul: &Path) -> Vec<String> {
    vec![
        "uninstall".into(),
        bcul.to_string_lossy().into_owned(),
        "/N".into(),
        "/F=json".into(),
    ]
}

/// Desinstalação direta (etapa 2): `/U` dispensa as confirmações (sem ele o console chama
/// `ReadKey`, que quebra com o stdin redirecionado), `/Q` prefere o desinstalador silencioso e
/// `/F=json` deixa as mensagens em UTF-8 no stderr. **Nunca `/J`**: restos só com revisão, na janela.
pub fn argumentos_desinstalacao_direta(bcul: &Path) -> Vec<String> {
    vec![
        "uninstall".into(),
        bcul.to_string_lossy().into_owned(),
        "/U".into(),
        "/Q".into(),
        "/F=json".into(),
    ]
}

/// Linha de comando para mostrar no log/plano (aspas só onde há espaço).
pub fn linha_de_comando(programa: &Path, args: &[String]) -> String {
    let aspas = |s: &str| if s.contains(' ') { format!("\"{s}\"") } else { s.to_string() };
    let mut partes = vec![aspas(&programa.to_string_lossy())];
    partes.extend(args.iter().map(|a| aspas(a)));
    partes.join(" ")
}

/// Executa um comando de leitura do console e devolve (código, stdout, stderr).
async fn ler_console(bcu: &Bcu, args: &[String]) -> Result<(Option<i32>, Vec<u8>, String), String> {
    let c = runner::capturar(&bcu.console().to_string_lossy(), args, LIMITE_LEITURA).await?;
    if c.expirou {
        return Err("o BCU-console excedeu o tempo limite".into());
    }
    Ok((c.codigo, c.saida, String::from_utf8_lossy(&c.erro).into_owned()))
}

pub async fn listar(bcu: &Bcu) -> Result<Vec<AppBcu>, String> {
    let (codigo, saida, erro) = ler_console(bcu, &argumentos_lista()).await?;
    if codigo != Some(0) {
        return Err(format!("BCU-console list saiu com {codigo:?}: {}", texto_do_erro(erro.as_bytes())));
    }
    interpretar_lista_json(&saida)
}

/// Resultado do dry-run, lido da linha "N application(s) were matched by the list: a; b".
#[derive(Debug, PartialEq, Eq)]
pub enum PreChecagem {
    Casou { quantidade: usize, nomes: Vec<String> },
    NenhumCasou,
}

const MARCA_CASOU: &str = " application(s) were matched by the list: ";
const MARCA_NENHUM: &str = "No applications matched the supplied uninstall list.";

pub fn interpretar_pre_checagem(saida: &str) -> Result<PreChecagem, String> {
    for linha in saida.lines().map(str::trim) {
        if linha == MARCA_NENHUM {
            return Ok(PreChecagem::NenhumCasou);
        }
        if let Some((n, nomes)) = linha.split_once(MARCA_CASOU) {
            let quantidade = n
                .trim()
                .parse()
                .map_err(|_| format!("quantidade ilegível na saída do BCU: {linha}"))?;
            let nomes = nomes.split("; ").map(str::to_string).collect();
            return Ok(PreChecagem::Casou { quantidade, nomes });
        }
    }
    Err("a saída do dry-run do BCU não tem a linha de correspondência esperada".into())
}

pub async fn pre_checar(bcu: &Bcu, bcul: &Path) -> Result<(PreChecagem, String), String> {
    let (codigo, _, erro) = ler_console(bcu, &argumentos_pre_checagem(bcul)).await?;
    // 0 = casou; 1 = nada casou (ou argumento inválido; a linha decide).
    if !matches!(codigo, Some(0) | Some(1)) {
        return Err(format!("dry-run do BCU saiu com {codigo:?}: {}", texto_do_erro(erro.as_bytes())));
    }
    Ok((interpretar_pre_checagem(&erro)?, erro))
}

/// Falha fechada: só passa se o BCU casou **exatamente** os nomes esperados (como multiconjunto).
/// Um nome com "; " quebra a divisão e também faz a conferência falhar.
pub fn conferir_conjunto(esperados: &[String], obtido: &PreChecagem) -> Result<(), String> {
    match obtido {
        PreChecagem::NenhumCasou => Err("o BCU não encontrou nenhum dos apps selecionados".into()),
        PreChecagem::Casou { quantidade, nomes } => {
            let mut a: Vec<&str> = esperados.iter().map(String::as_str).collect();
            let mut b: Vec<&str> = nomes.iter().map(String::as_str).collect();
            a.sort_unstable();
            b.sort_unstable();
            if *quantidade == esperados.len() && a == b {
                Ok(())
            } else {
                Err(format!(
                    "o BCU casou um conjunto diferente do selecionado. Esperado ({}): {}. BCU ({quantidade}): {}",
                    esperados.len(),
                    a.join("; "),
                    b.join("; ")
                ))
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sha256_de_vetor_conhecido() {
        // FIPS 180-2, "abc".
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_confere_e_diverge() {
        let esperado = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(conferir_sha256(b"abc", esperado).is_ok());
        assert!(conferir_sha256(b"abc", &esperado.to_uppercase()).is_ok());
        let erro = conferir_sha256(b"abd", esperado).unwrap_err();
        assert!(erro.contains("divergente") && erro.contains(esperado), "{erro}");
    }

    #[test]
    fn manifesto_embutido_e_valido() {
        let m = manifesto();
        assert_eq!(m.len(), 221);
        for arquivo in ["bcu-console.exe", "bcuninstaller.exe", "uninstalltools.dll", "licence.txt"] {
            assert!(m.contains_key(arquivo), "{arquivo} fora do manifesto");
        }
        assert_eq!(m["bcu-console.exe"], "c701431e453e9115407c21fb2435759fbb8aca814b67c3277dbb2d630098ea59");
    }

    #[test]
    fn manifesto_rejeita_linha_ruim() {
        assert!(interpretar_manifesto("xyz arquivo.dll").is_err());
        assert!(interpretar_manifesto("semespaco").is_err());
        assert!(interpretar_manifesto("# comentário\n\n").unwrap().is_empty());
    }

    /// Pasta temporária com arquivos falsos, removida ao final do teste.
    struct PastaDeTeste(PathBuf);

    impl PastaDeTeste {
        fn nova(nome: &str) -> Self {
            let p = std::env::temp_dir().join(format!("dexkit-teste-bcu-{nome}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(p.join("sub")).unwrap();
            fs::write(p.join("a.exe"), b"abc").unwrap();
            fs::write(p.join("sub").join("b.dll"), b"").unwrap();
            Self(p)
        }
    }

    impl Drop for PastaDeTeste {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn manifesto_de_teste() -> BTreeMap<String, String> {
        interpretar_manifesto(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad a.exe\n\
             e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 sub/b.dll\n",
        )
        .unwrap()
    }

    #[test]
    fn pasta_que_confere() {
        let p = PastaDeTeste::nova("ok");
        fs::write(p.0.join("BCUninstaller.settings"), b"x").unwrap();
        assert_eq!(verificar_pasta(&p.0, &manifesto_de_teste()), Ok(()));
    }

    #[test]
    fn pasta_com_arquivo_alterado() {
        let p = PastaDeTeste::nova("alterado");
        fs::write(p.0.join("sub").join("b.dll"), b"malicioso").unwrap();
        let erro = verificar_pasta(&p.0, &manifesto_de_teste()).unwrap_err();
        assert!(erro.contains("sub/b.dll") && erro.contains("divergente"), "{erro}");
    }

    #[test]
    fn pasta_com_dll_a_mais_ou_faltando() {
        let p = PastaDeTeste::nova("extra");
        fs::write(p.0.join("version.dll"), b"x").unwrap();
        let erro = verificar_pasta(&p.0, &manifesto_de_teste()).unwrap_err();
        assert!(erro.contains("inesperado") && erro.contains("version.dll"), "{erro}");

        let p = PastaDeTeste::nova("faltando");
        fs::remove_file(p.0.join("a.exe")).unwrap();
        let erro = verificar_pasta(&p.0, &manifesto_de_teste()).unwrap_err();
        assert!(erro.contains("faltando") && erro.contains("a.exe"), "{erro}");
    }

    #[test]
    fn detecta_runtime_8() {
        let p = PastaDeTeste::nova("dotnet");
        assert!(!runtime_8_em(&p.0));
        fs::create_dir_all(p.0.join("shared/Microsoft.NETCore.App/8.0.12")).unwrap();
        assert!(!runtime_8_em(&p.0), "falta o WindowsDesktop");
        fs::create_dir_all(p.0.join("shared/Microsoft.WindowsDesktop.App/10.0.1")).unwrap();
        assert!(!runtime_8_em(&p.0), "o 10 não serve sem rollForward");
        fs::create_dir_all(p.0.join("shared/Microsoft.WindowsDesktop.App/8.0.33")).unwrap();
        assert!(runtime_8_em(&p.0));
    }

    #[test]
    fn interpreta_lista_json_do_bcu() {
        let json = br#"[{"DisplayName":"7-Zip 24.09 (x64)","RegistryKeyName":"7-Zip","RegistryPath":"HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\7-Zip","IsProtected":false},
                         {"DisplayName":"Loja","RegistryKeyName":null,"RegistryPath":null}]"#;
        let apps = interpretar_lista_json(json).unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].registry_key_name.as_deref(), Some("7-Zip"));
        assert!(apps[1].registry_path.is_none());
        assert!(interpretar_lista_json(b"nao json").is_err());
    }

    #[test]
    fn interpreta_saida_do_dry_run() {
        // Trecho real (stderr) da Fase 0.
        let nenhum = "BCU-console, Version=6.3.0.0\n\nDRY RUN: Nothing will be uninstalled\nFound 329 applications.\nNo applications matched the supplied uninstall list.\n";
        assert_eq!(interpretar_pre_checagem(nenhum), Ok(PreChecagem::NenhumCasou));
        // Formato de `Program.cs:307`.
        let casou = "Found 329 applications.\r\n2 application(s) were matched by the list: 7-Zip 24.09 (x64); Notepad++ (64-bit x64)\r\nDry run finished.";
        assert_eq!(
            interpretar_pre_checagem(casou),
            Ok(PreChecagem::Casou {
                quantidade: 2,
                nomes: vec!["7-Zip 24.09 (x64)".into(), "Notepad++ (64-bit x64)".into()]
            })
        );
        assert!(interpretar_pre_checagem("Encountered an unexpected error!").is_err());
    }

    #[test]
    fn conjunto_precisa_ser_exato() {
        let esperados = vec!["B".to_string(), "A".to_string()];
        let ok = PreChecagem::Casou { quantidade: 2, nomes: vec!["A".into(), "B".into()] };
        assert_eq!(conferir_conjunto(&esperados, &ok), Ok(()));
        let a_mais = PreChecagem::Casou { quantidade: 3, nomes: vec!["A".into(), "B".into(), "C".into()] };
        assert!(conferir_conjunto(&esperados, &a_mais).is_err());
        let trocado = PreChecagem::Casou { quantidade: 2, nomes: vec!["A".into(), "X".into()] };
        assert!(conferir_conjunto(&esperados, &trocado).is_err());
        let contagem_errada = PreChecagem::Casou { quantidade: 1, nomes: vec!["A".into(), "B".into()] };
        assert!(conferir_conjunto(&esperados, &contagem_errada).is_err());
        assert!(conferir_conjunto(&esperados, &PreChecagem::NenhumCasou).is_err());
        // Nome com "; " é dividido em dois e a conferência falha (fechada).
        let com_ponto_virgula = vec!["A; B".to_string()];
        let partido = PreChecagem::Casou { quantidade: 1, nomes: vec!["A".into(), "B".into()] };
        assert!(conferir_conjunto(&com_ponto_virgula, &partido).is_err());
    }

    #[test]
    fn argumentos_nunca_desinstalam_de_verdade() {
        let args = argumentos_pre_checagem(Path::new(r"C:\x y\lista.bcul"));
        assert_eq!(args, ["uninstall", r"C:\x y\lista.bcul", "/N", "/F=json"]);
        assert!(!args.iter().any(|a| a.eq_ignore_ascii_case("/U") || a.to_ascii_uppercase().starts_with("/J")));
        assert_eq!(
            linha_de_comando(Path::new(r"C:\t\BCU-console.exe"), &args),
            r#"C:\t\BCU-console.exe uninstall "C:\x y\lista.bcul" /N /F=json"#
        );
        assert!(argumentos_download().iter().any(|a| a == URL_ZIP));
    }

    #[test]
    fn desinstalacao_direta_nunca_limpa_restos() {
        let args = argumentos_desinstalacao_direta(Path::new(r"C:\x\lista.bcul"));
        assert_eq!(args, ["uninstall", r"C:\x\lista.bcul", "/U", "/Q", "/F=json"]);
        assert!(!args.iter().any(|a| a.to_ascii_uppercase().starts_with("/J")));
        assert!(!args.iter().any(|a| a.eq_ignore_ascii_case("/N")), "não é simulação");
    }
}
