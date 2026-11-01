//! Busca ao vivo no repositório do winget (`winget search`).
//!
//! O `winget search` (v1.29) **não tem saída estruturada**: `winget search --help` não lista
//! `--output`/JSON. Por isso a saída em tabela de largura fixa é interpretada assim:
//!
//! 1. a linha de separação é a primeira linha só de hífens (>= 8) — não depende do idioma;
//!    o cabeçalho é a linha imediatamente antes dela;
//! 2. o início de cada coluna é uma posição em que o cabeçalho tem texto precedido de espaço
//!    **e** em que (quase) todas as linhas têm espaço na posição anterior (a "calha" entre
//!    colunas). Nenhum nome de coluna em inglês é usado; só a ordem Nome, Id, Versão;
//! 3. as posições são em *colunas de exibição*, não em caracteres: nomes em chinês/japonês
//!    ocupam 2 colunas por caractere (visto em `winget search wechat`), então um corte por
//!    índice de caractere deslocaria o Id;
//! 4. linhas de spinner (`- \ | /`, redesenhadas com `\r`), o aviso de resultados truncados
//!    (`<...>`) e linhas cujo id não passe na regex de ids são descartadas;
//! 5. "nenhum pacote encontrado" é reconhecido pelo código de saída 0x8A150014, não pelo texto.
//!
//! A coluna "Match"/"Source" (4ª) é ignorada: a busca é sempre `--source winget`.

use crate::runner;
use crate::validacao;
use serde::Serialize;
use std::time::Duration;

pub const MAX_RESULTADOS: usize = 50;
const LIMITE_DA_BUSCA: Duration = Duration::from_secs(60);
/// APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND
const WINGET_NENHUM_PACOTE: u32 = 0x8A15_0014;
const FONTE: &str = "winget";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResultadoBusca {
    pub id: String,
    pub nome: String,
    pub versao: String,
    pub fonte: String,
}

/// Largura de exibição de um caractere no console (0, 1 ou 2 colunas).
fn largura(c: char) -> usize {
    let u = c as u32;
    if c.is_control()
        || (0x0300..=0x036F).contains(&u)
        || (0x200B..=0x200F).contains(&u)
        || (0xFE00..=0xFE0F).contains(&u)
    {
        return 0;
    }
    let larga = (0x1100..=0x115F).contains(&u)
        || (0x2E80..=0x303E).contains(&u)
        || (0x3041..=0x33FF).contains(&u)
        || (0x3400..=0x4DBF).contains(&u)
        || (0x4E00..=0x9FFF).contains(&u)
        || (0xA000..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE30..=0xFE6F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x1F300..=0x1F64F).contains(&u)
        || (0x1F900..=0x1F9FF).contains(&u)
        || (0x20000..=0x3FFFD).contains(&u);
    if larga { 2 } else { 1 }
}

/// Uma célula por coluna de exibição. Um caractere largo ocupa duas células: a segunda é
/// vazia (conta como "não espaço"); marcas combinantes são anexadas à célula anterior.
fn celulas(linha: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for c in linha.chars() {
        match largura(c) {
            0 => {
                if !c.is_control() {
                    if let Some(ultima) = v.iter_mut().rev().find(|s| !s.is_empty()) {
                        ultima.push(c);
                    }
                }
            }
            1 => v.push(c.to_string()),
            _ => {
                v.push(c.to_string());
                v.push(String::new());
            }
        }
    }
    v
}

fn espaco_em(c: &[String], p: usize) -> bool {
    c.get(p).is_none_or(|s| s == " ")
}

fn fatia(c: &[String], de: usize, ate: usize) -> String {
    let ate = ate.min(c.len());
    if de >= ate {
        return String::new();
    }
    c[de..ate].concat().trim().to_string()
}

/// Posições (em colunas de exibição) em que cada coluna começa.
fn inicios_das_colunas(cabecalho: &[String], linhas: &[Vec<String>]) -> Vec<usize> {
    let mut inicios = Vec::new();
    for p in 0..cabecalho.len() {
        if espaco_em(cabecalho, p) {
            continue;
        }
        if p == 0 {
            inicios.push(0);
        } else if espaco_em(cabecalho, p - 1) {
            let violacoes = linhas.iter().filter(|l| !espaco_em(l, p - 1)).count();
            if violacoes * 10 <= linhas.len() {
                inicios.push(p);
            }
        }
    }
    inicios
}

fn eh_separador(linha: &str) -> bool {
    let t = linha.trim();
    t.len() >= 8 && t.chars().all(|c| c == '-')
}

fn eh_aviso_de_truncamento(linha: &str) -> bool {
    let t = linha.trim();
    t.starts_with('<') && t.ends_with('>')
}

/// Divide a saída em linhas úteis: `\r` sem `\n` é redesenho (spinner), então só vale o que vem
/// depois do último `\r` da linha; linhas vazias ou só de spinner somem.
fn linhas_uteis(saida: &str) -> Vec<String> {
    saida
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .map(|l| l.rsplit('\r').next().unwrap_or(""))
        .filter(|l| !l.trim().is_empty())
        .filter(|l| {
            let t = l.trim();
            !(t.len() < 8 && t.chars().all(|c| matches!(c, '-' | '\\' | '|' | '/')))
        })
        .map(str::to_string)
        .collect()
}

/// Interpreta a tabela do `winget search`. Saída sem tabela (por exemplo "nenhum pacote
/// encontrado") resulta em lista vazia.
pub fn interpretar_tabela(saida: &str) -> Vec<ResultadoBusca> {
    let linhas = linhas_uteis(saida);
    let Some(i_sep) = linhas.iter().position(|l| eh_separador(l)) else {
        return Vec::new();
    };
    if i_sep == 0 {
        return Vec::new();
    }
    let cabecalho = celulas(&linhas[i_sep - 1]);
    let dados: Vec<Vec<String>> = linhas[i_sep + 1..]
        .iter()
        .filter(|l| !eh_aviso_de_truncamento(l))
        .map(|l| celulas(l))
        .collect();
    if dados.is_empty() {
        return Vec::new();
    }

    let inicios = inicios_das_colunas(&cabecalho, &dados);
    // Ordem fixa em todos os idiomas: Nome, Id, Versão (e depois Match/Source, ignoradas).
    let [_, s_id, s_versao, ..] = inicios[..] else {
        return Vec::new();
    };
    let fim_versao = inicios.get(3).copied();

    let mut resultados: Vec<ResultadoBusca> = Vec::new();
    for linha in &dados {
        // A linha precisa respeitar as calhas, senão não é uma linha da tabela.
        if !espaco_em(linha, s_id - 1) || !espaco_em(linha, s_versao - 1) {
            continue;
        }
        let id = fatia(linha, s_id, s_versao);
        if !validacao::id_pacote_valido(&id) || resultados.iter().any(|r| r.id == id) {
            continue;
        }
        resultados.push(ResultadoBusca {
            id,
            nome: fatia(linha, 0, s_id),
            versao: fatia(linha, s_versao, fim_versao.unwrap_or(usize::MAX)),
            fonte: FONTE.to_string(),
        });
        if resultados.len() == MAX_RESULTADOS {
            break;
        }
    }
    resultados
}

/// A consulta vai como argumento separado ao `winget`; um `-` inicial viraria opção.
pub fn validar_consulta(consulta: &str) -> Result<String, String> {
    let q = consulta.trim();
    if q.is_empty() {
        return Err("digite algo para buscar".into());
    }
    if q.chars().count() > 100 {
        return Err("a busca pode ter no máximo 100 caracteres".into());
    }
    if q.chars().any(char::is_control) {
        return Err("a busca contém caracteres inválidos".into());
    }
    if q.starts_with('-') {
        return Err("a busca não pode começar com '-'".into());
    }
    Ok(q.to_string())
}

/// Busca pacotes no repositório do winget (até 50 resultados).
#[tauri::command]
pub async fn search_winget(query: String) -> Result<Vec<ResultadoBusca>, String> {
    let consulta = validar_consulta(&query)?;
    let args: Vec<String> = [
        "search",
        &consulta,
        "--source",
        "winget",
        "--accept-source-agreements",
        "--disable-interactivity",
        "-n",
        &MAX_RESULTADOS.to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let captura = runner::capturar("winget", &args, LIMITE_DA_BUSCA).await?;
    if captura.expirou {
        return Err("a busca no winget demorou demais e foi cancelada".into());
    }
    let saida = String::from_utf8_lossy(&captura.saida);
    match captura.codigo.map(|c| c as u32) {
        Some(0) => Ok(interpretar_tabela(&saida)),
        Some(WINGET_NENHUM_PACOTE) => Ok(Vec::new()),
        outro => {
            let erro = String::from_utf8_lossy(&captura.erro);
            let detalhe: String = saida
                .lines()
                .chain(erro.lines())
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .take(3)
                .collect::<Vec<_>>()
                .join(" ");
            let codigo = outro.map_or("sem código".to_string(), |c| format!("0x{c:08X}"));
            Err(format!("a busca no winget falhou ({codigo}) {detalhe}").trim().to_string())
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    // Amostras REAIS capturadas nesta máquina (winget 1.29.380, via pipe, bytes crus):
    // src-tauri/tests/fixtures/*.raw
    fn fixture(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
    fn vlc() -> String {
        fixture(include_bytes!("../tests/fixtures/winget_search_vlc.raw"))
    }
    fn sevenzip() -> String {
        fixture(include_bytes!("../tests/fixtures/winget_search_7zip.raw"))
    }
    fn wechat() -> String {
        fixture(include_bytes!("../tests/fixtures/winget_search_wechat.raw"))
    }
    fn vazio() -> String {
        fixture(include_bytes!("../tests/fixtures/winget_search_dexnaoexistexyzabc.raw"))
    }
    fn truncado() -> String {
        fixture(include_bytes!("../tests/fixtures/winget_search_python_truncado.raw"))
    }

    fn ids(r: &[ResultadoBusca]) -> Vec<&str> {
        r.iter().map(|x| x.id.as_str()).collect()
    }

    #[test]
    fn busca_vlc() {
        let r = interpretar_tabela(&vlc());
        assert_eq!(r.len(), 10);
        assert_eq!(
            r[0],
            ResultadoBusca {
                id: "VideoLAN.VLC".into(),
                nome: "VLC media player".into(),
                versao: "3.0.24".into(),
                fonte: "winget".into(),
            }
        );
        // Id colado ao nome (uma única coluna de folga) e coluna Match vazia.
        let nightly = r.iter().find(|x| x.id == "VideoLAN.VLC.Nightly").unwrap();
        assert_eq!(nightly.nome, "VLC media player (Nightly)");
        assert_eq!(nightly.versao, "4.0.0.0-nightly20260509");
        assert!(ids(&r).contains(&"CrySer66.JellyfinVlcBridge"));
        // A coluna Match não vaza para a versão.
        assert!(r.iter().all(|x| !x.versao.contains("Tag") && !x.versao.contains("Moniker")));
    }

    #[test]
    fn busca_7zip() {
        let r = interpretar_tabela(&sevenzip());
        assert_eq!(r.len(), 10);
        assert_eq!((r[0].id.as_str(), r[0].nome.as_str(), r[0].versao.as_str()), ("7zip.7zip", "7-Zip", "26.05"));
        assert!(ids(&r).contains(&"M2Team.NanaZip"));
        let longa = r.iter().find(|x| x.id == "Elcomsoft.ArchivePassword").unwrap();
        assert_eq!(longa.nome, "Advanced Archive Password Recovery");
        assert_eq!(longa.versao, "4.66.266.6965");
        let sem_match = r.iter().find(|x| x.id == "7zip.7zr").unwrap();
        assert_eq!(sem_match.versao, "26.05");
    }

    #[test]
    fn nomes_com_caracteres_largos_nao_deslocam_o_id() {
        let r = interpretar_tabela(&wechat());
        assert_eq!(r.len(), 10);
        let wecom = r.iter().find(|x| x.id == "Tencent.WeCom").unwrap();
        assert_eq!((wecom.nome.as_str(), wecom.versao.as_str()), ("企业微信", "5.0.13.6005"));
        let ferramenta = r.iter().find(|x| x.id == "Tencent.WeixinDevTools").unwrap();
        assert_eq!((ferramenta.nome.as_str(), ferramenta.versao.as_str()), ("微信开发者工具", "2.02.2609240"));
        assert!(ids(&r).contains(&"Wondershare.WXRecovery"));
        // Nome do tamanho exato da coluna, com apenas um espaço antes do Id.
        let q = r.iter().find(|x| x.id == "Quanshi.QuanshiMeeting.MSI").unwrap();
        assert_eq!(q.nome, "Quanshi Meeting");
        assert_eq!(q.versao, "6.26.25011501");
    }

    #[test]
    fn nenhum_pacote_encontrado_devolve_lista_vazia() {
        assert!(interpretar_tabela(&vazio()).is_empty());
        assert!(interpretar_tabela("").is_empty());
        assert!(interpretar_tabela("\r\n\r\n").is_empty());
    }

    #[test]
    fn aviso_de_resultados_truncados_e_ignorado() {
        let r = interpretar_tabela(&truncado());
        assert_eq!(ids(&r), ["Anaconda.Anaconda3", "Anaconda.Miniconda3", "CondaForge.Mambaforge"]);
        assert_eq!(r[1].versao, "py314_26.9.4-0");
        assert_eq!(r[2].nome, "Mambaforge");
    }

    #[test]
    fn spinner_antes_da_tabela_e_ignorado() {
        // SINTÉTICO: em consoles o winget desenha um spinner com `\r` antes da tabela; por pipe
        // não saiu nenhum nesta máquina, então o prefixo é acrescentado à amostra real.
        let spinner = "\r   - \r   \\ \r   | \r   / \r   - \r\n   \\\r\n";
        let r = interpretar_tabela(&format!("{spinner}{}", vlc()));
        assert_eq!(r.len(), 10);
        assert_eq!(r[0].id, "VideoLAN.VLC");
        // Spinner e cabeçalho na mesma linha física (só o que vem depois do último \r vale).
        let mesma_linha = vlc().replacen("Name", "\r   - \r   \\ \rName", 1);
        assert_eq!(interpretar_tabela(&mesma_linha).len(), 10);
    }

    /// Troca um rótulo do cabeçalho por outro, preservando as posições das colunas seguintes
    /// (o `winget` alinha pelo conteúdo, então um rótulo traduzido nunca desloca as colunas).
    fn traduzir_cabecalho(saida: &str, trocas: &[(&str, &str)]) -> String {
        let (cab, resto) = saida.split_once("\r\n").unwrap();
        let mut cab = cab.to_string();
        for (de, para) in trocas {
            let largura_de: usize = de.chars().map(largura).sum();
            let largura_para: usize = para.chars().map(largura).sum();
            assert!(largura_para <= largura_de, "rótulo {para} não cabe no lugar de {de}");
            let novo = format!("{para}{}", " ".repeat(largura_de - largura_para));
            cab = cab.replacen(de, &novo, 1);
        }
        format!("{cab}\r\n{resto}")
    }

    #[test]
    fn cabecalhos_em_outros_idiomas() {
        // SINTÉTICOS: cabeçalhos traduzidos aplicados a amostras reais (o winget desta máquina
        // está em inglês). A tabela inteira é a mesma; só os rótulos mudam.
        let base = interpretar_tabela(&vlc());
        let pt = traduzir_cabecalho(&vlc(), &[("Name", "Nome"), ("Version  ", "Versão   "), ("Match", "Corr.")]);
        assert!(pt.starts_with("Nome"));
        assert_eq!(interpretar_tabela(&pt), base, "pt-BR");

        let ja = traduzir_cabecalho(&vlc(), &[("Name", "名前"), ("Version   ", "バージョン"), ("Match", "一致")]);
        assert!(ja.starts_with("名前"));
        assert_eq!(interpretar_tabela(&ja), base, "ja-JP");

        let ru = traduzir_cabecalho(&vlc(), &[("Name", "Имя"), ("Id", "ИД"), ("Version", "Версия"), ("Match", "Совп.")]);
        assert_eq!(interpretar_tabela(&ru), base, "ru-RU");

        let de = traduzir_cabecalho(&sevenzip(), &[("Match", "Fund")]);
        assert_eq!(interpretar_tabela(&de), interpretar_tabela(&sevenzip()), "de-DE");
    }

    #[test]
    fn colunas_separadas_por_um_unico_espaco() {
        // Todos os nomes têm o tamanho do rótulo "Name" (4): a folga entre as colunas é de 1 espaço.
        let tabela = "Name Id            Version\r\n\
                      ----------------------------\r\n\
                      wcap mmozeiko.wcap 2025.11.27\r\n\
                      tuna univrsal.tuna 1.9.11\r\n";
        let r = interpretar_tabela(tabela);
        assert_eq!(ids(&r), ["mmozeiko.wcap", "univrsal.tuna"]);
        assert_eq!((r[0].nome.as_str(), r[0].versao.as_str()), ("wcap", "2025.11.27"));
    }

    #[test]
    fn ids_invalidos_sao_descartados() {
        let tabela = "Name   Id         Version\r\n\
                      -----------------------\r\n\
                      Bom    A.B        1.0\r\n\
                      Mau    --foo      1.0\r\n\
                      Mau2   -e.x       1.0\r\n\
                      Mau3   a;calc     1.0\r\n\
                      Plus   N++.N++    2.0\r\n";
        let r = interpretar_tabela(tabela);
        assert_eq!(ids(&r), ["A.B", "N++.N++"]);
    }

    #[test]
    fn limita_a_50_e_remove_repetidos() {
        let linha = |nome: &str, id: &str| format!("{:<6}{:<10}{}\r\n", nome, id, "1.0");
        let mut t = linha("Name", "Id").replace("1.0", "Version");
        t.push_str(&format!("{}\r\n", "-".repeat(24)));
        for i in 0..80 {
            t.push_str(&linha(&format!("App{i}"), &format!("Pub.App{i}")));
        }
        t.push_str(&linha("App0", "Pub.App0"));
        let r = interpretar_tabela(&t);
        assert_eq!(r.len(), MAX_RESULTADOS);
        assert_eq!(r[0].id, "Pub.App0");
        assert_eq!(r[49].id, "Pub.App49");
    }

    #[test]
    fn formato_irreconhecivel_nao_quebra() {
        assert!(interpretar_tabela("Erro qualquer\r\nOutra linha\r\n").is_empty());
        assert!(interpretar_tabela("-------------\r\n").is_empty());
        assert!(interpretar_tabela("Nome\r\n----------\r\nso uma coluna\r\n").is_empty());
    }

    #[test]
    fn largura_de_exibicao() {
        assert_eq!("abc".chars().map(largura).sum::<usize>(), 3);
        assert_eq!("企业微信".chars().map(largura).sum::<usize>(), 8);
        assert_eq!("é".chars().map(largura).sum::<usize>(), 1);
        // "e" + acento combinante ocupa 1 coluna
        assert_eq!("e\u{0301}".chars().map(largura).sum::<usize>(), 1);
        assert_eq!(celulas("e\u{0301}x").len(), 2);
    }

    /// Usa o winget real e a rede; por isso `#[ignore]`.
    /// Rodar com: `cargo test busca_real -- --ignored`
    #[tokio::test]
    #[ignore = "usa o winget instalado e a rede"]
    async fn busca_real_no_winget() {
        let vlc = search_winget("vlc".into()).await.unwrap();
        assert!(vlc.iter().any(|r| r.id == "VideoLAN.VLC" && r.nome.contains("VLC")), "{vlc:?}");
        let zip = search_winget("7zip".into()).await.unwrap();
        assert!(zip.iter().any(|r| r.id == "7zip.7zip"), "{zip:?}");
        assert!(zip.len() <= MAX_RESULTADOS);
        assert!(zip.iter().all(|r| validacao::id_pacote_valido(&r.id) && r.fonte == "winget"));
        // Nomes largos (CJK) não deslocam o id.
        let wechat = search_winget("wechat".into()).await.unwrap();
        assert!(wechat.iter().any(|r| r.id == "Tencent.WeCom" && r.nome == "企业微信"), "{wechat:?}");
        // Sem resultado: lista vazia (não é erro).
        assert!(search_winget("dexnaoexistexyzabc".into()).await.unwrap().is_empty());
        // Consulta que viraria opção do winget é recusada antes de executar.
        assert!(search_winget("--info".into()).await.is_err());
    }

    #[test]
    fn valida_a_consulta() {
        assert_eq!(validar_consulta("  vlc  ").unwrap(), "vlc");
        assert_eq!(validar_consulta("visual studio code").unwrap(), "visual studio code");
        assert_eq!(validar_consulta("c++").unwrap(), "c++");
        for ruim in ["", "   ", "-e", "--source x", "a\nb", &"a".repeat(101)] {
            assert!(validar_consulta(ruim).is_err(), "{ruim:?}");
        }
    }
}
