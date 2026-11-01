//! Validação de identificadores de pacote vindos de fora (perfil, frontend).
//!
//! Os ids vão para a linha de comando do winget/choco. Eles já são passados como argumentos
//! separados ao `Command` (nunca por shell), mas um id começando com `-` ainda seria
//! interpretado como opção pelo programa; por isso o primeiro caractere precisa ser
//! alfanumérico.

pub const MAX_TAMANHO_ID: usize = 128;

/// Equivale a `^[A-Za-z0-9][A-Za-z0-9._+-]*$` (com limite de tamanho).
/// Aceita ids como `Notepad++.Notepad++` e `Microsoft.VCRedist.2015+.x64`.
pub fn id_pacote_valido(id: &str) -> bool {
    let mut chars = id.chars();
    let primeiro_ok = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
    primeiro_ok
        && id.len() <= MAX_TAMANHO_ID
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

/// Prefixo da chave de apps adicionados pela busca: `winget:<winget_id>`.
pub const PREFIXO_CHAVE_BUSCA: &str = "winget:";

/// Chave (`id`) de um app na seleção/perfil: um id comum ou `winget:<winget_id>`. O `:` só é
/// aceito nesse prefixo; o que vem depois continua passando pela regex estrita de ids.
pub fn chave_de_app_valida(chave: &str) -> bool {
    match chave.strip_prefix(PREFIXO_CHAVE_BUSCA) {
        Some(resto) => chave.len() <= MAX_TAMANHO_ID + PREFIXO_CHAVE_BUSCA.len() && id_pacote_valido(resto),
        None => id_pacote_valido(chave),
    }
}

/// Valida o trio id / winget_id / choco_id de um app. `rotulo` identifica o app na mensagem.
pub fn validar_ids(
    rotulo: &str,
    id: &str,
    winget_id: &str,
    choco_id: Option<&str>,
) -> Result<(), String> {
    if !chave_de_app_valida(id) {
        return Err(format!("{rotulo}: id inválido {id:?}"));
    }
    if !id_pacote_valido(winget_id) {
        return Err(format!("{rotulo}: winget_id inválido {winget_id:?}"));
    }
    if let Some(choco) = choco_id {
        if !id_pacote_valido(choco) {
            return Err(format!("{rotulo}: choco_id inválido {choco:?}"));
        }
    }
    Ok(())
}

/// Nome exibido: não vazio, curto e sem caracteres de controle.
pub fn nome_valido(nome: &str) -> bool {
    let nome = nome.trim();
    !nome.is_empty() && nome.chars().count() <= 200 && !nome.chars().any(char::is_control)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aceita_ids_reais() {
        for id in [
            "Google.Chrome",
            "Notepad++.Notepad++",
            "Microsoft.VCRedist.2015+.x64",
            "OpenJS.NodeJS.LTS",
            "9NBLGGH4NNS1",
            "7zip",
            "googlechrome",
        ] {
            assert!(id_pacote_valido(id), "{id} deveria ser válido");
        }
    }

    #[test]
    fn rejeita_ids_maliciosos() {
        for id in [
            "",
            "--foo",
            "-e",
            "+abc",
            ".abc",
            "a b",
            "a;calc",
            "a&b",
            "a|b",
            "a\"b",
            "a\nb",
            "áb",
        ] {
            assert!(!id_pacote_valido(id), "{id:?} deveria ser inválido");
        }
        assert!(!id_pacote_valido(&"a".repeat(MAX_TAMANHO_ID + 1)));
    }

    #[test]
    fn chave_de_app_aceita_prefixo_da_busca() {
        assert!(chave_de_app_valida("vscode"));
        assert!(chave_de_app_valida("winget:Notepad++.Notepad++"));
        for ruim in ["winget:", "winget:--foo", "winget:a b", "outro:Git.Git", "a:b", ":x", "winget:winget:A.B"] {
            assert!(!chave_de_app_valida(ruim), "{ruim:?} deveria ser inválida");
        }
        // O `:` não vale para winget_id nem choco_id.
        assert!(validar_ids("x", "winget:A.B", "A.B", None).is_ok());
        assert!(validar_ids("x", "a", "winget:A.B", None).is_err());
        assert!(validar_ids("x", "a", "A.B", Some("winget:x")).is_err());
    }

    #[test]
    fn validar_ids_aponta_o_campo() {
        assert!(validar_ids("x", "a", "A.B", Some("choco")).is_ok());
        let erro = validar_ids("x", "a", "--foo", None).unwrap_err();
        assert!(erro.contains("winget_id"), "{erro}");
        let erro = validar_ids("x", "a", "A.B", Some("-y")).unwrap_err();
        assert!(erro.contains("choco_id"), "{erro}");
    }

    #[test]
    fn valida_nome() {
        assert!(nome_valido("Visual Studio Code"));
        assert!(!nome_valido("   "));
        assert!(!nome_valido("a\u{0007}b"));
    }
}
