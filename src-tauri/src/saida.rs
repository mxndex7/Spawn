//! Códigos de saída do processo (usados pela CLI e quando o app roda com `--auto`).

/// Tudo instalado ou já instalado.
pub const OK: i32 = 0;
/// Ao menos um app falhou.
pub const FALHA_INSTALACAO: i32 = 1;
/// Perfil inválido ou ilegível (também usado para argumentos de linha de comando inválidos).
pub const PERFIL_INVALIDO: i32 = 2;
/// winget indisponível.
pub const WINGET_INDISPONIVEL: i32 = 3;

#[cfg(test)]
mod testes {
    use super::*;

    /// Os códigos fazem parte do contrato com scripts; não podem mudar sem querer.
    #[test]
    fn codigos_sao_o_contrato_documentado() {
        assert_eq!(
            [OK, FALHA_INSTALACAO, PERFIL_INVALIDO, WINGET_INDISPONIVEL],
            [0, 1, 2, 3]
        );
    }
}
