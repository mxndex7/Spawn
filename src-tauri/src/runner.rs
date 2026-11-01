//! Execução de processos externos (winget/choco) com saída em streaming, timeout real
//! (mata a árvore inteira de processos) e buffer das últimas linhas para mensagens de erro.

use std::collections::VecDeque;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Quantas linhas finais da saída ficam guardadas para compor a mensagem de erro.
pub const LINHAS_DE_CAUDA: usize = 40;

/// Intervalo mínimo entre eventos `install-log` de um mesmo app.
pub const INTERVALO_LOG_UI: Duration = Duration::from_millis(250);

/// Uma linha sem quebra maior que isso é entregue mesmo assim (evita crescer sem limite).
const MAX_BYTES_LINHA: usize = 64 * 1024;

/// Tempo que esperamos a saída restante depois que o processo termina; netos que herdaram
/// os pipes poderiam segurá-los abertos indefinidamente.
const TEMPO_DRENAGEM: Duration = Duration::from_secs(2);

/// Linhas sem informação: vazias, spinners do winget (`- \ | /`) e barras de progresso.
fn linha_descartavel(linha: &str) -> bool {
    linha.is_empty()
        || linha.chars().all(|c| matches!(c, '-' | '\\' | '|' | '/'))
        || linha.contains(['█', '▒'])
}

/// Divide a saída em linhas por `\r` e `\n` (o winget redesenha a linha com `\r`),
/// descartando as inúteis. Guarda o resto incompleto entre chamadas.
#[derive(Default)]
pub struct DivisorDeLinhas {
    pendente: Vec<u8>,
}

impl DivisorDeLinhas {
    pub fn alimentar(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut linhas = Vec::new();
        for &b in bytes {
            if b == b'\r' || b == b'\n' {
                self.fechar_linha(&mut linhas);
            } else {
                self.pendente.push(b);
                if self.pendente.len() >= MAX_BYTES_LINHA {
                    self.fechar_linha(&mut linhas);
                }
            }
        }
        linhas
    }

    /// Entrega o que sobrou (saída que não terminou com quebra de linha).
    pub fn finalizar(&mut self) -> Vec<String> {
        let mut linhas = Vec::new();
        self.fechar_linha(&mut linhas);
        linhas
    }

    fn fechar_linha(&mut self, saida: &mut Vec<String>) {
        if self.pendente.is_empty() {
            return;
        }
        // Só decodifica linhas completas, então um caractere UTF-8 partido entre duas
        // leituras nunca é cortado ('\r' e '\n' não aparecem dentro de sequências multibyte).
        let texto = String::from_utf8_lossy(&self.pendente).trim().to_string();
        self.pendente.clear();
        if !linha_descartavel(&texto) {
            saida.push(texto);
        }
    }
}

/// Limita a frequência de eventos para a UI sem perder a última linha: o que chega dentro
/// do intervalo fica pendente e é liberado por `liberar` num tick posterior.
pub struct LimitadorDeEventos {
    intervalo: Duration,
    ultimo: Option<Instant>,
    pendente: Option<String>,
}

impl LimitadorDeEventos {
    pub fn novo(intervalo: Duration) -> Self {
        Self {
            intervalo,
            ultimo: None,
            pendente: None,
        }
    }

    pub fn oferecer(&mut self, linha: String, agora: Instant) -> Option<String> {
        if self.dentro_do_intervalo(agora) {
            self.pendente = Some(linha);
            None
        } else {
            self.ultimo = Some(agora);
            self.pendente = None;
            Some(linha)
        }
    }

    pub fn liberar(&mut self, agora: Instant) -> Option<String> {
        if self.pendente.is_some() && !self.dentro_do_intervalo(agora) {
            self.ultimo = Some(agora);
            self.pendente.take()
        } else {
            None
        }
    }

    fn dentro_do_intervalo(&self, agora: Instant) -> bool {
        self.ultimo
            .is_some_and(|u| agora.saturating_duration_since(u) < self.intervalo)
    }
}

#[derive(Debug)]
pub struct Execucao {
    /// Código de saída (`None` se o processo foi encerrado sem código).
    pub codigo: Option<i32>,
    /// `true` se estourou o tempo limite (a árvore de processos foi encerrada).
    pub expirou: bool,
    /// Últimas linhas úteis da saída (stdout + stderr).
    pub cauda: Vec<String>,
}

/// Encerra o processo e todos os filhos (instaladores costumam criar processos filhos).
async fn matar_arvore(pid: Option<u32>) {
    if let Some(pid) = pid {
        let _ = hidden_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output()
            .await;
    }
}

fn ler_fluxo<R>(mut leitor: R, indice: usize, tx: mpsc::UnboundedSender<(usize, Vec<u8>)>)
-> tokio::task::JoinHandle<()>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut buf = [0u8; 4096];
        loop {
            match leitor.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send((indice, buf[..n].to_vec())).is_err() {
                        break;
                    }
                }
            }
        }
    })
}


/// Recebe as linhas úteis: grava no log, repassa à UI (limitado) e mantém a cauda.
struct Coletor<F, G> {
    ao_linha: F,
    ao_progresso: G,
    limitador: LimitadorDeEventos,
    cauda: VecDeque<String>,
}

impl<F: FnMut(&str), G: FnMut(&str)> Coletor<F, G> {
    fn linha(&mut self, linha: String) {
        (self.ao_linha)(&linha);
        if let Some(l) = self.limitador.oferecer(linha.clone(), Instant::now()) {
            (self.ao_progresso)(&l);
        }
        if self.cauda.len() == LINHAS_DE_CAUDA {
            self.cauda.pop_front();
        }
        self.cauda.push_back(linha);
    }

    /// Libera a última linha que ficou retida pelo limitador.
    fn tique(&mut self) {
        if let Some(l) = self.limitador.liberar(Instant::now()) {
            (self.ao_progresso)(&l);
        }
    }
}

/// Executa `programa` e lê stdout/stderr incrementalmente.
///
/// - `ao_linha`: chamada para toda linha útil (para o arquivo de log);
/// - `ao_progresso`: chamada para a última linha útil, no máximo ~4 vezes por segundo;
/// - ao estourar `limite` o processo e seus filhos são encerrados e `expirou` fica `true`.
///
/// `Err` só para falha ao iniciar o processo.
pub async fn executar<F, G>(
    programa: &str,
    args: &[String],
    limite: Duration,
    ao_linha: F,
    ao_progresso: G,
) -> Result<Execucao, String>
where
    F: FnMut(&str),
    G: FnMut(&str),
{
    let mut cmd = hidden_command(programa);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut filho = cmd
        .spawn()
        .map_err(|e| format!("não foi possível executar {programa}: {e}"))?;
    let pid = filho.id();

    let (tx, mut rx) = mpsc::unbounded_channel::<(usize, Vec<u8>)>();
    let mut leitores = Vec::new();
    if let Some(saida) = filho.stdout.take() {
        leitores.push(ler_fluxo(saida, 0, tx.clone()));
    }
    if let Some(erro) = filho.stderr.take() {
        leitores.push(ler_fluxo(erro, 1, tx.clone()));
    }
    drop(tx);

    let mut divisores = [DivisorDeLinhas::default(), DivisorDeLinhas::default()];
    let mut coletor = Coletor {
        ao_linha,
        ao_progresso,
        limitador: LimitadorDeEventos::novo(INTERVALO_LOG_UI),
        cauda: VecDeque::with_capacity(LINHAS_DE_CAUDA),
    };

    let prazo = tokio::time::sleep(limite);
    tokio::pin!(prazo);
    let mut tique = tokio::time::interval(INTERVALO_LOG_UI);
    tique.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut codigo = None;
    let mut expirou = false;
    let mut terminou = false;
    let mut fluxo_aberto = true;

    while !(terminou && !fluxo_aberto) {
        tokio::select! {
            msg = rx.recv(), if fluxo_aberto => match msg {
                Some((i, bytes)) => {
                    for linha in divisores[i].alimentar(&bytes) {
                        coletor.linha(linha);
                    }
                }
                None => fluxo_aberto = false,
            },
            status = filho.wait(), if !terminou => {
                terminou = true;
                codigo = status.ok().and_then(|s| s.code());
            }
            _ = &mut prazo, if !terminou => {
                expirou = true;
                matar_arvore(pid).await;
                let _ = filho.start_kill();
                codigo = filho.wait().await.ok().and_then(|s| s.code());
                terminou = true;
            }
            _ = tique.tick() => coletor.tique(),
        }

        if terminou && fluxo_aberto {
            // O processo acabou: recolhe o que ainda estiver nos pipes, sem esperar para sempre.
            let _ = tokio::time::timeout(TEMPO_DRENAGEM, async {
                while let Some((i, bytes)) = rx.recv().await {
                    for linha in divisores[i].alimentar(&bytes) {
                        coletor.linha(linha);
                    }
                }
            })
            .await;
            fluxo_aberto = false;
        }
    }

    for divisor in &mut divisores {
        for linha in divisor.finalizar() {
            coletor.linha(linha);
        }
    }
    for leitor in leitores {
        leitor.abort();
    }

    Ok(Execucao {
        codigo,
        expirou,
        cauda: coletor.cauda.into_iter().collect(),
    })
}

/// Saída completa de um processo curto, sem nenhum filtro de linhas.
#[derive(Debug)]
pub struct Captura {
    pub codigo: Option<i32>,
    pub expirou: bool,
    pub saida: Vec<u8>,
    pub erro: Vec<u8>,
}

/// Executa `programa` e devolve stdout/stderr **crus** (para saídas em tabela, onde as linhas
/// de separação e os espaços importam e `executar` os descartaria). Mesmo comando sem janela,
/// mesmo timeout com encerramento da árvore de processos.
pub async fn capturar(
    programa: &str,
    args: &[String],
    limite: Duration,
) -> Result<Captura, String> {
    let mut cmd = hidden_command(programa);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut filho = cmd
        .spawn()
        .map_err(|e| format!("não foi possível executar {programa}: {e}"))?;
    let pid = filho.id();
    let mut so = filho.stdout.take();
    let mut se = filho.stderr.take();

    let leitura = async {
        let (mut saida, mut erro) = (Vec::new(), Vec::new());
        tokio::join!(
            async {
                if let Some(s) = so.as_mut() {
                    let _ = s.read_to_end(&mut saida).await;
                }
            },
            async {
                if let Some(s) = se.as_mut() {
                    let _ = s.read_to_end(&mut erro).await;
                }
            }
        );
        (saida, erro)
    };
    tokio::pin!(leitura);

    tokio::select! {
        (saida, erro) = &mut leitura => {
            let codigo = filho.wait().await.ok().and_then(|s| s.code());
            Ok(Captura { codigo, expirou: false, saida, erro })
        }
        _ = tokio::time::sleep(limite) => {
            matar_arvore(pid).await;
            let _ = filho.start_kill();
            let _ = filho.wait().await;
            Ok(Captura { codigo: None, expirou: true, saida: Vec::new(), erro: Vec::new() })
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    async fn captura_devolve_saida_crua_e_codigo() {
        // Linha só de hífens e espaços à esquerda seriam descartados por `executar`.
        let script = "[Console]::Out.Write('---------'+[char]10+'  x  y'+[char]10); [Console]::Error.Write('e'); exit 3";
        let args: Vec<String> = ["-NoProfile", "-NonInteractive", "-Command", script]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let c = capturar("powershell", &args, Duration::from_secs(60)).await.unwrap();
        assert_eq!(c.codigo, Some(3));
        assert!(!c.expirou);
        assert_eq!(String::from_utf8_lossy(&c.saida), "---------\n  x  y\n");
        assert_eq!(c.erro, b"e");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn captura_respeita_o_timeout() {
        let args: Vec<String> = ["-NoProfile", "-NonInteractive", "-Command", "Start-Sleep 60"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let inicio = Instant::now();
        let c = capturar("powershell", &args, Duration::from_secs(2)).await.unwrap();
        assert!(c.expirou);
        assert!(inicio.elapsed() < Duration::from_secs(20));
    }

    fn alimentar_tudo(partes: &[&[u8]]) -> Vec<String> {
        let mut d = DivisorDeLinhas::default();
        let mut saida = Vec::new();
        for p in partes {
            saida.extend(d.alimentar(p));
        }
        saida.extend(d.finalizar());
        saida
    }

    #[test]
    fn divide_por_cr_e_lf_e_descarta_lixo() {
        let saida = alimentar_tudo(&[b"Baixando 10%\rBaixando 50%\r\n  - \r\\\r|\r/\r\nPronto\n\n"]);
        assert_eq!(saida, ["Baixando 10%", "Baixando 50%", "Pronto"]);
    }

    #[test]
    fn descarta_barras_de_progresso() {
        let barra = "  ██████▒▒▒▒▒▒  45%";
        let entrada = format!("{barra}\r\nInstalando\r\n");
        assert_eq!(alimentar_tudo(&[entrada.as_bytes()]), ["Instalando"]);
    }

    #[test]
    fn junta_linha_partida_entre_leituras_e_nao_corta_utf8() {
        let texto = "instalação concluída".as_bytes();
        // Corta no meio do "ç" (2 bytes).
        let corte = texto.iter().position(|&b| b == 0xC3).unwrap() + 1;
        let saida = alimentar_tudo(&[&texto[..corte], &texto[corte..], b"\rfim"]);
        assert_eq!(saida, ["instalação concluída", "fim"]);
    }

    #[test]
    fn bytes_invalidos_nao_derrubam() {
        let saida = alimentar_tudo(&[b"ok\xFF\xFEok\n"]);
        assert_eq!(saida.len(), 1);
        assert!(saida[0].starts_with("ok") && saida[0].ends_with("ok"));
    }

    #[test]
    fn limitador_segura_e_libera_a_ultima_linha() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut l = LimitadorDeEventos::novo(ms(250));
        assert_eq!(l.oferecer("a".into(), t0), Some("a".into()));
        assert_eq!(l.oferecer("b".into(), t0 + ms(100)), None);
        assert_eq!(l.oferecer("c".into(), t0 + ms(200)), None);
        assert_eq!(l.liberar(t0 + ms(240)), None, "ainda dentro do intervalo");
        assert_eq!(l.liberar(t0 + ms(260)), Some("c".into()), "só a última linha");
        assert_eq!(l.liberar(t0 + ms(600)), None, "nada pendente");
        assert_eq!(l.oferecer("d".into(), t0 + ms(700)), Some("d".into()));
    }

    /// Roda um script PowerShell inofensivo pelo runner; devolve o resultado e as linhas vistas.
    #[cfg(windows)]
    async fn powershell(script: &str, limite: Duration) -> (Result<Execucao, String>, Vec<String>) {
        let args: Vec<String> = ["-NoProfile", "-NonInteractive", "-Command", script]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut linhas = Vec::new();
        let r = executar("powershell", &args, limite, |l| linhas.push(l.to_string()), |_| {}).await;
        (r, linhas)
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn le_saida_com_cr_e_devolve_codigo() {
        // Escreve com \r (como o winget), spinner e barra; stderr; e sai com 7.
        let script = "[Console]::Out.Write('um'+[char]13+'dois'+[char]13+[char]10+'-'+[char]13+'\\'+[char]13+'tres'+[char]10); [Console]::Error.Write('erro'+[char]10); exit 7";
        let (r, linhas) = powershell(script, Duration::from_secs(60)).await;
        let r = r.unwrap();
        assert_eq!(r.codigo, Some(7));
        assert!(!r.expirou);
        for esperado in ["um", "dois", "tres", "erro"] {
            assert!(linhas.iter().any(|l| l == esperado), "faltou {esperado}: {linhas:?}");
        }
        assert!(!linhas.iter().any(|l| l == "-" || l == "\\"), "spinner vazou: {linhas:?}");
        assert_eq!(r.cauda.len(), linhas.len());
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn cauda_guarda_so_as_ultimas_linhas() {
        let script = "1..100 | ForEach-Object { 'linha ' + $_ }";
        let (r, _) = powershell(script, Duration::from_secs(60)).await;
        let r = r.unwrap();
        assert_eq!(r.cauda.len(), LINHAS_DE_CAUDA);
        assert_eq!(r.cauda.last().unwrap(), "linha 100");
        assert_eq!(r.cauda.first().unwrap(), "linha 61");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn timeout_mata_o_processo_e_os_filhos() {
        let marcador = std::env::temp_dir().join(format!("dexkit-filho-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&marcador);
        // O pai cria um neto que gravaria o marcador após 5 s; o pai dorme 60 s.
        let script = format!(
            "Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile','-Command','Start-Sleep 5; Set-Content {} ok'; Start-Sleep 60",
            marcador.display()
        );
        let inicio = Instant::now();
        let (r, _) = powershell(&script, Duration::from_secs(2)).await;
        let r = r.unwrap();
        assert!(r.expirou);
        assert!(inicio.elapsed() < Duration::from_secs(20), "demorou demais para encerrar");
        // Se o neto sobrevivesse, o marcador apareceria por volta de 5 s.
        tokio::time::sleep(Duration::from_secs(6)).await;
        let sobreviveu = marcador.exists();
        let _ = std::fs::remove_file(&marcador);
        assert!(!sobreviveu, "o processo filho sobreviveu ao timeout");
    }

    #[tokio::test]
    async fn falha_ao_iniciar_vira_erro() {
        let r = executar("dexkit-programa-inexistente", &[], Duration::from_secs(5), |_| {}, |_| {}).await;
        assert!(r.unwrap_err().contains("não foi possível executar"));
    }
}
