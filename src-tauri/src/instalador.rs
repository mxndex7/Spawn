//! Instalação em sequência via winget, com fallback para Chocolatey.

use crate::cli::EstadoCli;
use crate::log::Logger;
use crate::runner::{self, hidden_command, Execucao};
use crate::saida;
use crate::validacao;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::Emitter;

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
    /// O app foi instalado, mas o Windows precisa reiniciar para concluir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reboot_required: bool,
}

/// Última linha útil da saída do instalador, para a UI mostrar o andamento.
#[derive(Debug, Serialize, Clone)]
pub struct InstallLogPayload {
    pub id: String,
    pub line: String,
}

/// Contagem do que aconteceu numa execução de `install_apps`.
#[derive(Debug, Serialize, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resumo {
    pub total: usize,
    pub instalados: usize,
    pub ja_instalados: usize,
    pub falhas: usize,
    /// Quantos dos instalados pedem reinicialização.
    pub reinicio_necessario: usize,
}

impl Resumo {
    /// Código de saída do processo: 0 = tudo ok ou já instalado; 1 = ao menos um falhou.
    pub fn codigo_saida(&self) -> i32 {
        if self.falhas > 0 {
            saida::FALHA_INSTALACAO
        } else {
            saida::OK
        }
    }

    fn contar(&mut self, d: Desfecho) {
        self.total += 1;
        match d.status {
            InstallStatus::Success => self.instalados += 1,
            InstallStatus::Skipped => self.ja_instalados += 1,
            InstallStatus::Failed => self.falhas += 1,
            InstallStatus::Installing => {}
        }
        if d.reinicio {
            self.reinicio_necessario += 1;
        }
    }
}

/// Verifica se o `winget` está instalado e acessível, devolvendo a versão.
pub async fn verificar_winget() -> Result<String, String> {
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

async fn choco_disponivel() -> bool {
    hidden_command("choco")
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Tempo máximo por aplicativo, para um instalador travado não prender a fila.
const LIMITE_PADRAO: Duration = Duration::from_secs(30 * 60);

/// Em builds de debug, `DEXWINKIT_TIMEOUT_SEGUNDOS` reduz o limite (para testar o timeout).
fn limite_instalacao() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(s) = std::env::var("DEXWINKIT_TIMEOUT_SEGUNDOS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Duration::from_secs(s);
    }
    LIMITE_PADRAO
}

fn descrever_duracao(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 60 && s % 60 == 0 {
        let m = s / 60;
        format!("{m} minuto{}", if m == 1 { "" } else { "s" })
    } else {
        format!("{s} segundo{}", if s == 1 { "" } else { "s" })
    }
}

/// Resultado de uma tentativa com um motor, já interpretado pelo código de saída.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Resultado {
    Instalado,
    JaInstalado(&'static str),
    ReinicioNecessario,
    Falha,
}

/// Interpreta o código de saída do `winget install`.
///
/// Fonte dos códigos: documento "WinGet return codes" (Microsoft Learn, Windows Package
/// Manager), cujo texto-fonte fica em microsoft/winget-cli,
/// `doc/windows/package-manager/winget/returnCodes.md`:
/// - `0x8A15002B` UPDATE_NOT_APPLICABLE, `0x8A15004F` UPGRADE_VERSION_NOT_NEWER,
///   `0x8A150061` PACKAGE_ALREADY_INSTALLED, `0x8A15010D` INSTALL_ALREADY_INSTALLED:
///   já há versão instalada e nada a fazer;
/// - `0x8A15010E` INSTALL_DOWNGRADE: já existe versão superior instalada;
/// - `0x8A150109` INSTALL_REBOOT_REQUIRED_TO_FINISH e `0x8A15010B` INSTALL_REBOOT_INITIATED:
///   instalado, mas o Windows precisa reiniciar.
/// `0x8A15010A` (reinício necessário *antes* de instalar) e `0x8A150102` (outra instalação em
/// andamento) continuam sendo falhas, só ganham uma dica na mensagem.
fn classificar_winget(codigo: Option<i32>) -> Resultado {
    let Some(codigo) = codigo else {
        return Resultado::Falha;
    };
    match codigo as u32 {
        0 => Resultado::Instalado,
        0x8A15_010E => Resultado::JaInstalado("versão mais nova já instalada"),
        0x8A15_002B | 0x8A15_004F | 0x8A15_0061 | 0x8A15_010D => {
            Resultado::JaInstalado("já instalado")
        }
        0x8A15_0109 | 0x8A15_010B => Resultado::ReinicioNecessario,
        _ => Resultado::Falha,
    }
}

/// Interpreta o código de saída do `choco install`: 1641 e 3010 são sucesso com reinício
/// pendente (https://docs.chocolatey.org/en-us/choco/commands/install/#exit-codes).
fn classificar_choco(codigo: Option<i32>) -> Resultado {
    match codigo {
        Some(0) => Resultado::Instalado,
        Some(1641) | Some(3010) => Resultado::ReinicioNecessario,
        _ => Resultado::Falha,
    }
}

fn dica_winget(codigo: Option<i32>) -> Option<&'static str> {
    match codigo.map(|c| c as u32) {
        Some(0x8A15_010A) => Some("Dica: reinicie o computador e tente novamente."),
        Some(0x8A15_0102) => Some("Dica: outra instalação está em andamento; aguarde e tente novamente."),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Motor {
    Winget,
    Choco,
}

impl Motor {
    fn nome(self) -> &'static str {
        match self {
            Motor::Winget => "winget",
            Motor::Choco => "choco",
        }
    }

    /// Cada argumento é um item separado (nunca uma string de shell).
    fn argumentos(self, pacote: &str) -> Vec<String> {
        let args: &[&str] = match self {
            Motor::Winget => &[
                "install",
                "--id",
                pacote,
                "-e",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
                "--source",
                "winget",
            ],
            Motor::Choco => &["install", pacote, "-y", "--no-progress"],
        };
        args.iter().map(|a| a.to_string()).collect()
    }

    fn classificar(self, codigo: Option<i32>) -> Resultado {
        match self {
            Motor::Winget => classificar_winget(codigo),
            Motor::Choco => classificar_choco(codigo),
        }
    }
}

/// Mensagem de erro: últimas linhas da saída + código de saída (+ dica, se houver).
fn montar_erro(motor: Motor, exec: &Execucao) -> String {
    let mut linhas = exec.cauda.clone();
    let codigo = match exec.codigo {
        Some(c) => format!("código de saída {c} (0x{:08X})", c as u32),
        None => "sem código de saída".to_string(),
    };
    linhas.push(format!("[{} terminou com {codigo}]", motor.nome()));
    if motor.nome() == "winget" {
        if let Some(dica) = dica_winget(exec.codigo) {
            linhas.push(dica.to_string());
        }
    }
    linhas.join("\n")
}

#[derive(Clone, Copy)]
struct Desfecho {
    status: InstallStatus,
    reinicio: bool,
}

/// Contexto de um app em instalação: emite eventos para a UI e registra no log.
struct Alvo<'a> {
    app: &'a tauri::AppHandle,
    logger: &'a Logger,
    item: &'a AppToInstall,
    index: usize,
    total: usize,
}

impl Alvo<'_> {
    fn progresso(
        &self,
        status: InstallStatus,
        message: Option<String>,
        engine: &str,
        reinicio: bool,
    ) -> Desfecho {
        self.logger.registrar(&format!(
            "[{}] {:?} ({engine}){}{}",
            self.item.id,
            status,
            if reinicio { " [reinício necessário]" } else { "" },
            message
                .as_deref()
                .map(|m| format!(": {m}"))
                .unwrap_or_default()
        ));
        let _ = self.app.emit(
            "install-progress",
            InstallProgressPayload {
                id: self.item.id.clone(),
                name: self.item.name.clone(),
                status,
                message,
                index: self.index,
                total: self.total,
                engine: Some(engine.to_string()),
                reboot_required: reinicio,
            },
        );
        Desfecho { status, reinicio }
    }

    fn concluir(&self, resultado: Resultado, engine: &str) -> Desfecho {
        match resultado {
            Resultado::Instalado => self.progresso(InstallStatus::Success, None, engine, false),
            Resultado::JaInstalado(motivo) => {
                self.progresso(InstallStatus::Skipped, Some(motivo.to_string()), engine, false)
            }
            Resultado::ReinicioNecessario => self.progresso(
                InstallStatus::Success,
                Some("instalado; reinicialização necessária".to_string()),
                engine,
                true,
            ),
            Resultado::Falha => self.progresso(InstallStatus::Failed, None, engine, false),
        }
    }

    fn emitir_linha(&self, linha: &str) {
        let _ = self.app.emit(
            "install-log",
            InstallLogPayload {
                id: self.item.id.clone(),
                line: linha.to_string(),
            },
        );
    }
}

/// Roda um motor (winget ou choco) para um pacote. `Err` carrega a mensagem de falha.
async fn executar_motor(motor: Motor, pacote: &str, alvo: &Alvo<'_>) -> Result<Resultado, String> {
    let limite = limite_instalacao();
    let exec = runner::executar(
        motor.nome(),
        &motor.argumentos(pacote),
        limite,
        |linha| {
            alvo.logger
                .registrar(&format!("[{}] {}> {linha}", alvo.item.id, motor.nome()))
        },
        |linha| alvo.emitir_linha(linha),
    )
    .await?;

    if exec.expirou {
        return Err(format!(
            "tempo limite de {} excedido; o processo e seus filhos foram encerrados",
            descrever_duracao(limite)
        ));
    }
    match motor.classificar(exec.codigo) {
        Resultado::Falha => Err(montar_erro(motor, &exec)),
        ok => Ok(ok),
    }
}

async fn instalar_item(alvo: &Alvo<'_>, tem_choco: bool) -> Desfecho {
    alvo.progresso(InstallStatus::Installing, None, "winget", false);

    let winget_err = match executar_motor(Motor::Winget, &alvo.item.winget_id, alvo).await {
        Ok(resultado) => return alvo.concluir(resultado, "winget"),
        Err(e) => e,
    };

    match (&alvo.item.choco_id, tem_choco) {
        (Some(choco_id), true) => {
            alvo.progresso(
                InstallStatus::Installing,
                Some("winget falhou, tentando via Chocolatey...".into()),
                "choco",
                false,
            );
            match executar_motor(Motor::Choco, choco_id, alvo).await {
                Ok(resultado) => alvo.concluir(resultado, "choco"),
                Err(choco_err) => alvo.progresso(
                    InstallStatus::Failed,
                    Some(format!("winget: {winget_err} | choco: {choco_err}")),
                    "choco",
                    false,
                ),
            }
        }
        _ => alvo.progresso(InstallStatus::Failed, Some(winget_err), "winget", false),
    }
}

/// Impede duas instalações simultâneas (por exemplo, auto-start + clique do usuário).
static EM_ANDAMENTO: AtomicBool = AtomicBool::new(false);

pub fn em_andamento() -> bool {
    EM_ANDAMENTO.load(Ordering::Acquire)
}

struct GuardaDeInstalacao;

impl GuardaDeInstalacao {
    fn tentar() -> Result<Self, String> {
        if crate::uninstall::em_andamento() {
            return Err("há uma desinstalação em andamento".into());
        }
        EM_ANDAMENTO
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| "já existe uma instalação em andamento".to_string())
    }
}

impl Drop for GuardaDeInstalacao {
    fn drop(&mut self) {
        EM_ANDAMENTO.store(false, Ordering::Release);
    }
}

/// Instala os apps em sequência via winget, com fallback para Chocolatey quando o winget
/// falha e há `choco_id`. Emite `install-progress` antes/depois de cada app e `install-log`
/// com a última linha de saída enquanto o instalador roda.
async fn instalar_lista(
    app: &tauri::AppHandle,
    logger: &Logger,
    apps: Vec<AppToInstall>,
) -> Result<Resumo, String> {
    for (i, item) in apps.iter().enumerate() {
        let rotulo = format!("app {} ({})", i + 1, item.name);
        validacao::validar_ids(&rotulo, &item.id, &item.winget_id, item.choco_id.as_deref())?;
        if !validacao::nome_valido(&item.name) {
            return Err(format!("{rotulo}: nome inválido"));
        }
    }
    let _guarda = GuardaDeInstalacao::tentar()?;

    let total = apps.len();
    let tem_choco = choco_disponivel().await;
    logger.registrar(&format!(
        "instalação iniciada: {total} app(s); chocolatey {}",
        if tem_choco { "disponível" } else { "indisponível" }
    ));

    let mut resumo = Resumo::default();
    for (index, item) in apps.iter().enumerate() {
        let alvo = Alvo {
            app,
            logger,
            item,
            index,
            total,
        };
        resumo.contar(instalar_item(&alvo, tem_choco).await);
    }

    logger.registrar(&format!(
        "instalação concluída: {} instalado(s), {} já instalado(s), {} falha(s), {} pedem reinício; log em {}",
        resumo.instalados,
        resumo.ja_instalados,
        resumo.falhas,
        resumo.reinicio_necessario,
        logger.caminho().display()
    ));
    Ok(resumo)
}

/// Comando do frontend. Quando a instalação foi disparada pelo `--auto` (`modo_auto`), registra
/// o código de saída do processo e, com `--fechar-ao-final`, encerra o app ao terminar
/// (inclusive se a instalação nem conseguiu começar, para não deixar um script preso).
#[tauri::command]
pub async fn install_apps(
    app: tauri::AppHandle,
    logger: tauri::State<'_, Logger>,
    cli: tauri::State<'_, EstadoCli>,
    apps: Vec<AppToInstall>,
    modo_auto: Option<bool>,
) -> Result<Resumo, String> {
    let resultado = instalar_lista(&app, &logger, apps).await;

    if modo_auto.unwrap_or(false) && cli.config.auto {
        let codigo = match &resultado {
            Ok(resumo) => resumo.codigo_saida(),
            Err(e) => {
                logger.registrar(&format!("ERRO: a instalação não pôde ser executada: {e}"));
                saida::FALHA_INSTALACAO
            }
        };
        cli.definir_codigo(codigo);
        logger.registrar(&format!("código de saída: {codigo}"));
        if cli.config.fechar_ao_final {
            app.exit(codigo);
        }
    }
    resultado
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mapeia_codigos_do_winget() {
        let c = |v: u32| Some(v as i32);
        assert_eq!(classificar_winget(Some(0)), Resultado::Instalado);
        for nada_a_fazer in [0x8A15_002B, 0x8A15_004F, 0x8A15_0061, 0x8A15_010D] {
            assert_eq!(
                classificar_winget(c(nada_a_fazer)),
                Resultado::JaInstalado("já instalado"),
                "0x{nada_a_fazer:08X}"
            );
        }
        assert_eq!(
            classificar_winget(c(0x8A15_010E)),
            Resultado::JaInstalado("versão mais nova já instalada")
        );
        for reinicio in [0x8A15_0109, 0x8A15_010B] {
            assert_eq!(classificar_winget(c(reinicio)), Resultado::ReinicioNecessario);
        }
        // Falhas: reinício necessário ANTES de instalar, outra instalação em andamento,
        // pacote não encontrado, erro genérico e processo sem código.
        for falha in [0x8A15_010A, 0x8A15_0102, 0x8A15_0014, 1] {
            assert_eq!(classificar_winget(c(falha)), Resultado::Falha, "0x{falha:08X}");
        }
        assert_eq!(classificar_winget(None), Resultado::Falha);
    }

    #[test]
    fn mapeia_codigos_do_choco() {
        assert_eq!(classificar_choco(Some(0)), Resultado::Instalado);
        assert_eq!(classificar_choco(Some(1641)), Resultado::ReinicioNecessario);
        assert_eq!(classificar_choco(Some(3010)), Resultado::ReinicioNecessario);
        assert_eq!(classificar_choco(Some(1)), Resultado::Falha);
        assert_eq!(classificar_choco(None), Resultado::Falha);
    }

    #[test]
    fn codigo_de_saida_do_processo() {
        let mut r = Resumo::default();
        assert_eq!(r.codigo_saida(), 0, "vazio conta como ok");
        r.contar(Desfecho { status: InstallStatus::Success, reinicio: true });
        r.contar(Desfecho { status: InstallStatus::Skipped, reinicio: false });
        assert_eq!(r.codigo_saida(), 0, "instalado + já instalado = ok");
        assert_eq!((r.total, r.instalados, r.ja_instalados, r.reinicio_necessario), (2, 1, 1, 1));
        r.contar(Desfecho { status: InstallStatus::Failed, reinicio: false });
        assert_eq!(r.codigo_saida(), 1, "uma falha basta");
    }

    #[test]
    fn argumentos_sao_itens_separados() {
        let args = Motor::Winget.argumentos("Notepad++.Notepad++");
        assert_eq!(args[..3], ["install", "--id", "Notepad++.Notepad++"]);
        assert!(args.iter().all(|a| !a.contains(' ')));
        assert_eq!(Motor::Choco.argumentos("git"), ["install", "git", "-y", "--no-progress"]);
    }

    #[test]
    fn mensagem_de_erro_tem_cauda_codigo_e_dica() {
        let exec = Execucao {
            codigo: Some(0x8A15_010Au32 as i32),
            expirou: false,
            cauda: vec!["linha 1".into(), "linha 2".into()],
        };
        let msg = montar_erro(Motor::Winget, &exec);
        assert!(msg.starts_with("linha 1\nlinha 2\n"), "{msg}");
        assert!(msg.contains("0x8A15010A"), "{msg}");
        assert!(msg.contains("reinicie"), "{msg}");
        let msg_choco = montar_erro(Motor::Choco, &exec);
        assert!(!msg_choco.contains("reinicie"), "dica é só do winget");
    }

    #[test]
    fn descreve_duracoes() {
        assert_eq!(descrever_duracao(Duration::from_secs(1800)), "30 minutos");
        assert_eq!(descrever_duracao(Duration::from_secs(60)), "1 minuto");
        assert_eq!(descrever_duracao(Duration::from_secs(2)), "2 segundos");
        assert_eq!(descrever_duracao(Duration::from_secs(90)), "90 segundos");
    }
}
