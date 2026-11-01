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

/// Valida o trio id / winget_id / choco_id de um app. `rotulo` identifica o app na mensagem.
pub fn validar_ids(
    rotulo: &str,
    id: &str,
    winget_id: &str,
    choco_id: Option<&str>,
) -> Result<(), String> {
    if !id_pacote_valido(id) {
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
