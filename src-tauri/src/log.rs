//! Log em arquivo: um evento por linha, cada um com timestamp local.

use crate::tempo::DataHora;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Logger {
    caminho: PathBuf,
    arquivo: Mutex<Option<File>>,
}

impl Logger {
    pub fn novo(caminho: PathBuf) -> Self {
        Self {
            caminho,
            arquivo: Mutex::new(None),
        }
    }

    /// `%LOCALAPPDATA%\DexWinKit\logs\<timestamp>.log`
    pub fn padrao() -> Self {
        Self::na_pasta_padrao(&format!("{}.log", DataHora::agora_local().para_arquivo()))
    }

    /// `%LOCALAPPDATA%\DexWinKit\logs\<nome>` (ex.: `uninstall-<timestamp>.log`).
    pub fn na_pasta_padrao(nome: &str) -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        Self::novo(base.join("DexWinKit").join("logs").join(nome))
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    /// Registra a mensagem; mensagens com várias linhas viram um evento por linha.
    /// O arquivo só é criado no primeiro registro. Falhas de escrita são ignoradas
    /// de propósito: log nunca deve derrubar uma instalação.
    pub fn registrar(&self, mensagem: &str) {
        let Ok(mut guarda) = self.arquivo.lock() else {
            return;
        };
        if guarda.is_none() {
            if let Some(pasta) = self.caminho.parent() {
                let _ = fs::create_dir_all(pasta);
            }
            *guarda = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.caminho)
                .ok();
        }
        let Some(arquivo) = guarda.as_mut() else {
            return;
        };
        let ts = DataHora::agora_local().para_log();
        for linha in mensagem.lines() {
            let _ = writeln!(arquivo, "{ts} {linha}");
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escreve_um_evento_por_linha_com_timestamp() {
        let pasta = std::env::temp_dir().join(format!("dexkit-teste-log-{}", std::process::id()));
        let caminho = pasta.join("sub").join("t.log");
        let log = Logger::novo(caminho.clone());
        assert!(!caminho.exists(), "o arquivo só deve nascer no 1º registro");
        log.registrar("primeiro");
        log.registrar("a\nb");
        let conteudo = fs::read_to_string(&caminho).unwrap();
        let linhas: Vec<&str> = conteudo.lines().collect();
        assert_eq!(linhas.len(), 3);
        // "AAAA-MM-DD HH:MM:SS.mmm texto"
        assert!(linhas[0].ends_with(" primeiro"));
        assert_eq!(linhas[0].as_bytes()[4], b'-');
        assert!(linhas[2].ends_with(" b"));
        let _ = fs::remove_dir_all(&pasta);
    }
}
