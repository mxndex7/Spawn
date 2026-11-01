//! Códigos de saída do processo (usados pela CLI e quando o app roda com `--auto`).

/// Tudo instalado ou já instalado.
pub const OK: i32 = 0;
/// Ao menos um app falhou.
pub const FALHA_INSTALACAO: i32 = 1;
/// Perfil inválido ou ilegível (também usado para argumentos de linha de comando inválidos).
pub const PERFIL_INVALIDO: i32 = 2;
/// winget indisponível.
pub const WINGET_INDISPONIVEL: i32 = 3;
