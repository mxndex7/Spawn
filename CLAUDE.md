# Spawn

App Windows de pós-formatação, uso pessoal. Tauri v2 (Rust) + React + TypeScript + Tailwind v4.
O usuário marca apps no catálogo e o backend instala em sequência via `winget`, com fallback
para Chocolatey. A aba Desinstalar usa o Bulk Crap Uninstaller (BCU). Comentários e mensagens
ao usuário em português.

## Comandos

- `npm run build` — `tsc` + `vite build` (precisa passar sem erros)
- `cd src-tauri && cargo build` / `cargo test` — sem warnings; os testes de `runner` rodam
  PowerShell de verdade (o de timeout leva ~8 s)
- `npm run catalogo:icones` — relatório de cobertura dos ícones; com a pasta dos pacotes
  extraídos (`-- <pasta> --gerar | --aplicar mapa.json | --rascunho r.json | --folha f.html`)
  gera os SVGs de `src/assets/icones` e a folha de contato. Sem rede; ver "Ícones" em Convenções.
- `npm run catalogo:validar` — confere o catálogo no winget/choco desta máquina (sai com 1 se
  houver falha; ~10 min por causa do choco; `-- --sem-choco`, `-- --so-estrutura` e
  `-- --ids A.B,C.D` para rodadas rápidas ou candidatos). **Nunca inventar `winget_id`:** só
  entra no catálogo o que o winget confirmar; `choco_id` é opcional (na dúvida, omitir).
- `cargo test busca_real -- --ignored` — teste do `search_winget` contra o winget real (usa rede)
- `cargo test lista_real -- --ignored --nocapture` — listagem do desinstalador contra o registro
  real desta máquina (só leitura)
- `npm run tauri dev` — dev; abra o terminal **elevado** para testar instalações
- `npm run tauri build -- --no-bundle` — release; embute o manifesto `requireAdministrator`
  (só em release, ver `src-tauri/build.rs`). `SPAWN_SEM_MANIFESTO_ADMIN=1` gera sem UAC.
- `[profile.release]` (opt-level "z", LTO, codegen-units 1, `panic = "abort"`, strip): exe de
  ~3,4 MB (era ~10,7 MB). Com `panic = "abort"` um panic em `spawn_blocking` derruba o processo
  em vez de virar `Err`; os testes usam o perfil de teste (unwind), então não cobrem isso.
  O exe é autossuficiente (frontend embutido); o BCU é baixado à parte, só no desinstalador.
- Os pacotes npm `@tauri-apps/*` precisam estar na mesma minor dos crates (o CLI do Tauri
  recusa o build se não estiverem): hoje `api` 2.11.1 (não rodar `npm update`). O plugin de
  diálogo só existe no lado Rust (`tauri-plugin-dialog` 2.7.3); o pacote npm foi removido.
- Nunca rodar instalações reais para testar: usar `winget --version`, `--dry-run`, ids
  inexistentes ou scripts PowerShell inofensivos.
- **Desinstalador: nada destrutivo na máquina de desenvolvimento.** Nada de desinstalação real,
  remoção de restos, ponto de restauração (`Checkpoint-Computer`) ou alteração de registro/pastas
  de programas. Só leitura (`BCU-console help`/`list`, `/N` com lista que não casa com nada) e
  testes com dados falsos. Testes destrutivos seguem `docs/teste-desinstalador-vm.md`, numa VM.

## Arquitetura (src-tauri/src)

- `lib.rs` monta o app e a CLI; comandos `check_winget`, `is_elevated`, `get_startup`.
- `instalador.rs` — `install_apps`: winget -> choco, eventos `install-progress` e
  `install-log` {id, line}; interpreta códigos de saída (fonte citada no comentário).
- `runner.rs` — único executor de processos: pipes + streaming (divide em `\r`/`\n`), timeout
  que mata a árvore (`taskkill /T /F`), cauda de 40 linhas, limite de ~4 eventos/s por app.
- `perfil.rs` — perfis `.spawn.json` (versão 1; os de antes da renomeação para Spawn continuam abrindo), `save_profile`/`load_profile`/`export_winget`.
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
- `log.rs` — um evento por linha com timestamp, em `%LOCALAPPDATA%\Spawn\logs\`.
- `uninstall.rs` — desinstalador: `list_installed_apps` lê as chaves Uninstall
  (HKLM 64/32 e HKCU, via `winreg`, atrás do trait `FonteRegistro` para testar com dados falsos),
  filtra sem nome/`SystemComponent=1`/`ParentKeyName`, esconde duplicatas e marca protegidos
  (`motivo_protecao`). `prepare_uninstall` (com `dry_run`) valida a seleção relendo o registro
  (protegido só com `forcar`), confere o .NET 8 Desktop Runtime, localiza/baixa o BCU, grava o
  `.bcul` e roda a pré-checagem; o `modo` (`janela`/`direto`) é fixado aqui. `run_uninstall` cria
  o ponto de restauração e, conforme o modo, abre a **janela** do BCU com o `.bcul` (etapa 1) ou
  roda `BCU-console uninstall <bcul> /U /Q /F=json` pelo `runner` (etapa 2, protegido forçado é
  recusado); `verify_uninstall` relê o registro. Eventos `uninstall-step`, `uninstall-log` (modo
  direto) e `uninstall-progress`; log `logs\uninstall-<timestamp>.log`. Ids `<raiz>:<subchave>`
  (`hklm64`/`hklm32`/`hkcu`), validados em `interpretar_id`.
- `bcu.rs` — BCU 6.3.0 (zip dependente do .NET 8): versão, URL e SHA-256 do zip fixos; manifesto
  `bcu-6.3.0.sha256` com o hash de cada arquivo, conferido antes de cada uso (exe não assinado e
  roda elevado); procura em `<exe>\tools\bcu\` e depois `%LOCALAPPDATA%\Spawn\tools\bcu\6.3.0\`;
  baixa com o `curl.exe`/`tar.exe` do System32. Usa o console para `list /F=json`,
  `uninstall <bcul> /N /F=json` (saída UTF-8 no stderr), conferindo o conjunto casado (falha
  fechada), e `uninstall <bcul> /U /Q /F=json` no modo direto. Detalhes em `docs/bcu-spike.md`.
- `restauracao.rs` — `Checkpoint-Computer` no Windows PowerShell 5.1; criado = o maior
  `SequenceNumber` aumentou (o limite de 24 h só gera *warning*).

## Convenções

- Sem dependências pesadas: data/hora própria (`tempo.rs`), parser de CLI manual, `windows-sys`
  só para elevação, console e `GetLocalTime`; `winreg` (mesma versão que já vem pelo tauri) para o
  registro e `sha2` para o hash do BCU.
- **Desinstalador: nenhum código do app apaga arquivos ou chaves.** Toda remoção passa pelo BCU,
  na janela dele (com revisão) ou no console em modo direto (`/U /Q`, escolhido pelo usuário no
  modal). O console do BCU **nunca** recebe `/J`: restos só com revisão, na janela. O resultado
  vem da releitura do registro, nunca do código de saída do BCU (ele sai com 0 mesmo quando falha).
  Trocar a versão do BCU = trocar URL, SHA-256 do zip e o manifesto, e atualizar
  `THIRD_PARTY_NOTICES.md`. O binário do BCU não vai para o git.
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
- **Tema** (claro/escuro/sistema): variante `dark` por classe em `<html>`
  (`@custom-variant dark` em `src/index.css`). **Não use classes de cor fixas** (`slate-*`,
  `white`, `red-*`...) nos `.tsx`: use os tokens de `index.css` (`--tema-*` no `:root`/`:root.dark`,
  expostos por `@theme inline` como `bg-canvas`, `bg-painel`, `bg-elevado`, `bg-sutil`,
  `border-borda`, `border-borda-controle`, `text-texto`, `text-suave`, `bg-acento`,
  `text-acento-texto`, `border-acento-borda`, `bg-acento-fundo`, `text-sobre-acento`,
  `text-sobre-solido`, `bg-perigo` e `{sucesso,erro,aviso,info}-{fundo,borda,texto}`).
  Token novo = valor claro e escuro + contraste conferido (texto >= 4,5:1, UI >= 3:1). O acento
  é o âmbar `#F2B705` nos dois temas (decidido; não voltar ao violeta nem ao slate-900). O âmbar
  tem 1,8:1 sobre branco, então no claro não é cor de texto nem de borda: texto em
  `acento-texto`, borda/foco em `acento-borda`. **Texto sobre `bg-acento` é sempre
  `text-sobre-acento` (tinta `#0E1014`), nunca branco.** `bg-acento` só no botão principal, no
  checkbox marcado e na barra de progresso; seleção de linha = `bg-acento-fundo` +
  `border-l-2 border-acento-borda` (as demais linhas com `border-transparent`); número da fila e
  contagem de marcados = `text-acento-texto`. O `aviso` é laranja, para não se confundir com o
  acento. Todo checkbox usa a classe `.caixa` (`@layer components` em `index.css`; marcado pela
  borda + ✓ em tinta), nunca `accent-color`; os rádios usam `accent-acento-borda`. Raios:
  `rounded-controle` (4px) em controles, `rounded-painel` (6px) em painéis/modais, 0 em linhas de
  lista; sombra só em modal. Sem CAIXA ALTA espaçada, gradiente ou pílula; sentence case. As
  cores por categoria (`cor` do catálogo) não são usadas na UI (o campo continua no JSON, no tipo
  e no validador).
- **Fontes:** IBM Plex Sans (400/500/600) e IBM Plex Mono (400/500) embutidas em
  `src/assets/fontes/` (`@font-face` em `index.css`, 'self' na CSP), copiadas dos pacotes
  `@fontsource/ibm-plex-*` baixados com `npm pack` fora do repo (não entram no `package.json`;
  versão em `THIRD_PARTY_NOTICES.md`). `font-mono` só para dados que são código ou número
  tabular: `winget_id`, linha de log, números da fila, versão/tamanho no desinstalador. `public/tema.js` aplica a classe antes do bundle (externo
  porque a CSP não tem `unsafe-inline`; mesma chave/valores de `src/tema.ts`: `localStorage`
  `spawn-tema` = `claro|escuro|sistema`, tudo em try/catch). Logo: `spawn-logo-light.svg` no claro e
  `spawn-logo-dark.svg` no escuro (`dark:hidden` / `hidden dark:block`).
- **Ícones do catálogo:** campo opcional `icone` em cada app, `si:<slug>` (Simple Icons) ou
  `logos:<nome>` (SVG Logos), regex `^(si|logos):[a-z0-9-]+$`. **Sem ícone é melhor que ícone
  errado:** o rascunho do script casa por nome e erra (homônimos, logo genérico do editor); todo
  `icone` é conferido à mão na folha de contato e, na dúvida, o campo fica ausente. Nunca usar o
  logo genérico do editor (ex.: `microsoft`) para um produto que tem ícone próprio. Variantes do
  mesmo app/editor podem repetir o ícone; repetição entre editores diferentes só com entrada em
  `ICONES_COMPARTILHADOS` (`scripts/validar-catalogo.mjs`). Os SVGs de `src/assets/icones/{si,logos,lucide}`
  são **gerados** por `scripts/icones-catalogo.mjs` (não editar à mão; já saem com fundo próprio,
  independentes do tema) a partir de pacotes baixados com `npm pack` **fora do repo**: as fontes
  não entram no `package.json`. `src/assets/icones/glifos.json` diz o glifo Lucide de cada
  categoria e o de "busca" (pacote); categoria nova = entrada nova lá + `--gerar`. O componente
  `IconeApp` carrega tudo com `import.meta.glob(..., { query: "?no-inline" })` (arquivos 'self',
  fora do bundle); o tamanho (24px), o arredondamento e o anel de 1 px (`outline-texto/15`) ficam
  no componente; sem ícone de marca, mostra o glifo da categoria num quadrado `bg-sutil`. O
  perfil em Rust ignora o campo (`AppDoCatalogo` sem `deny_unknown_fields`). Mudou o mapeamento
  ou a versão de uma fonte? Atualize `THIRD_PARTY_NOTICES.md` (lista de licenças próprias que o
  script imprime). Ícones do Simple Icons com licença própria (CC-BY, CC-BY-SA, GPL, AGPL etc.)
  **ficam, com atribuição** na tabela do `THIRD_PARTY_NOTICES.md` (decidido; não zerar por causa
  da licença): ícone novo desse tipo = linha nova na tabela.
- UI (seção Instalar): topo de 48px + grade `lateral 232px | lista | fila 288px`, cada coluna
  com rolagem própria. `BarraLateral` (filtro, categorias com contagem, "Buscar no winget"),
  `ListaCatalogo`/`LinhaApp` (todas as categorias em sequência, sem recolher, cabeçalho
  `sticky`; a categoria ativa da lateral é calculada no `onScroll` pelo `offsetTop` das seções) e
  `Fila` (ordem de instalação; durante a instalação vira o painel de progresso — não há modal, a
  lista fica `inert` e a lateral sem cliques). Abaixo de 900px a lateral some e filtro + `<select>`
  de categoria aparecem no topo da lista. Janela padrão 1180×760, `minWidth` 760. Glifos Lucide
  monocromáticos via máscara (`Glifo.tsx`, classe `.glifo`). Estado de seleção é um `Set` de
  chaves (ids do catálogo ou `winget:<id>`) cuja ordem de inserção é a ordem da fila; não há
  virtualização (medido: marcar um card com 370 expandidos leva ~20-60 ms em dev) — só adicionar
  se a lista crescer muito.
- Mudou comando, formato de perfil ou código de saída? Atualize README, este arquivo e os testes.
