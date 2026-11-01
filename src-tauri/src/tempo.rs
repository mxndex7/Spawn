//! Data/hora sem dependências externas (formatação de logs, perfil e export do winget).

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataHora {
    pub ano: i64,
    pub mes: u32,
    pub dia: u32,
    pub hora: u32,
    pub minuto: u32,
    pub segundo: u32,
    pub milis: u32,
}

/// Converte dias desde 1970-01-01 em (ano, mês, dia). Algoritmo `civil_from_days` de H. Hinnant.
fn civil_de_dias(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl DataHora {
    /// A partir de milissegundos desde a época Unix (UTC).
    pub fn de_unix_milis(milis: i64) -> Self {
        let segundos = milis.div_euclid(1000);
        let dias = segundos.div_euclid(86_400);
        let resto = segundos.rem_euclid(86_400) as u32;
        let (ano, mes, dia) = civil_de_dias(dias);
        Self {
            ano,
            mes,
            dia,
            hora: resto / 3600,
            minuto: resto % 3600 / 60,
            segundo: resto % 60,
            milis: milis.rem_euclid(1000) as u32,
        }
    }

    pub fn agora_utc() -> Self {
        let milis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Self::de_unix_milis(milis)
    }

    /// Hora local (Windows); em outros sistemas cai para UTC.
    #[cfg(windows)]
    pub fn agora_local() -> Self {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        // SAFETY: preenche uma struct local válida.
        let st: SYSTEMTIME = unsafe {
            let mut st = std::mem::zeroed();
            GetLocalTime(&mut st);
            st
        };
        Self {
            ano: st.wYear as i64,
            mes: st.wMonth as u32,
            dia: st.wDay as u32,
            hora: st.wHour as u32,
            minuto: st.wMinute as u32,
            segundo: st.wSecond as u32,
            milis: st.wMilliseconds as u32,
        }
    }

    #[cfg(not(windows))]
    pub fn agora_local() -> Self {
        Self::agora_utc()
    }

    /// `2026-11-01T14:02:18Z`
    pub fn iso_utc(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            self.ano, self.mes, self.dia, self.hora, self.minuto, self.segundo
        )
    }

    /// Mesmo formato do campo `CreationDate` do `winget export`: `2026-11-01T14:02:18.279-00:00`.
    pub fn creation_date_winget(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}-00:00",
            self.ano, self.mes, self.dia, self.hora, self.minuto, self.segundo, self.milis
        )
    }

    /// `2026-11-01 14:02:18.279` (linhas de log)
    pub fn para_log(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            self.ano, self.mes, self.dia, self.hora, self.minuto, self.segundo, self.milis
        )
    }

    /// `20261101-140218` (nome do arquivo de log)
    pub fn para_arquivo(&self) -> String {
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            self.ano, self.mes, self.dia, self.hora, self.minuto, self.segundo
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn converte_datas_conhecidas() {
        assert_eq!(DataHora::de_unix_milis(0).iso_utc(), "1970-01-01T00:00:00Z");
        assert_eq!(
            DataHora::de_unix_milis(1_000_000_000_000).iso_utc(),
            "2001-09-09T01:46:40Z"
        );
        // 2000-02-29 (ano bissexto divisível por 400)
        assert_eq!(
            DataHora::de_unix_milis(951_782_400_000).iso_utc(),
            "2000-02-29T00:00:00Z"
        );
        assert_eq!(
            DataHora::de_unix_milis(1_730_642_538_279).creation_date_winget(),
            "2024-11-03T14:02:18.279-00:00"
        );
    }

    #[test]
    fn formatos_de_log_e_arquivo() {
        let d = DataHora::de_unix_milis(1_730_642_538_279);
        assert_eq!(d.para_log(), "2024-11-03 14:02:18.279");
        assert_eq!(d.para_arquivo(), "20241103-140218");
    }
}
