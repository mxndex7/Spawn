//! Desinstalador (etapa 1): lista os apps das chaves `Uninstall` do registro, marca os protegidos,
//! gera a lista `.bcul` do BCU, confere a seleção com o dry-run do BCU, cria o ponto de
//! restauração e abre a **janela do BCU** filtrada nos apps (ela não os marca: o usuário marca).
//! Quem desinstala e revisa os restos é o usuário, no BCU. Nenhum código daqui remove arquivos ou chaves; o resultado é conferido
//! relendo o registro (o código de saída do BCU não serve para isso, ver `docs/bcu-spike.md`).

use crate::bcu::{self, Bcu};
use crate::log::Logger;
use crate::restauracao::{self, Ponto};
use crate::tempo::DataHora;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

// ---------------------------------------------------------------------------------------------
// Registro

/// As três chaves `Uninstall` lidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Raiz {
    Hklm64,
    Hklm32,
    Hkcu,
}

const SUBCHAVE_UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const SUBCHAVE_UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

impl Raiz {
    /// Ordem de preferência quando o mesmo app aparece em mais de uma raiz.
    pub const TODAS: [Raiz; 3] = [Raiz::Hklm64, Raiz::Hklm32, Raiz::Hkcu];

    fn prefixo(self) -> &'static str {
        match self {
            Raiz::Hklm64 => "hklm64",
            Raiz::Hklm32 => "hklm32",
            Raiz::Hkcu => "hkcu",
        }
    }

    fn de_prefixo(p: &str) -> Option<Self> {
        Raiz::TODAS.into_iter().find(|r| r.prefixo() == p)
    }

    /// Caminho completo, no mesmo formato do `RegistryPath` do BCU.
    fn caminho(self, chave: &str) -> String {
        match self {
            Raiz::Hklm64 => format!(r"HKEY_LOCAL_MACHINE\{SUBCHAVE_UNINSTALL}\{chave}"),
            Raiz::Hklm32 => format!(r"HKEY_LOCAL_MACHINE\{SUBCHAVE_UNINSTALL_32}\{chave}"),
            Raiz::Hkcu => format!(r"HKEY_CURRENT_USER\{SUBCHAVE_UNINSTALL}\{chave}"),
        }
    }

    fn escopo(self) -> &'static str {
        match self {
            Raiz::Hkcu => "usuario",
            _ => "maquina",
        }
    }

    fn arquitetura(self) -> Option<&'static str> {
        match self {
            Raiz::Hklm64 => Some("x64"),
            Raiz::Hklm32 => Some("x86"),
            Raiz::Hkcu => None,
        }
    }
}

/// Valores crus de uma subchave `Uninstall`.
#[derive(Debug, Clone, Default)]
pub struct EntradaBruta {
    pub chave: String,
    pub display_name: Option<String>,
    pub display_version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub quiet_uninstall_string: Option<String>,
    pub system_component: Option<u32>,
    pub parent_key_name: Option<String>,
    pub estimated_size_kb: Option<u32>,
}

/// Leitura do registro isolada para os testes usarem dados falsos.
pub trait FonteRegistro {
    /// Todas as subchaves da raiz (sem filtro).
    fn ler(&self, raiz: Raiz) -> Vec<EntradaBruta>;
}

/// O registro de verdade (somente leitura).
pub struct RegistroWindows;

#[cfg(windows)]
impl FonteRegistro for RegistroWindows {
    fn ler(&self, raiz: Raiz) -> Vec<EntradaBruta> {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
        use winreg::RegKey;

        let (hive, sub) = match raiz {
            Raiz::Hklm64 => (HKEY_LOCAL_MACHINE, SUBCHAVE_UNINSTALL),
            Raiz::Hklm32 => (HKEY_LOCAL_MACHINE, SUBCHAVE_UNINSTALL_32),
            Raiz::Hkcu => (HKEY_CURRENT_USER, SUBCHAVE_UNINSTALL),
        };
        let flags = KEY_READ | KEY_WOW64_64KEY;
        let Ok(base) = RegKey::predef(hive).open_subkey_with_flags(sub, flags) else {
            return Vec::new();
        };
        let texto = |k: &RegKey, nome: &str| {
            k.get_value::<String, _>(nome)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        // Alguns instaladores gravam DWORDs como texto.
        let numero = |k: &RegKey, nome: &str| {
            k.get_value::<u32, _>(nome)
                .ok()
                .or_else(|| texto(k, nome).and_then(|t| t.parse().ok()))
        };
        base.enum_keys()
            .flatten()
            .filter_map(|chave| {
                let k = base.open_subkey_with_flags(&chave, flags).ok()?;
                Some(EntradaBruta {
                    display_name: texto(&k, "DisplayName"),
                    display_version: texto(&k, "DisplayVersion"),
                    publisher: texto(&k, "Publisher"),
                    install_location: texto(&k, "InstallLocation"),
                    uninstall_string: texto(&k, "UninstallString"),
                    quiet_uninstall_string: texto(&k, "QuietUninstallString"),
                    system_component: numero(&k, "SystemComponent"),
                    parent_key_name: texto(&k, "ParentKeyName"),
                    estimated_size_kb: numero(&k, "EstimatedSize"),
                    chave,
                })
            })
            .collect()
    }
}

#[cfg(not(windows))]
impl FonteRegistro for RegistroWindows {
    fn ler(&self, _raiz: Raiz) -> Vec<EntradaBruta> {
        Vec::new()
    }
}

// ---------------------------------------------------------------------------------------------
// Listagem e proteção

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppInstalado {
    /// `<raiz>:<subchave>`, ex.: `hklm64:7-Zip`.
    pub id: String,
    pub raiz: Raiz,
    pub chave: String,
    pub caminho_registro: String,
    pub nome: String,
    pub versao: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub quiet_uninstall_string: Option<String>,
    /// `maquina` (HKLM) ou `usuario` (HKCU).
    pub escopo: &'static str,
    pub arquitetura: Option<&'static str>,
    pub tamanho_kb: Option<u32>,
    /// Motivo da proteção; `None` = não protegido.
    pub protegido: Option<&'static str>,
    /// Ids de outras entradas com o mesmo nome/versão/publisher (escondidas da lista).
    pub duplicatas: Vec<String>,
}

fn contem(texto: &str, trecho: &str) -> bool {
    texto.to_lowercase().contains(trecho)
}

/// Itens que não devem ser desinstalados por engano. Só tiram o app da seleção normal: o
/// usuário ainda pode forçar, com confirmação explícita.
pub fn motivo_protecao(nome: &str, publisher: Option<&str>) -> Option<&'static str> {
    let nome_l = nome.to_lowercase();
    let pub_l = publisher.unwrap_or_default().to_lowercase();
    if contem(&nome_l, "visual c++") && contem(&nome_l, "redistributable") {
        return Some("Runtime do Visual C++, usado por muitos programas");
    }
    let dotnet = contem(&nome_l, ".net")
        && ["runtime", "sdk", "host", "framework", "targeting pack", "toolset", "templates"]
            .iter()
            .any(|t| nome_l.contains(t));
    if dotnet || nome_l.starts_with("microsoft windows desktop runtime") {
        return Some("Runtime/SDK do .NET, usado por outros programas (inclusive o BCU)");
    }
    if contem(&nome_l, "webview2") {
        return Some("WebView2, usado por este app e por outros programas");
    }
    if contem(&nome_l, "windows software development kit") || contem(&nome_l, "windows sdk") {
        return Some("Windows SDK, usado por ferramentas de desenvolvimento");
    }
    if pub_l.contains("nvidia") || nome_l.starts_with("nvidia ") {
        return Some("Driver ou software de hardware da NVIDIA");
    }
    if pub_l.contains("advanced micro devices") || nome_l.starts_with("amd ") {
        return Some("Driver ou software de hardware da AMD");
    }
    // "intel " / "intel(r)" para não pegar o IntelliJ.
    if pub_l.starts_with("intel") || nome_l.starts_with("intel ") || nome_l.starts_with("intel(r)") {
        return Some("Driver ou software de hardware da Intel");
    }
    // Nome exato ou "spawn <algo>": substring protegeria apps de terceiros (ex.: "Respawn").
    let nome_t = nome_l.trim();
    if nome_t == "spawn" || nome_t.starts_with("spawn ") {
        return Some("O próprio Spawn");
    }
    // Instalações antigas, de quando o app se chamava Dex WinKit.
    if contem(&nome_l, "dex winkit") || contem(&nome_l, "dexwinkit") {
        return Some("O próprio Spawn (versão antiga: Dex WinKit)");
    }
    if contem(&nome_l, "bcuninstaller") || contem(&nome_l, "bulk crap uninstaller") {
        return Some("O BCU, usado por este desinstalador");
    }
    None
}

/// Aplica os filtros (sem nome, componente de sistema, atualização), marca proteção e esconde
/// duplicatas, preferindo HKLM 64 > HKLM 32 > HKCU. Ordem final: por nome.
pub fn listar(fonte: &dyn FonteRegistro) -> Vec<AppInstalado> {
    let mut apps: Vec<AppInstalado> = Vec::new();
    let mut por_identidade: HashMap<(String, String, String), usize> = HashMap::new();
    for raiz in Raiz::TODAS {
        for e in fonte.ler(raiz) {
            let Some(nome) = e.display_name.clone() else { continue };
            if e.system_component == Some(1) || e.parent_key_name.is_some() {
                continue;
            }
            let id = format!("{}:{}", raiz.prefixo(), e.chave);
            let identidade = (
                nome.to_lowercase(),
                e.display_version.clone().unwrap_or_default().to_lowercase(),
                e.publisher.clone().unwrap_or_default().to_lowercase(),
            );
            if let Some(&i) = por_identidade.get(&identidade) {
                apps[i].duplicatas.push(id);
                continue;
            }
            por_identidade.insert(identidade, apps.len());
            apps.push(AppInstalado {
                protegido: motivo_protecao(&nome, e.publisher.as_deref()),
                caminho_registro: raiz.caminho(&e.chave),
                id,
                raiz,
                nome,
                versao: e.display_version,
                publisher: e.publisher,
                install_location: e.install_location,
                uninstall_string: e.uninstall_string,
                quiet_uninstall_string: e.quiet_uninstall_string,
                escopo: raiz.escopo(),
                arquitetura: raiz.arquitetura(),
                tamanho_kb: e.estimated_size_kb,
                duplicatas: Vec::new(),
                chave: e.chave,
            });
        }
    }
    apps.sort_by_key(|a| a.nome.to_lowercase());
    apps
}

/// Separa `<raiz>:<subchave>` e valida. A subchave vai para o XML do `.bcul` e para a leitura do
/// registro, nunca para uma linha de comando.
pub fn interpretar_id(id: &str) -> Result<(Raiz, &str), String> {
    let (prefixo, chave) = id.split_once(':').ok_or_else(|| format!("id inválido {id:?}"))?;
    let raiz = Raiz::de_prefixo(prefixo).ok_or_else(|| format!("raiz inválida em {id:?}"))?;
    if chave.trim().is_empty()
        || chave.chars().count() > 255
        || chave.contains('\\')
        || chave.chars().any(char::is_control)
    {
        return Err(format!("subchave inválida em {id:?}"));
    }
    Ok((raiz, chave))
}

const MAX_SELECAO: usize = 100;

/// Confere a seleção do frontend contra a lista lida agora do registro. Protegidos só passam se
/// estiverem também em `forcar`.
pub fn validar_selecao(
    atuais: &[AppInstalado],
    ids: &[String],
    forcar: &[String],
) -> Result<Vec<AppInstalado>, String> {
    if ids.is_empty() {
        return Err("nenhum app selecionado".into());
    }
    if ids.len() > MAX_SELECAO {
        return Err(format!("no máximo {MAX_SELECAO} apps por vez"));
    }
    let mut vistos = HashSet::new();
    let mut escolhidos = Vec::new();
    for id in ids {
        interpretar_id(id)?;
        if !vistos.insert(id.as_str()) {
            return Err(format!("app repetido na seleção: {id}"));
        }
        let app = atuais
            .iter()
            .find(|a| &a.id == id)
            .ok_or_else(|| format!("{id} não está mais instalado (atualize a lista)"))?;
        if let Some(motivo) = app.protegido {
            if !forcar.contains(id) {
                return Err(format!("{} é protegido ({motivo}); use \"forçar\" para incluí-lo", app.nome));
            }
        }
        escolhidos.push(app.clone());
    }
    if let Some(sobra) = forcar.iter().find(|f| !vistos.contains(f.as_str())) {
        return Err(format!("{sobra} está em \"forçar\" mas não foi selecionado"));
    }
    Ok(escolhidos)
}

fn escapar_xml(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&apos;"),
            c => s.push(c),
        }
    }
    s
}

/// Lista do BCU (`UninstallList` serializado): um Filter por app, casando `RegistryKeyName`
/// exatamente. Formato validado na Fase 0; colisões de nome entre raízes são barradas pela
/// pré-checagem.
pub fn gerar_bcul(apps: &[AppInstalado]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <UninstallList xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\">\n\
         \x20 <Filters>\n",
    );
    for app in apps {
        xml.push_str(&format!(
            "    <Filter>\n\
             \x20     <Name>{}</Name>\n\
             \x20     <Exclude>false</Exclude>\n\
             \x20     <ComparisonEntries>\n\
             \x20       <FilterCondition>\n\
             \x20         <InvertResults>false</InvertResults>\n\
             \x20         <ComparisonMethod>Equals</ComparisonMethod>\n\
             \x20         <FilterText>{}</FilterText>\n\
             \x20         <TargetPropertyId>RegistryKeyName</TargetPropertyId>\n\
             \x20         <Enabled>true</Enabled>\n\
             \x20       </FilterCondition>\n\
             \x20     </ComparisonEntries>\n\
             \x20     <Enabled>true</Enabled>\n\
             \x20   </Filter>\n",
            escapar_xml(&app.nome),
            escapar_xml(&app.chave)
        ));
    }
    xml.push_str("  </Filters>\n  <Enabled>true</Enabled>\n</UninstallList>\n");
    xml
}

/// Nome que o BCU dá a cada app (ele às vezes difere do `DisplayName` do registro), casando
/// pelo caminho completo da chave (e pelo nome da subchave, que é o que o `.bcul` compara).
/// Falta algum = erro.
pub fn nomes_no_bcu(apps: &[AppInstalado], lista: &[bcu::AppBcu]) -> Result<Vec<String>, String> {
    let igual = |a: Option<&str>, b: &str| a.is_some_and(|a| a.eq_ignore_ascii_case(b));
    apps.iter()
        .map(|app| {
            lista
                .iter()
                .find(|b| {
                    igual(b.registry_path.as_deref(), &app.caminho_registro)
                        && igual(b.registry_key_name.as_deref(), &app.chave)
                })
                .and_then(|b| b.display_name.clone())
                .ok_or_else(|| format!("o BCU não reconhece {} ({})", app.nome, app.caminho_registro))
        })
        .collect()
}

/// Ponto de restauração: criar ou não, decidido no modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpcaoPonto {
    Criar,
    Pular,
}

/// Como o BCU desinstala, decidido no modal e fixado na preparação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    /// Etapa 1: abre a janela do BCU filtrada; o usuário marca, desinstala e revisa os restos.
    Janela,
    /// Etapa 2: `BCU-console uninstall /U /Q`, sem janela do BCU e **sem limpeza de restos**.
    Direto,
}

/// No modo direto não há confirmação no BCU: item protegido só pelo modo com janela.
pub fn validar_modo(modo: Modo, apps: &[AppInstalado]) -> Result<(), String> {
    if modo == Modo::Direto {
        if let Some(app) = apps.iter().find(|a| a.protegido.is_some()) {
            return Err(format!(
                "{} é protegido; itens protegidos só podem ser desinstalados pela janela do BCU",
                app.nome
            ));
        }
    }
    Ok(())
}

/// Comando que desinstala de fato, conforme o modo.
fn comando_de_desinstalacao(pasta_bcu: &Path, bcul: &Path, modo: Modo) -> (PathBuf, Vec<String>) {
    match modo {
        Modo::Janela => (pasta_bcu.join(bcu::GUI), vec![bcul.to_string_lossy().into_owned()]),
        Modo::Direto => (pasta_bcu.join(bcu::CONSOLE), bcu::argumentos_desinstalacao_direta(bcul)),
    }
}

/// Linhas de comando exatas do fluxo, na ordem em que rodam (para o plano e o log).
pub fn comandos_do_plano(pasta_bcu: &Path, bcul: &Path, ponto: OpcaoPonto, modo: Modo) -> Vec<String> {
    let console = pasta_bcu.join(bcu::CONSOLE);
    let mut comandos = vec![
        bcu::linha_de_comando(&console, &bcu::argumentos_lista()),
        bcu::linha_de_comando(&console, &bcu::argumentos_pre_checagem(bcul)),
    ];
    if ponto == OpcaoPonto::Criar {
        comandos.push(restauracao::linha_de_comando());
    }
    let (programa, args) = comando_de_desinstalacao(pasta_bcu, bcul, modo);
    comandos.push(bcu::linha_de_comando(&programa, &args));
    comandos
}

/// Tempo máximo do modo direto: 30 min por app, entre 30 min e 4 h. O BCU já encerra
/// desinstaladores silenciosos parados; este limite pega o resto (mata a árvore inteira).
pub fn limite_direto(apps: usize) -> std::time::Duration {
    let minutos = (30 * apps as u64).clamp(30, 240);
    std::time::Duration::from_secs(minutos * 60)
}

/// Quais apps do plano ainda têm a chave no registro (todas as entradas, sem filtro).
pub fn verificar_remocao(fonte: &dyn FonteRegistro, apps: &[AppInstalado]) -> Vec<(AppInstalado, bool)> {
    let mut chaves: HashMap<Raiz, HashSet<String>> = HashMap::new();
    for raiz in Raiz::TODAS {
        if apps.iter().any(|a| a.raiz == raiz) {
            let existentes = fonte.ler(raiz).into_iter().map(|e| e.chave.to_lowercase()).collect();
            chaves.insert(raiz, existentes);
        }
    }
    apps.iter()
        .map(|a| {
            let removido = !chaves.get(&a.raiz).is_some_and(|c| c.contains(&a.chave.to_lowercase()));
            (a.clone(), removido)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Comandos do frontend

/// Impede duas desinstalações ao mesmo tempo (e instalação junto, ver `instalador`).
static EM_ANDAMENTO: AtomicBool = AtomicBool::new(false);

pub fn em_andamento() -> bool {
    EM_ANDAMENTO.load(Ordering::Acquire)
}

struct Guarda;

impl Guarda {
    fn tentar() -> Result<Self, String> {
        if crate::instalador::em_andamento() {
            return Err("há uma instalação em andamento".into());
        }
        EM_ANDAMENTO
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| "já existe uma desinstalação em andamento".to_string())
    }
}

impl Drop for Guarda {
    fn drop(&mut self) {
        EM_ANDAMENTO.store(false, Ordering::Release);
    }
}

/// Plano preparado (não dry-run) aguardando `run_uninstall`.
struct PlanoPronto {
    apps: Vec<AppInstalado>,
    bcu: Bcu,
    bcul: PathBuf,
    /// Conteúdo conferido pela pré-checagem; regravado logo antes de executar.
    xml: String,
    modo: Modo,
    logger: Logger,
}

#[derive(Default)]
pub struct EstadoDesinstalador {
    plano: Mutex<Option<Arc<PlanoPronto>>>,
}

impl EstadoDesinstalador {
    fn definir(&self, plano: Option<Arc<PlanoPronto>>) {
        if let Ok(mut p) = self.plano.lock() {
            *p = plano;
        }
    }

    fn atual(&self) -> Result<Arc<PlanoPronto>, String> {
        self.plano
            .lock()
            .ok()
            .and_then(|p| p.clone())
            .ok_or_else(|| "nenhuma desinstalação preparada".to_string())
    }
}

/// Etapas do fluxo para o painel de progresso (`uninstall-step`).
#[derive(Debug, Serialize, Clone)]
pub struct EtapaPayload {
    pub etapa: &'static str,
    /// `andamento`, `ok`, `falha` ou `pulado`.
    pub estado: &'static str,
    pub mensagem: String,
}

/// Resultado por app (`uninstall-progress`), no padrão do `install-progress`.
#[derive(Debug, Serialize, Clone)]
pub struct ProgressoPayload {
    pub id: String,
    pub name: String,
    /// `removed` (a chave sumiu do registro) ou `remaining` (continua lá).
    pub status: &'static str,
    pub index: usize,
    pub total: usize,
}

struct Contexto<'a> {
    app: &'a tauri::AppHandle,
    logger: &'a Logger,
}

impl Contexto<'_> {
    fn etapa(&self, etapa: &'static str, estado: &'static str, mensagem: impl Into<String>) {
        let mensagem = mensagem.into();
        self.logger.registrar(&format!("[{etapa}] {estado}: {mensagem}"));
        let _ = self.app.emit("uninstall-step", EtapaPayload { etapa, estado, mensagem });
    }

    fn falhar(&self, etapa: &'static str, erro: String) -> String {
        self.etapa(etapa, "falha", erro.clone());
        erro
    }
}

#[derive(Debug, Serialize)]
pub struct AppDoPlano {
    pub id: String,
    pub nome: String,
    /// Nome como o BCU mostra (quando a pré-checagem rodou).
    pub nome_no_bcu: Option<String>,
    pub forcado: bool,
}

#[derive(Debug, Serialize)]
pub struct Preparo {
    pub dry_run: bool,
    pub apps: Vec<AppDoPlano>,
    pub pasta_bcu: String,
    /// O BCU ainda não existe nesta máquina (só em dry-run: o real baixa).
    pub download_pendente: Option<String>,
    /// `None` = não rodou (dry-run sem BCU).
    pub pre_checagem: Option<String>,
    pub comandos: Vec<String>,
    pub modo: Modo,
    pub bcul: String,
    pub log: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum RespostaPreparo {
    Pronto { preparo: Preparo },
    /// Falta o .NET 8 Desktop Runtime: o frontend oferece instalá-lo pelo winget.
    RuntimeAusente { mensagem: String, log: String },
}

#[tauri::command]
pub async fn list_installed_apps() -> Result<Vec<AppInstalado>, String> {
    tauri::async_runtime::spawn_blocking(|| listar(&RegistroWindows))
        .await
        .map_err(|e| format!("falha ao ler o registro: {e}"))
}

fn pasta_de_listas() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Spawn")
        .join("desinstalacoes")
}

/// Valida, confere o runtime, localiza (ou baixa) o BCU, grava o `.bcul` e roda a pré-checagem.
/// Com `dry_run`, só lê: não baixa nada, não cria ponto, não abre o BCU (os comandos ficam no log).
#[tauri::command]
pub async fn prepare_uninstall(
    app: tauri::AppHandle,
    estado: tauri::State<'_, EstadoDesinstalador>,
    ids: Vec<String>,
    forcar: Vec<String>,
    criar_ponto: bool,
    modo: Modo,
    dry_run: bool,
) -> Result<RespostaPreparo, String> {
    // Valida a forma dos ids antes de qualquer outra coisa.
    for id in ids.iter().chain(&forcar) {
        interpretar_id(id)?;
    }
    let _guarda = Guarda::tentar()?;
    estado.definir(None);

    let carimbo = DataHora::agora_local().para_arquivo();
    let logger = Logger::na_pasta_padrao(&format!("uninstall-{carimbo}.log"));
    let ctx = Contexto { app: &app, logger: &logger };
    logger.registrar(&format!(
        "desinstalação {}: {} app(s) {:?}; forçados {:?}; ponto de restauração: {}; modo: {:?}",
        if dry_run { "DRY-RUN" } else { "preparada" },
        ids.len(),
        ids,
        forcar,
        if criar_ponto { "criar" } else { "pular" },
        modo
    ));

    ctx.etapa("validacao", "andamento", "conferindo a seleção no registro");
    let atuais = tauri::async_runtime::spawn_blocking(|| listar(&RegistroWindows))
        .await
        .map_err(|e| format!("falha ao ler o registro: {e}"))?;
    let apps = validar_selecao(&atuais, &ids, &forcar).map_err(|e| ctx.falhar("validacao", e))?;
    validar_modo(modo, &apps).map_err(|e| ctx.falhar("validacao", e))?;
    for a in &apps {
        logger.registrar(&format!(
            "  {} | {} | {} | desinstalador: {}{}",
            a.id,
            a.nome,
            a.caminho_registro,
            a.uninstall_string.as_deref().unwrap_or("-"),
            if a.protegido.is_some() { " | PROTEGIDO, forçado pelo usuário" } else { "" }
        ));
    }
    ctx.etapa("validacao", "ok", format!("{} app(s) conferido(s)", apps.len()));

    if !bcu::runtime_desktop_8_presente() {
        let mensagem = "O BCU precisa do .NET 8 Desktop Runtime, que não está instalado.".to_string();
        ctx.etapa("runtime", "falha", mensagem.clone());
        return Ok(RespostaPreparo::RuntimeAusente {
            mensagem,
            log: logger.caminho().display().to_string(),
        });
    }
    ctx.etapa("runtime", "ok", ".NET 8 Desktop Runtime encontrado");

    ctx.etapa("bcu", "andamento", "localizando e conferindo o BCU");
    let encontrado = tauri::async_runtime::spawn_blocking(bcu::localizar)
        .await
        .map_err(|e| format!("falha ao conferir o BCU: {e}"))?
        .map_err(|e| ctx.falhar("bcu", e))?;
    let mut download_pendente = None;
    let bcu = match encontrado {
        Some(b) => {
            ctx.etapa("bcu", "ok", format!("BCU {} conferido em {}", bcu::VERSAO, b.pasta.display()));
            Some(b)
        }
        None if dry_run => {
            let texto = format!(
                "baixaria {} (SHA-256 {}) para {}",
                bcu::URL_ZIP,
                bcu::SHA256_ZIP,
                bcu::pasta_local().display()
            );
            ctx.etapa("bcu", "pulado", format!("BCU ausente; em dry-run nada é baixado: {texto}"));
            download_pendente = Some(texto);
            None
        }
        None => {
            ctx.etapa("bcu", "andamento", "baixando o BCU (12 MB)");
            let registrar = |m: &str| logger.registrar(m);
            let b = bcu::baixar(&registrar).await.map_err(|e| ctx.falhar("bcu", e))?;
            ctx.etapa("bcu", "ok", format!("BCU {} baixado e conferido", bcu::VERSAO));
            Some(b)
        }
    };
    let pasta_bcu = bcu.as_ref().map(|b| b.pasta.clone()).unwrap_or_else(bcu::pasta_local);

    let pasta = pasta_de_listas();
    std::fs::create_dir_all(&pasta).map_err(|e| format!("não foi possível criar {}: {e}", pasta.display()))?;
    let bcul = pasta.join(format!("uninstall-{carimbo}.bcul"));
    let xml = gerar_bcul(&apps);
    std::fs::write(&bcul, &xml).map_err(|e| format!("não foi possível gravar {}: {e}", bcul.display()))?;
    logger.registrar(&format!("lista do BCU gravada em {}:\n{xml}", bcul.display()));

    let comandos = comandos_do_plano(
        &pasta_bcu,
        &bcul,
        if criar_ponto { OpcaoPonto::Criar } else { OpcaoPonto::Pular },
        modo,
    );
    logger.registrar("comandos do plano, na ordem:");
    for c in &comandos {
        logger.registrar(&format!("  {c}"));
    }

    let mut nomes_bcu: Vec<Option<String>> = vec![None; apps.len()];
    let mut pre_checagem = None;
    if let Some(b) = &bcu {
        ctx.etapa("pre_checagem", "andamento", "o BCU está listando os apps (leva alguns segundos)");
        let lista = bcu::listar(b).await.map_err(|e| ctx.falhar("pre_checagem", e))?;
        let esperados = nomes_no_bcu(&apps, &lista).map_err(|e| ctx.falhar("pre_checagem", e))?;
        ctx.etapa("pre_checagem", "andamento", "dry-run do BCU (/N): nada é desinstalado");
        let (resultado, saida) = bcu::pre_checar(b, &bcul).await.map_err(|e| ctx.falhar("pre_checagem", e))?;
        logger.registrar(&format!("saída do dry-run do BCU:\n{saida}"));
        bcu::conferir_conjunto(&esperados, &resultado).map_err(|e| ctx.falhar("pre_checagem", e))?;
        let texto = format!("o BCU casou exatamente os {} app(s) selecionado(s)", esperados.len());
        ctx.etapa("pre_checagem", "ok", texto.clone());
        pre_checagem = Some(texto);
        nomes_bcu = esperados.into_iter().map(Some).collect();
    }

    if dry_run {
        logger.registrar("DRY-RUN concluído: nenhum ponto de restauração criado, nenhum desinstalador iniciado.");
    }
    let preparo = Preparo {
        dry_run,
        apps: apps
            .iter()
            .zip(nomes_bcu)
            .map(|(a, nome_no_bcu)| AppDoPlano {
                id: a.id.clone(),
                nome: a.nome.clone(),
                nome_no_bcu,
                forcado: a.protegido.is_some(),
            })
            .collect(),
        pasta_bcu: pasta_bcu.display().to_string(),
        download_pendente,
        pre_checagem,
        comandos,
        modo,
        bcul: bcul.display().to_string(),
        log: logger.caminho().display().to_string(),
    };
    if !dry_run {
        let bcu = bcu.ok_or_else(|| "BCU indisponível".to_string())?;
        estado.definir(Some(Arc::new(PlanoPronto { apps, bcu, bcul, xml, modo, logger })));
    }
    Ok(RespostaPreparo::Pronto { preparo })
}

#[derive(Debug, Serialize)]
pub struct ResultadoApp {
    pub id: String,
    pub nome: String,
    pub removido: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum RespostaExecucao {
    /// O ponto não foi criado: o frontend pergunta se continua sem ele.
    PontoNaoCriado { motivo: String },
    Concluido { resultados: Vec<ResultadoApp>, log: String },
}

fn verificar_e_emitir(ctx: &Contexto<'_>, apps: &[AppInstalado]) -> Vec<ResultadoApp> {
    let total = apps.len();
    verificar_remocao(&RegistroWindows, apps)
        .into_iter()
        .enumerate()
        .map(|(index, (a, removido))| {
            ctx.logger.registrar(&format!(
                "  {} {} ({})",
                if removido { "REMOVIDO" } else { "AINDA INSTALADO" },
                a.nome,
                a.caminho_registro
            ));
            let _ = ctx.app.emit(
                "uninstall-progress",
                ProgressoPayload {
                    id: a.id.clone(),
                    name: a.nome.clone(),
                    status: if removido { "removed" } else { "remaining" },
                    index,
                    total,
                },
            );
            ResultadoApp { id: a.id, nome: a.nome, removido }
        })
        .collect()
}

/// Última linha útil do BCU no modo direto (`uninstall-log`), no padrão do `install-log`.
#[derive(Debug, Serialize, Clone)]
pub struct LinhaPayload {
    pub line: String,
}

/// Modo janela: abre o BCU com a lista e espera a janela fechar.
async fn executar_janela(ctx: &Contexto<'_>, plano: &PlanoPronto) -> Result<(), String> {
    let (programa, args) = comando_de_desinstalacao(&plano.bcu.pasta, &plano.bcul, Modo::Janela);
    ctx.logger.registrar(&format!("executando: {}", bcu::linha_de_comando(&programa, &args)));
    let mut janela = tokio::process::Command::new(&programa)
        .args(&args)
        .current_dir(&plano.bcu.pasta)
        .spawn()
        .map_err(|e| ctx.falhar("bcu_aberto", format!("não foi possível abrir o BCU: {e}")))?;
    ctx.etapa(
        "bcu_aberto",
        "andamento",
        "marque os apps na janela do BCU, desinstale e revise os restos; ao fechá-la, o resultado é conferido",
    );
    let status = janela.wait().await;
    ctx.etapa("bcu_aberto", "ok", format!("janela do BCU fechada ({status:?})"));
    Ok(())
}

/// Modo direto: `BCU-console uninstall /U /Q`, com a saída em streaming. O código de saída só vai
/// para o log: o BCU sai com 0 mesmo quando um desinstalador falha, então quem decide é o registro.
async fn executar_direto(ctx: &Contexto<'_>, plano: &PlanoPronto) -> Result<(), String> {
    // Regrava a lista que a pré-checagem conferiu, para não usar um arquivo alterado no meio.
    std::fs::write(&plano.bcul, &plano.xml)
        .map_err(|e| ctx.falhar("execucao", format!("não foi possível gravar {}: {e}", plano.bcul.display())))?;
    let (programa, args) = comando_de_desinstalacao(&plano.bcu.pasta, &plano.bcul, Modo::Direto);
    ctx.logger.registrar(&format!("executando: {}", bcu::linha_de_comando(&programa, &args)));
    ctx.etapa(
        "execucao",
        "andamento",
        "o BCU está desinstalando sem janela; instaladores com interface podem aparecer e ser conduzidos por ele",
    );
    let limite = limite_direto(plano.apps.len());
    let exec = crate::runner::executar(
        &programa.to_string_lossy(),
        &args,
        limite,
        |linha| ctx.logger.registrar(&format!("bcu> {linha}")),
        |linha| {
            let _ = ctx.app.emit("uninstall-log", LinhaPayload { line: linha.to_string() });
        },
    )
    .await
    .map_err(|e| ctx.falhar("execucao", e))?;
    if exec.expirou {
        ctx.etapa(
            "execucao",
            "falha",
            format!(
                "tempo limite de {} min excedido; o BCU e os desinstaladores foram encerrados",
                limite.as_secs() / 60
            ),
        );
    } else {
        ctx.etapa(
            "execucao",
            "ok",
            format!("BCU terminou (código {:?}; o resultado vem do registro)", exec.codigo),
        );
    }
    Ok(())
}

/// Cria o ponto de restauração (se pedido), confere o BCU de novo e desinstala conforme o modo
/// do plano (janela do BCU ou console direto). No fim, confere no registro o que foi removido.
#[tauri::command]
pub async fn run_uninstall(
    app: tauri::AppHandle,
    estado: tauri::State<'_, EstadoDesinstalador>,
    criar_ponto: bool,
) -> Result<RespostaExecucao, String> {
    let _guarda = Guarda::tentar()?;
    let plano = estado.atual()?;
    let ctx = Contexto { app: &app, logger: &plano.logger };

    if criar_ponto {
        ctx.etapa("ponto", "andamento", "criando ponto de restauração");
        let registrar = |m: &str| plano.logger.registrar(m);
        match restauracao::criar(&registrar).await {
            Ponto::Criado => ctx.etapa("ponto", "ok", "ponto de restauração criado"),
            Ponto::NaoCriado { motivo } => {
                ctx.etapa("ponto", "falha", motivo.clone());
                return Ok(RespostaExecucao::PontoNaoCriado { motivo });
            }
        }
    } else {
        ctx.etapa("ponto", "pulado", "usuário optou por continuar sem ponto de restauração");
    }

    let bcu = plano.bcu.clone();
    tauri::async_runtime::spawn_blocking(move || bcu.reconferir())
        .await
        .map_err(|e| format!("falha ao conferir o BCU: {e}"))?
        .map_err(|e| ctx.falhar("bcu", format!("o BCU não confere mais: {e}")))?;

    match plano.modo {
        Modo::Janela => executar_janela(&ctx, &plano).await?,
        Modo::Direto => executar_direto(&ctx, &plano).await?,
    }

    ctx.etapa("verificacao", "andamento", "relendo o registro");
    let resultados = verificar_e_emitir(&ctx, &plano.apps);
    let removidos = resultados.iter().filter(|r| r.removido).count();
    ctx.etapa(
        "verificacao",
        "ok",
        format!("{removidos} de {} removido(s) do registro", resultados.len()),
    );
    Ok(RespostaExecucao::Concluido { resultados, log: plano.logger.caminho().display().to_string() })
}

/// Reconfere no registro (por exemplo, se a janela do BCU fechou antes de terminar).
#[tauri::command]
pub async fn verify_uninstall(
    app: tauri::AppHandle,
    estado: tauri::State<'_, EstadoDesinstalador>,
) -> Result<Vec<ResultadoApp>, String> {
    let plano = estado.atual()?;
    let ctx = Contexto { app: &app, logger: &plano.logger };
    ctx.etapa("verificacao", "andamento", "relendo o registro");
    let resultados = verificar_e_emitir(&ctx, &plano.apps);
    let removidos = resultados.iter().filter(|r| r.removido).count();
    ctx.etapa("verificacao", "ok", format!("{removidos} de {} removido(s) do registro", resultados.len()));
    Ok(resultados)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Registro falso: entradas por raiz.
    #[derive(Default)]
    struct Falso(HashMap<Raiz, Vec<EntradaBruta>>);

    impl Falso {
        fn com(mut self, raiz: Raiz, e: EntradaBruta) -> Self {
            self.0.entry(raiz).or_default().push(e);
            self
        }
    }

    impl FonteRegistro for Falso {
        fn ler(&self, raiz: Raiz) -> Vec<EntradaBruta> {
            self.0.get(&raiz).cloned().unwrap_or_default()
        }
    }

    fn entrada(chave: &str, nome: Option<&str>) -> EntradaBruta {
        EntradaBruta {
            chave: chave.into(),
            display_name: nome.map(str::to_string),
            ..Default::default()
        }
    }

    fn registro_de_exemplo() -> Falso {
        Falso::default()
            .com(Raiz::Hklm64, EntradaBruta { display_version: Some("24.09".into()), estimated_size_kb: Some(5000), ..entrada("7-Zip", Some("7-Zip 24.09 (x64)")) })
            .com(Raiz::Hklm64, entrada("SemNome", None))
            .com(Raiz::Hklm64, EntradaBruta { system_component: Some(1), ..entrada("{SYS}", Some("Componente")) })
            .com(Raiz::Hklm64, EntradaBruta { parent_key_name: Some("Office".into()), ..entrada("KB123", Some("Atualização do Office")) })
            .com(Raiz::Hklm32, entrada("Notepad++", Some("Notepad++ (32-bit x86)")))
            .com(Raiz::Hklm32, EntradaBruta { publisher: Some("Microsoft Corporation".into()), ..entrada("{VC}", Some("Microsoft Visual C++ 2015-2022 Redistributable (x86) - 14.40.33810")) })
            .com(Raiz::Hkcu, entrada("Brave", Some("Brave")))
            // Mesmo app registrado em duas raízes: só a de HKLM 64 aparece.
            .com(Raiz::Hklm64, EntradaBruta { display_version: Some("1.0".into()), ..entrada("Dup", Some("Duplicado")) })
            .com(Raiz::Hkcu, EntradaBruta { display_version: Some("1.0".into()), ..entrada("Dup", Some("duplicado")) })
    }

    #[test]
    fn filtra_sem_nome_sistema_e_atualizacoes() {
        let apps = listar(&registro_de_exemplo());
        let ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["hklm64:7-Zip", "hkcu:Brave", "hklm64:Dup", "hklm32:{VC}", "hklm32:Notepad++"]);
        let zip = &apps[0];
        assert_eq!((zip.escopo, zip.arquitetura, zip.tamanho_kb), ("maquina", Some("x64"), Some(5000)));
        assert_eq!(zip.caminho_registro, r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\7-Zip");
        assert_eq!(apps[1].escopo, "usuario");
        assert_eq!(apps[1].arquitetura, None);
        assert_eq!(
            apps[4].caminho_registro,
            r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Notepad++"
        );
    }

    #[test]
    fn esconde_duplicatas_preferindo_hklm64() {
        let apps = listar(&registro_de_exemplo());
        let dup = apps.iter().find(|a| a.chave == "Dup").unwrap();
        assert_eq!(dup.raiz, Raiz::Hklm64);
        assert_eq!(dup.duplicatas, ["hkcu:Dup"]);
        assert_eq!(apps.iter().filter(|a| a.nome.eq_ignore_ascii_case("duplicado")).count(), 1);
    }

    #[test]
    fn regras_de_protecao() {
        let protegidos = [
            ("Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.40.33810", Some("Microsoft Corporation")),
            ("Microsoft .NET Runtime - 8.0.12 (x64)", None),
            ("Microsoft Windows Desktop Runtime - 8.0.12 (x64)", None),
            ("Microsoft ASP.NET Core 8.0.12 - Shared Framework (x64)", None),
            ("Microsoft .NET SDK 8.0.404 (x64)", None),
            ("Microsoft Edge WebView2 Runtime", Some("Microsoft Corporation")),
            ("Windows Software Development Kit - Windows 10.0.26100.1", None),
            ("NVIDIA Graphics Driver 566.36", Some("NVIDIA Corporation")),
            ("AMD Chipset Software", Some("Advanced Micro Devices, Inc.")),
            ("Intel(R) Management Engine Components", Some("Intel Corporation")),
            ("Dex WinKit", None),
            ("Spawn", None),
            ("Spawn 0.1.0", None),
            ("BCUninstaller", Some("Marcin Szeniak")),
        ];
        for (nome, publisher) in protegidos {
            assert!(motivo_protecao(nome, publisher).is_some(), "{nome} deveria ser protegido");
        }
        for (nome, publisher) in [
            ("7-Zip 24.09 (x64)", Some("Igor Pavlov")),
            ("Notepad++ (64-bit x64)", Some("Notepad++ Team")),
            ("Brave", Some("Brave Software Inc")),
            ("Microsoft Visual Studio Code", Some("Microsoft Corporation")),
            ("Paint.NET", Some("dotPDN LLC")),
            ("IntelliJ IDEA Community Edition 2026.2", Some("JetBrains s.r.o.")),
            ("Respawn Launcher", None),
            ("Spawnpoint Tool", None),
        ] {
            assert_eq!(motivo_protecao(nome, publisher), None, "{nome} não deveria ser protegido");
        }
        let apps = listar(&registro_de_exemplo());
        assert!(apps.iter().find(|a| a.chave == "{VC}").unwrap().protegido.is_some());
    }

    #[test]
    fn protegido_so_passa_com_forcar() {
        let apps = listar(&registro_de_exemplo());
        let vc = "hklm32:{VC}".to_string();
        let zip = "hklm64:7-Zip".to_string();
        let erro = validar_selecao(&apps, &[zip.clone(), vc.clone()], &[]).unwrap_err();
        assert!(erro.contains("protegido") && erro.contains("forçar"), "{erro}");
        let ok = validar_selecao(&apps, &[zip.clone(), vc.clone()], &[vc.clone()]).unwrap();
        assert_eq!(ok.len(), 2);
        // "forçar" sem selecionar, repetido, inexistente, duplicata escondida e lista vazia.
        assert!(validar_selecao(&apps, &[zip.clone()], &[vc.clone()]).is_err());
        assert!(validar_selecao(&apps, &[zip.clone(), zip.clone()], &[]).is_err());
        assert!(validar_selecao(&apps, &["hklm64:Sumiu".into()], &[]).is_err());
        assert!(validar_selecao(&apps, &["hkcu:Dup".into()], &[]).is_err());
        assert!(validar_selecao(&apps, &[], &[]).is_err());
    }

    #[test]
    fn valida_ids() {
        assert_eq!(interpretar_id("hklm64:7-Zip"), Ok((Raiz::Hklm64, "7-Zip")));
        assert_eq!(interpretar_id("hkcu:{A-B}:x"), Ok((Raiz::Hkcu, "{A-B}:x")));
        for ruim in ["", "7-Zip", "hklm:7-Zip", "hklm64:", "hklm64:   ", r"hklm64:a\b", "hklm64:a\nb", "HKLM64:a"] {
            assert!(interpretar_id(ruim).is_err(), "{ruim:?} deveria ser inválido");
        }
        assert!(interpretar_id(&format!("hkcu:{}", "a".repeat(256))).is_err());
    }

    #[test]
    fn bcul_seleciona_pela_chave_e_escapa_xml() {
        let apps = listar(
            &Falso::default().com(Raiz::Hklm64, entrada("A&B<\"x\">'", Some("Nome & <Cia>"))),
        );
        let xml = gerar_bcul(&apps);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<UninstallList "));
        assert!(xml.contains("<Name>Nome &amp; &lt;Cia&gt;</Name>"));
        assert!(xml.contains("<FilterText>A&amp;B&lt;&quot;x&quot;&gt;&apos;</FilterText>"));
        assert!(xml.contains("<ComparisonMethod>Equals</ComparisonMethod>"));
        assert!(xml.contains("<TargetPropertyId>RegistryKeyName</TargetPropertyId>"));
        assert_eq!(xml.matches("<Filter>").count(), 1);
        assert!(xml.trim_end().ends_with("</UninstallList>"));
    }

    #[test]
    fn plano_de_dry_run_tem_os_comandos_exatos() {
        let pasta = Path::new(r"C:\Users\x\AppData\Local\Spawn\tools\bcu\6.3.0");
        let bcul = Path::new(r"C:\Users\x\AppData\Local\Spawn\desinstalacoes\uninstall-1.bcul");
        let com_ponto = comandos_do_plano(pasta, bcul, OpcaoPonto::Criar, Modo::Janela);
        assert_eq!(com_ponto.len(), 4);
        assert_eq!(com_ponto[0], format!(r"{}\BCU-console.exe list /F=json", pasta.display()));
        assert_eq!(
            com_ponto[1],
            format!(r"{}\BCU-console.exe uninstall {} /N /F=json", pasta.display(), bcul.display())
        );
        assert!(com_ponto[2].contains("Checkpoint-Computer"));
        assert_eq!(com_ponto[3], format!(r"{}\BCUninstaller.exe {}", pasta.display(), bcul.display()));
        let sem_ponto = comandos_do_plano(pasta, bcul, OpcaoPonto::Pular, Modo::Janela);
        assert_eq!(sem_ponto.len(), 3);
        assert!(!sem_ponto.iter().any(|c| c.contains("Checkpoint-Computer")));
        // No modo janela, o console nunca desinstala nem limpa restos.
        for c in com_ponto.iter().chain(&sem_ponto) {
            assert!(!c.contains(" /U") && !c.contains(" /J"), "{c}");
        }
    }

    #[test]
    fn plano_do_modo_direto_desinstala_pelo_console_sem_limpar_restos() {
        let pasta = Path::new(r"C:\t\bcu");
        let bcul = Path::new(r"C:\t\l.bcul");
        let c = comandos_do_plano(pasta, bcul, OpcaoPonto::Criar, Modo::Direto);
        assert_eq!(c.len(), 4);
        assert_eq!(c[1], r"C:\t\bcu\BCU-console.exe uninstall C:\t\l.bcul /N /F=json", "pré-checagem antes");
        assert!(c[2].contains("Checkpoint-Computer"), "ponto antes de desinstalar");
        assert_eq!(c[3], r"C:\t\bcu\BCU-console.exe uninstall C:\t\l.bcul /U /Q /F=json");
        assert!(!c.iter().any(|l| l.contains(" /J") || l.contains("BCUninstaller.exe")), "{c:?}");
    }

    #[test]
    fn modo_direto_recusa_protegidos() {
        let apps = listar(&registro_de_exemplo());
        let vc = "hklm32:{VC}".to_string();
        let zip = "hklm64:7-Zip".to_string();
        let com_protegido = validar_selecao(&apps, &[zip.clone(), vc.clone()], &[vc.clone()]).unwrap();
        assert!(validar_modo(Modo::Janela, &com_protegido).is_ok());
        let erro = validar_modo(Modo::Direto, &com_protegido).unwrap_err();
        assert!(erro.contains("janela do BCU"), "{erro}");
        let comum = validar_selecao(&apps, &[zip], &[]).unwrap();
        assert!(validar_modo(Modo::Direto, &comum).is_ok());
    }

    #[test]
    fn modo_vem_do_frontend_em_minusculas() {
        assert_eq!(serde_json::from_str::<Modo>("\"direto\"").unwrap(), Modo::Direto);
        assert_eq!(serde_json::from_str::<Modo>("\"janela\"").unwrap(), Modo::Janela);
        assert!(serde_json::from_str::<Modo>("\"Direto\"").is_err());
    }

    #[test]
    fn limite_do_modo_direto() {
        let min = |d: std::time::Duration| d.as_secs() / 60;
        assert_eq!(min(limite_direto(1)), 30);
        assert_eq!(min(limite_direto(3)), 90);
        assert_eq!(min(limite_direto(50)), 240);
        assert_eq!(min(limite_direto(0)), 30);
    }

    #[test]
    fn nomes_do_bcu_vem_pelo_caminho_da_chave() {
        let apps = listar(&registro_de_exemplo());
        let brave: Vec<AppInstalado> = apps.into_iter().filter(|a| a.chave == "Brave").collect();
        let lista = vec![
            bcu::AppBcu {
                display_name: Some("Brave Browser".into()),
                registry_key_name: Some("Brave".into()),
                registry_path: Some(r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\Brave".into()),
            },
            bcu::AppBcu { display_name: Some("Outro".into()), registry_key_name: None, registry_path: None },
        ];
        assert_eq!(nomes_no_bcu(&brave, &lista), Ok(vec!["Brave Browser".to_string()]));
        assert!(nomes_no_bcu(&brave, &lista[1..]).is_err());
    }

    /// Lê o registro de verdade (somente leitura): `cargo test lista_real -- --ignored --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn lista_real() {
        let apps = listar(&RegistroWindows);
        let mut por_raiz: HashMap<Raiz, usize> = HashMap::new();
        for a in &apps {
            *por_raiz.entry(a.raiz).or_default() += 1;
        }
        let protegidos: Vec<&str> = apps.iter().filter(|a| a.protegido.is_some()).map(|a| a.nome.as_str()).collect();
        println!("{} apps; por raiz {por_raiz:?}; {} protegidos: {protegidos:?}", apps.len(), protegidos.len());
        assert!(!apps.is_empty());
        let ids: HashSet<&str> = apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), apps.len(), "ids repetidos");
        let nomes: HashSet<(String, Option<String>)> =
            apps.iter().map(|a| (a.nome.to_lowercase(), a.versao.clone())).collect();
        assert!(nomes.len() >= apps.len() - 2, "duplicatas visíveis demais");
        for a in &apps {
            assert!(interpretar_id(&a.id).is_ok(), "{} não passa na validação", a.id);
        }
    }

    #[test]
    fn verificacao_relendo_o_registro() {
        let antes = listar(&registro_de_exemplo());
        let alvo: Vec<AppInstalado> =
            antes.into_iter().filter(|a| a.chave == "7-Zip" || a.chave == "Notepad++").collect();
        let depois = Falso::default().com(Raiz::Hklm32, entrada("NOTEPAD++", Some("Notepad++")));
        let r = verificar_remocao(&depois, &alvo);
        let mapa: HashMap<&str, bool> = r.iter().map(|(a, rem)| (a.chave.as_str(), *rem)).collect();
        assert_eq!(mapa["7-Zip"], true, "a chave sumiu");
        assert_eq!(mapa["Notepad++"], false, "a chave continua (comparação sem caixa)");
    }
}
