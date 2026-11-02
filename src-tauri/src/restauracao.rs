//! Ponto de restauração antes de desinstalar (`Checkpoint-Computer`, só no Windows PowerShell 5.1).
//!
//! O cmdlet não dá erro quando o Windows recusa o ponto por já existir um nas últimas 24 h
//! (padrão de `SystemRestorePointCreationFrequency`): só emite um *warning*. Por isso o resultado
//! não vem do texto, e sim da comparação do maior `SequenceNumber` antes e depois.

use crate::runner;
use std::path::PathBuf;
use std::time::Duration;

const LIMITE: Duration = Duration::from_secs(5 * 60);

/// Sem aspas duplas, para ir intacto como um único argumento de `-Command`.
const SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
function Maximo { $p = @(Get-ComputerRestorePoint -ErrorAction SilentlyContinue); if ($p.Count -eq 0) { return 0 }; return ($p | Measure-Object -Property SequenceNumber -Maximum).Maximum }; \
$antes = Maximo; \
try { Checkpoint-Computer -Description 'Dex WinKit - antes de desinstalar' -RestorePointType APPLICATION_UNINSTALL -WarningVariable avisos -WarningAction SilentlyContinue } catch { Write-Output ('erro: ' + $_.Exception.Message) }; \
foreach ($a in $avisos) { Write-Output ('aviso: ' + $a) }; \
$depois = Maximo; \
if ($depois -gt $antes) { Write-Output ('ponto criado: ' + $depois); exit 0 }; \
Write-Output 'nenhum ponto novo foi criado'; exit 3";

#[derive(Debug, PartialEq, Eq)]
pub enum Ponto {
    Criado,
    NaoCriado { motivo: String },
}

fn powershell() -> PathBuf {
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    raiz.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

pub fn argumentos() -> Vec<String> {
    ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

pub fn linha_de_comando() -> String {
    crate::bcu::linha_de_comando(&powershell(), &argumentos())
}

/// 0 = ponto novo confirmado; qualquer outra coisa = não criado, com as linhas de aviso/erro.
pub fn classificar(codigo: Option<i32>, expirou: bool, cauda: &[String]) -> Ponto {
    if expirou {
        return Ponto::NaoCriado { motivo: "o Checkpoint-Computer excedeu o tempo limite".into() };
    }
    if codigo == Some(0) {
        return Ponto::Criado;
    }
    let detalhes: Vec<&str> = cauda
        .iter()
        .map(String::as_str)
        .filter(|l| l.starts_with("aviso:") || l.starts_with("erro:"))
        .collect();
    let motivo = if detalhes.is_empty() {
        "o Windows não criou um ponto novo (Restauração do Sistema desativada ou limite de 1 ponto a cada 24 h)".to_string()
    } else {
        detalhes.join(" | ")
    };
    Ponto::NaoCriado { motivo }
}

pub async fn criar(registrar: &(dyn Fn(&str) + Sync)) -> Ponto {
    let exec = runner::executar(
        &powershell().to_string_lossy(),
        &argumentos(),
        LIMITE,
        |linha| registrar(&format!("checkpoint> {linha}")),
        |_| {},
    )
    .await;
    match exec {
        Ok(e) => classificar(e.codigo, e.expirou, &e.cauda),
        Err(e) => Ponto::NaoCriado { motivo: e },
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    // O script nunca é executado nos testes: criaria um ponto de restauração de verdade.

    #[test]
    fn classifica_pelo_codigo_e_nao_pelo_texto() {
        assert_eq!(classificar(Some(0), false, &["aviso: qualquer".into()]), Ponto::Criado);
        let limite = classificar(
            Some(3),
            false,
            &["aviso: Não é possível criar um novo ponto de restauração...".into(), "nenhum ponto novo foi criado".into()],
        );
        assert_eq!(
            limite,
            Ponto::NaoCriado { motivo: "aviso: Não é possível criar um novo ponto de restauração...".into() }
        );
        let sem_detalhe = classificar(Some(3), false, &["nenhum ponto novo foi criado".into()]);
        assert!(matches!(sem_detalhe, Ponto::NaoCriado { ref motivo } if motivo.contains("24 h")));
        assert!(matches!(classificar(Some(0), true, &[]), Ponto::NaoCriado { .. }));
        assert!(matches!(classificar(None, false, &[]), Ponto::NaoCriado { .. }));
    }

    #[test]
    fn script_vai_como_argumento_unico_sem_aspas_duplas() {
        let args = argumentos();
        assert_eq!(args.last().map(String::as_str), Some(SCRIPT));
        assert!(!SCRIPT.contains('"'));
        assert!(SCRIPT.contains("APPLICATION_UNINSTALL"));
        assert!(linha_de_comando().contains("WindowsPowerShell"));
    }
}
