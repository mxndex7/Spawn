# Dex WinKit

App Windows de pós-formatação, uso pessoal. Tauri v2 (Rust) + React + TypeScript + Tailwind v4.
O usuário marca apps no catálogo e o backend instala em sequência via `winget`, com fallback
para Chocolatey. Comentários e mensagens ao usuário em português.

## Comandos

- `npm run build` — `tsc` + `vite build` (precisa passar sem erros)
- `cd src-tauri && cargo build` / `cargo test` — sem warnings; os testes de `runner` rodam
  PowerShell de verdade (o de timeout leva ~8 s)
- `npm run catalogo:validar` — confere o catálogo no winget/choco desta máquina (sai com 1 se
  houver falha; ~10 min por causa do choco; `-- --sem-choco`, `-- --so-estrutura` e
  `-- --ids A.B,C.D` para rodadas rápidas ou candidatos). **Nunca inventar `winget_id`:** só
  entra no catálogo o que o winget confirmar; `choco_id` é opcional (na dúvida, omitir).
- `cargo test busca_real -- --ignored` — teste do `search_winget` contra o winget real (usa rede)
- `npm run tauri dev` — dev; abra o terminal **elevado** para testar instalações
- `npm run tauri build -- --no-bundle` — release; embute o manifesto `requireAdministrator`
  (só em release, ver `src-tauri/build.rs`). `DEXWINKIT_SEM_MANIFESTO_ADMIN=1` gera sem UAC.
- Os pacotes npm `@tauri-apps/*` precisam estar na mesma minor dos crates (o CLI do Tauri
  recusa o build se não estiverem): hoje `api` 2.11.1 (não rodar `npm update`). O plugin de
  diálogo só existe no lado Rust (`tauri-plugin-dialog` 2.7.3); o pacote npm foi removido.
- Nunca rodar instalações reais para testar: usar `winget --version`, `--dry-run`, ids
  inexistentes ou scripts PowerShell inofensivos.

## Arquitetura (src-tauri/src)

- `lib.rs` monta o app e a CLI; comandos `check_winget`, `is_elevated`, `get_startup`.
- `instalador.rs` — `install_apps`: winget -> choco, eventos `install-progress` e
  `install-log` {id, line}; interpreta códigos de saída (fonte citada no comentário).
- `runner.rs` — único executor de processos: pipes + streaming (divide em `\r`/`\n`), timeout
  que mata a árvore (`taskkill /T /F`), cauda de 40 linhas, limite de ~4 eventos/s por app.
- `perfil.rs` — perfis `.dexkit.json` (versão 1), `save_profile`/`load_profile`/`export_winget`.
  Embute `src/data/catalogo.json` via `include_str!` para resolver perfis.
- `busca.rs` — `search_winget`: o `winget search` não tem JSON, então a tabela é interpretada por
  posição de coluna em **largura de exibição** (CJK = 2 colunas), achando o cabeçalho pela linha
  de hífens (independente de idioma); usa `runner::capturar` (saída crua, sem o filtro de linhas
  do `executar`). Fixtures reais em `src-tauri/tests/fixtures/*.raw`; as de outro idioma e de
  spinner nos testes são sintéticas (derivadas das reais) e estão marcadas assim.
- Apps vindos da busca têm chave `winget:<winget_id>` (`validacao::chave_de_app_valida`): o `:`
  só vale nesse prefixo; `winget_id`/`choco_id` seguem na regex estrita.
- `cli.rs` / `console.rs` — argumentos, `--dry-run`, `--auto`, `AttachConsole` para imprimir
  no terminal. Códigos de saída em `saida.rs` (0 ok, 1 falha, 2 perfil/args inválidos, 3 sem winget).
- `validacao.rs` — regex de ids `^[A-Za-z0-9][A-Za-z0-9._+-]*$`: **todo id que chega de fora
  (perfil, frontend) passa por aqui antes de virar argumento**; argumentos vão sempre como
  itens separados ao `Command`, nunca como string de shell.
- `log.rs` — um evento por linha com timestamp, em `%LOCALAPPDATA%\DexWinKit\logs\`.

## Convenções

- Sem dependências pesadas: data/hora própria (`tempo.rs`), parser de CLI manual, `windows-sys`
  só para elevação, console e `GetLocalTime`.
- **O webview nunca fornece caminho de arquivo.** Nenhum `#[tauri::command]` recebe caminho:
  `save_profile`, `load_profile` e `export_winget` abrem o diálogo nativo dentro do próprio
  comando (`dialogos.rs`, `blocking_*` em `spawn_blocking`) e só usam o caminho devolvido por
  ele; cancelar devolve `{estado: "cancelado"}` (não é erro). Comandos novos (inclusive os
  destrutivos do desinstalador) devem seguir isso e validar a entrada **antes** de abrir
  diálogos. Caminhos de `--perfil`/`--log` vêm da CLI e são permitidos.
- Capabilities (`capabilities/default.json`) só com o que o frontend usa: `core:event:allow-listen`
  / `allow-unlisten` e `opener:allow-open-url` **com escopo** (só os 2 links do banner do winget).
  Comandos do app não precisam de permissão. Plugin `fs` não está habilitado e o `dialog` não tem
  permissão para JS. Ao usar uma API nova do JS, adicione a permissão mínima explicitamente.
- CSP restritiva em `tauri.conf.json` (`csp` e `devCsp`). Em release não precisa de
  `unsafe-inline` (testado). No `tauri dev` quem serve a página é o Vite, que **não** recebe a
  CSP do Tauri; por isso `vite.config.ts` envia a `devCsp` como cabeçalho. Para auditar
  violações: abrir o exe com `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`
  e conectar por CDP (violações aparecem como `securitypolicyviolation`/log de erro).
- UI: categorias começam recolhidas; estado de seleção é um `Set` de chaves (ids do catálogo ou
  `winget:<id>`); não há virtualização (medido: marcar um card com 370 expandidos leva ~20-60 ms
  em dev) — só adicionar se a lista crescer muito.
- Mudou comando, formato de perfil ou código de saída? Atualize README, este arquivo e os testes.
