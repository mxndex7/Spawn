//! Saída no terminal para um exe de subsistema "windows".
//!
//! Um exe de interface gráfica não tem console: `println!` não aparece no PowerShell/cmd.
//! `AttachConsole(ATTACH_PARENT_PROCESS)` liga o processo ao console de quem o abriu e os
//! handles padrão são reabertos via `CONOUT$` (o Rust lê o handle a cada escrita, então
//! `SetStdHandle` basta). Se o stdout/stderr já foram redirecionados (arquivo ou pipe), eles
//! são mantidos.

#[cfg(windows)]
pub fn anexar_ao_console_do_pai() {
    use std::fs::OpenOptions;
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_OUTPUT_HANDLE,
    };

    // SAFETY: chamadas Win32 simples; o handle aberto fica vivo até o fim do processo.
    unsafe {
        // Falha se não há console pai (ex.: duplo clique) ou se já há um anexado (debug).
        AttachConsole(ATTACH_PARENT_PROCESS);
        for padrao in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let atual = GetStdHandle(padrao);
            if atual.is_null() || atual == INVALID_HANDLE_VALUE {
                if let Ok(console) = OpenOptions::new().write(true).open("CONOUT$") {
                    SetStdHandle(padrao, console.into_raw_handle() as HANDLE);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn anexar_ao_console_do_pai() {}
