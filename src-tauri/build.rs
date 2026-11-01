/// Manifesto embutido nos builds de release: exige administrador (um único UAC ao abrir o app,
/// em vez de um por instalador) e mantém a dependência do Common Controls v6, exigida pelo
/// plugin de diálogos (o manifesto padrão do Tauri é substituído por este).
const MANIFESTO_ADMIN: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>"#;

/// Variável para gerar um release SEM o manifesto de admin (útil para testar a CLI sem UAC).
const VAR_SEM_ADMIN: &str = "DEXWINKIT_SEM_MANIFESTO_ADMIN";

fn main() {
    println!("cargo:rerun-if-env-changed={VAR_SEM_ADMIN}");

    // Em dev (debug) o manifesto de admin faria o `cargo run` falhar com erro 740
    // quando o terminal não está elevado; por isso só vale para release.
    let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
    let sem_admin = std::env::var_os(VAR_SEM_ADMIN).is_some();

    if release && !sem_admin {
        let windows = tauri_build::WindowsAttributes::new().app_manifest(MANIFESTO_ADMIN);
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
            .expect("falha ao executar o build do Tauri");
    } else {
        tauri_build::build()
    }
}
