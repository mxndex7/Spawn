//! Modo linha de comando: argumentos, validação do perfil, plano (`--dry-run`) e estado
//! compartilhado com a instalação automática (`--auto`).

use crate::log::Logger;
use crate::perfil::{self, PerfilCarregado};
use crate::saida;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};

pub const AJUDA: &str = "\
Dex WinKit - instalador de apps pós-formatação (winget, com fallback para Chocolatey)

USO:
  dex-winkit.exe [opções]

OPÇÕES:
  --perfil <arquivo>   Abre a interface com os apps do perfil (.dexkit.json) já marcados
  --auto               Com --perfil: inicia a instalação assim que a janela abre
  --dry-run            Com --perfil: valida o perfil, imprime o plano e sai sem instalar
  --log <arquivo>      Grava o log neste arquivo
                       (padrão: %LOCALAPPDATA%\\DexWinKit\\logs\\<data-hora>.log)
  --fechar-ao-final    Com --auto: fecha o app quando a instalação terminar
  --help, -h           Mostra esta ajuda

CÓDIGOS DE SAÍDA:
  0  tudo instalado ou já instalado
  1  ao menos um app falhou
  2  perfil inválido ou ilegível (também: argumentos inválidos)
  3  winget indisponível

Observação: o programa é de interface gráfica; para esperar o resultado e ler o código de
saída no PowerShell use: (Start-Process .\\dex-winkit.exe -ArgumentList '--perfil','x.dexkit.json','--dry-run' -Wait -PassThru).ExitCode
";

#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Argumentos {
    pub perfil: Option<PathBuf>,
    pub auto: bool,
    pub dry_run: bool,
    pub log: Option<PathBuf>,
    pub fechar_ao_final: bool,
    pub ajuda: bool,
}

fn valor_de(opcao: &str, proximo: Option<String>) -> Result<PathBuf, String> {
    match proximo {
        Some(v) if !v.starts_with("--") && !v.is_empty() => Ok(PathBuf::from(v)),
        _ => Err(format!("{opcao} exige um caminho de arquivo")),
    }
}

/// Interpreta os argumentos (sem o nome do executável).
pub fn interpretar<I: IntoIterator<Item = String>>(args: I) -> Result<Argumentos, String> {
    let args: Vec<String> = args.into_iter().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(Argumentos { ajuda: true, ..Default::default() });
    }

    let mut r = Argumentos::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let (opcao, valor_junto) = match arg.split_once('=') {
            Some((o, v)) if o.starts_with("--") => (o.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        match opcao.as_str() {
            "--perfil" => {
                if r.perfil.is_some() {
                    return Err("--perfil foi informado mais de uma vez".into());
                }
                r.perfil = Some(valor_de("--perfil", valor_junto.or_else(|| it.next()))?);
            }
            "--log" => {
                if r.log.is_some() {
                    return Err("--log foi informado mais de uma vez".into());
                }
                r.log = Some(valor_de("--log", valor_junto.or_else(|| it.next()))?);
            }
            "--auto" | "--dry-run" | "--fechar-ao-final" if valor_junto.is_some() => {
                return Err(format!("{opcao} não recebe valor"));
            }
            "--auto" => r.auto = true,
            "--dry-run" => r.dry_run = true,
            "--fechar-ao-final" => r.fechar_ao_final = true,
            _ => return Err(format!("argumento desconhecido: {arg}")),
        }
    }

    if r.perfil.is_none() && (r.auto || r.dry_run) {
        let quem = if r.dry_run { "--dry-run" } else { "--auto" };
        return Err(format!("{quem} exige --perfil <arquivo>"));
    }
    if r.fechar_ao_final && !r.auto {
        return Err("--fechar-ao-final só faz sentido junto com --auto".into());
    }
    Ok(r)
}

/// O que a UI precisa saber ao iniciar.
#[derive(Debug, Default, Clone)]
pub struct Configuracao {
    pub perfil: Option<PerfilCarregado>,
    pub auto: bool,
    pub fechar_ao_final: bool,
}

/// Estado gerenciado pelo Tauri: configuração da CLI e código de saída da execução `--auto`.
pub struct EstadoCli {
    pub config: Configuracao,
    codigo_saida: AtomicI32,
}

impl EstadoCli {
    pub fn novo(config: Configuracao) -> Self {
        Self {
            config,
            codigo_saida: AtomicI32::new(-1),
        }
    }

    pub fn definir_codigo(&self, codigo: i32) {
        self.codigo_saida.store(codigo, Ordering::SeqCst);
    }

    /// Código de saída da instalação `--auto`, se ela já terminou.
    pub fn codigo(&self) -> Option<i32> {
        match self.codigo_saida.load(Ordering::SeqCst) {
            c if c >= 0 => Some(c),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum Inicio {
    AbrirUi(Configuracao),
    Sair(i32),
}

/// Saída das mensagens: console (parte "ao vivo") + log.
pub struct Saida<'a> {
    pub logger: &'a Logger,
    pub imprimir: &'a mut dyn FnMut(&str, bool),
}

impl Saida<'_> {
    fn info(&mut self, msg: &str) {
        (self.imprimir)(msg, false);
        self.logger.registrar(msg);
    }

    fn erro(&mut self, msg: &str) {
        (self.imprimir)(msg, true);
        self.logger.registrar(&format!("ERRO: {msg}"));
    }
}

fn linha_do_plano(i: usize, total: usize, app: &perfil::AppResolvido) -> String {
    let choco = app
        .choco_id
        .as_deref()
        .map(|c| format!("choco: {c}"))
        .unwrap_or_else(|| "sem fallback choco".into());
    let origem = if app.customizado { " [fora do catálogo]" } else { "" };
    format!(
        "  [{}/{total}] {} (winget: {}; {choco}){origem}",
        i + 1,
        app.nome,
        app.winget_id
    )
}

/// Carrega o perfil e decide o que fazer: sair com um código (perfil inválido, `--dry-run`,
/// winget indisponível com `--auto`) ou abrir a UI. `verificar_winget` só é chamado quando
/// necessário (`--dry-run` e `--auto`).
pub fn preparar(
    args: &Argumentos,
    verificar_winget: impl FnOnce() -> Result<String, String>,
    elevado: bool,
    saida_: &mut Saida<'_>,
) -> Inicio {
    saida_.logger.registrar(&format!("Dex WinKit iniciado (CLI): {args:?}"));

    let perfil = match &args.perfil {
        Some(caminho) => match perfil::ler_arquivo(caminho) {
            Ok(p) => Some(perfil::resolver(&p)),
            Err(e) => {
                saida_.erro(&format!("perfil inválido: {e}"));
                return Inicio::Sair(saida::PERFIL_INVALIDO);
            }
        },
        None => None,
    };

    if args.dry_run {
        let perfil = perfil.expect("--dry-run exige --perfil (garantido por interpretar)");
        saida_.info(&format!("Perfil \"{}\": {} app(s)", perfil.nome, perfil.apps.len()));
        match verificar_winget() {
            Ok(v) => saida_.info(&format!("winget disponível (versão {v})")),
            Err(e) => saida_.info(&format!("AVISO: winget indisponível: {e}")),
        }
        saida_.info("Plano de instalação (--dry-run: nada será instalado), na ordem:");
        for (i, app) in perfil.apps.iter().enumerate() {
            saida_.info(&linha_do_plano(i, perfil.apps.len(), app));
        }
        saida_.info(&format!("Log: {}", saida_.logger.caminho().display()));
        return Inicio::Sair(saida::OK);
    }

    if args.auto {
        if !elevado {
            saida_.info("AVISO: o app não está elevado; instaladores podem pedir UAC ou falhar");
        }
        let perfil_ref = perfil.as_ref().expect("--auto exige --perfil");
        if perfil_ref.apps.is_empty() {
            saida_.info("O perfil não tem apps; nada a fazer");
            return Inicio::Sair(saida::OK);
        }
        if let Err(e) = verificar_winget() {
            saida_.erro(&format!("winget indisponível: {e}"));
            return Inicio::Sair(saida::WINGET_INDISPONIVEL);
        }
    }

    Inicio::AbrirUi(Configuracao {
        perfil,
        auto: args.auto,
        fechar_ao_final: args.fechar_ao_final,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;

    fn args(v: &[&str]) -> Result<Argumentos, String> {
        interpretar(v.iter().map(|s| s.to_string()))
    }

    #[test]
    fn sem_argumentos_e_tudo_desligado() {
        assert_eq!(args(&[]).unwrap(), Argumentos::default());
    }

    #[test]
    fn interpreta_combinacao_completa() {
        let a = args(&["--perfil", "x.dexkit.json", "--auto", "--fechar-ao-final", "--log", "l.log"]).unwrap();
        assert_eq!(a.perfil, Some(PathBuf::from("x.dexkit.json")));
        assert_eq!(a.log, Some(PathBuf::from("l.log")));
        assert!(a.auto && a.fechar_ao_final && !a.dry_run && !a.ajuda);
    }

    #[test]
    fn aceita_forma_com_igual_e_caminhos_com_espaco() {
        let a = args(&["--perfil=C:\\meus perfis\\a b.dexkit.json", "--dry-run"]).unwrap();
        assert_eq!(a.perfil, Some(PathBuf::from("C:\\meus perfis\\a b.dexkit.json")));
        assert!(a.dry_run);
    }

    #[test]
    fn ajuda_vence_o_resto() {
        assert!(args(&["--help"]).unwrap().ajuda);
        assert!(args(&["-h"]).unwrap().ajuda);
        assert!(args(&["--auto", "--help"]).unwrap().ajuda, "mesmo com combinação inválida");
    }

    #[test]
    fn rejeita_uso_incorreto() {
        for (entrada, trecho) in [
            (vec!["--perfil"], "exige um caminho"),
            (vec!["--perfil", "--auto"], "exige um caminho"),
            (vec!["--log"], "exige um caminho"),
            (vec!["--auto"], "exige --perfil"),
            (vec!["--dry-run"], "exige --perfil"),
            (vec!["--perfil", "a.json", "--fechar-ao-final"], "junto com --auto"),
            (vec!["--perfil", "a.json", "--perfil", "b.json"], "mais de uma vez"),
            (vec!["--auto=1", "--perfil", "a.json"], "não recebe valor"),
            (vec!["--foo"], "desconhecido"),
            (vec!["arquivo.json"], "desconhecido"),
        ] {
            let erro = args(&entrada).unwrap_err();
            assert!(erro.contains(trecho), "{entrada:?} -> {erro}");
        }
    }

    // ---- preparar ----

    struct Cenario {
        pasta: PathBuf,
    }

    impl Cenario {
        fn novo(nome: &str) -> Self {
            let pasta = std::env::temp_dir().join(format!("dexkit-cli-{nome}-{}", std::process::id()));
            fs::create_dir_all(&pasta).unwrap();
            Self { pasta }
        }
        fn perfil(&self, conteudo: &str) -> PathBuf {
            let p = self.pasta.join("p.dexkit.json");
            fs::write(&p, conteudo).unwrap();
            p
        }
        fn logger(&self) -> Logger {
            Logger::novo(self.pasta.join("t.log"))
        }
    }

    impl Drop for Cenario {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.pasta);
        }
    }

    const PERFIL_OK: &str = r#"{"versao":1,"nome":"Meu setup","criado_em":"2026-11-01T14:00:00Z","apps":[
        {"id":"git","nome":"Git","winget_id":"Git.Git","choco_id":"git"},
        {"id":"xpto","nome":"Xpto","winget_id":"Vendor.Xpto","choco_id":null}]}"#;

    fn rodar(
        a: &Argumentos,
        cenario: &Cenario,
        winget: Result<String, String>,
    ) -> (Inicio, Vec<String>, bool) {
        let logger = cenario.logger();
        let mut linhas = Vec::new();
        let mut teve_erro = false;
        let mut imprimir = |m: &str, erro: bool| {
            linhas.push(m.to_string());
            teve_erro |= erro;
        };
        let mut saida_ = Saida { logger: &logger, imprimir: &mut imprimir };
        let r = preparar(a, || winget, true, &mut saida_);
        (r, linhas, teve_erro)
    }

    #[test]
    fn perfil_invalido_sai_com_2_e_loga() {
        let c = Cenario::novo("invalido");
        let ruim = PERFIL_OK.replace("Vendor.Xpto", "--foo");
        let a = Argumentos { perfil: Some(c.perfil(&ruim)), dry_run: true, ..Default::default() };
        let (r, linhas, erro) = rodar(&a, &c, Ok("v1".into()));
        assert!(matches!(r, Inicio::Sair(2)), "{r:?}");
        assert!(erro && linhas[0].contains("winget_id inválido"), "{linhas:?}");
        let log = fs::read_to_string(c.pasta.join("t.log")).unwrap();
        assert!(log.contains("ERRO: perfil inválido"), "{log}");
    }

    #[test]
    fn arquivo_inexistente_sai_com_2() {
        let c = Cenario::novo("inexistente");
        let a = Argumentos { perfil: Some(c.pasta.join("nao-existe.json")), ..Default::default() };
        assert!(matches!(rodar(&a, &c, Ok("v1".into())).0, Inicio::Sair(2)));
    }

    #[test]
    fn dry_run_imprime_o_plano_e_sai_com_0() {
        let c = Cenario::novo("dry");
        let a = Argumentos { perfil: Some(c.perfil(PERFIL_OK)), dry_run: true, auto: true, ..Default::default() };
        let (r, linhas, erro) = rodar(&a, &c, Err("sem winget".into()));
        assert!(matches!(r, Inicio::Sair(0)), "dry-run sai com 0 mesmo sem winget: {r:?}");
        assert!(!erro);
        let texto = linhas.join("\n");
        assert!(texto.contains("Meu setup") && texto.contains("2 app(s)"), "{texto}");
        assert!(texto.contains("[1/2] Git") && texto.contains("winget: Git.Git; choco: git"), "{texto}");
        assert!(texto.contains("[2/2] Xpto") && texto.contains("sem fallback choco"), "{texto}");
        assert!(texto.contains("[fora do catálogo]"), "{texto}");
        assert!(texto.contains("AVISO: winget indisponível"), "{texto}");
        let log = fs::read_to_string(c.pasta.join("t.log")).unwrap();
        assert!(log.contains("Plano de instalação"), "o plano também vai para o log");
    }

    #[test]
    fn auto_sem_winget_sai_com_3() {
        let c = Cenario::novo("auto3");
        let a = Argumentos { perfil: Some(c.perfil(PERFIL_OK)), auto: true, ..Default::default() };
        let (r, _, erro) = rodar(&a, &c, Err("não encontrado".into()));
        assert!(matches!(r, Inicio::Sair(3)), "{r:?}");
        assert!(erro);
    }

    #[test]
    fn auto_com_perfil_vazio_sai_com_0_sem_abrir_ui() {
        let c = Cenario::novo("vazio");
        let vazio = r#"{"versao":1,"nome":"v","apps":[]}"#;
        let a = Argumentos { perfil: Some(c.perfil(vazio)), auto: true, fechar_ao_final: true, ..Default::default() };
        assert!(matches!(rodar(&a, &c, Ok("v1".into())).0, Inicio::Sair(0)));
    }

    #[test]
    fn auto_com_winget_abre_a_ui_com_o_perfil() {
        let c = Cenario::novo("auto-ui");
        let a = Argumentos { perfil: Some(c.perfil(PERFIL_OK)), auto: true, fechar_ao_final: true, ..Default::default() };
        match rodar(&a, &c, Ok("v1.29".into())).0 {
            Inicio::AbrirUi(cfg) => {
                assert!(cfg.auto && cfg.fechar_ao_final);
                let p = cfg.perfil.unwrap();
                assert_eq!(p.apps.len(), 2);
                assert!(p.apps[1].customizado, "xpto não está no catálogo");
            }
            outro => panic!("esperava AbrirUi, veio {outro:?}"),
        }
    }

    #[test]
    fn so_perfil_abre_a_ui_sem_consultar_o_winget() {
        let c = Cenario::novo("so-perfil");
        let a = Argumentos { perfil: Some(c.perfil(PERFIL_OK)), ..Default::default() };
        let logger = c.logger();
        let mut imprimir = |_: &str, _: bool| {};
        let mut s = Saida { logger: &logger, imprimir: &mut imprimir };
        let r = preparar(&a, || panic!("não deveria consultar o winget"), true, &mut s);
        assert!(matches!(r, Inicio::AbrirUi(cfg) if !cfg.auto));
    }

    #[test]
    fn estado_guarda_o_codigo_de_saida() {
        let e = EstadoCli::novo(Configuracao::default());
        assert_eq!(e.codigo(), None);
        e.definir_codigo(1);
        assert_eq!(e.codigo(), Some(1));
        e.definir_codigo(0);
        assert_eq!(e.codigo(), Some(0), "0 é um código válido");
    }
}
