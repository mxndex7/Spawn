# Bulk Installer

Instalador em massa estilo Ninite: selecione os apps desejados numa grid por categorias
e instale tudo de uma vez, sempre na versão mais recente, via `winget` (com fallback para
Chocolatey). Nenhum instalador de terceiros é hospedado ou redistribuído — tudo é buscado
diretamente da fonte oficial no momento da instalação.

## Stack

- Tauri v2 (Rust) + React + TypeScript + Tailwind CSS v4
- Motor de instalação: `winget` (principal) / `choco` (fallback)
- Catálogo: [src/data/catalogo.json](src/data/catalogo.json), curado manualmente

## Pré-requisitos

- Node.js 18+
- Rust (via [rustup](https://rustup.rs))
- No Windows: Visual Studio Build Tools com o workload "Desktop development with C++"
  (necessário para linkar binários Rust/MSVC)
- `winget` (App Installer) — já vem no Windows 11 e na maioria das instalações
  atualizadas do Windows 10

## Rodando em desenvolvimento

```bash
npm install
npm run tauri dev
```

Isso abre a janela do app com hot-reload do frontend. Ao marcar apps e clicar em
"Instalar agora", o backend Rust roda `winget install --id <ID> --silent
--accept-package-agreements --accept-source-agreements` para cada app selecionado,
em sequência, emitindo eventos `install-progress` consumidos pelo painel de progresso.

Se `winget` não for encontrado, um banner é exibido com um atalho para instalar o
App Installer pela Microsoft Store.

## Build de produção

```bash
npm run tauri build
```

## Estrutura

```
src/                     frontend React + TS
  data/catalogo.json     catálogo de apps (categorias, winget_id, choco_id)
  components/            grid de categorias, cards de app, painel de progresso
  App.tsx                orquestra seleção, busca e instalação
src-tauri/
  src/lib.rs             comandos Tauri: check_winget, install_apps
```

## Roadmap

Fase 1 (atual): seleção + instalação direta ponta a ponta.
Fase 2: catálogo completo gerado a partir do microsoft/winget-pkgs.
Fase 3: gerador de executável standalone com perfil de apps embutido.
Fase 4: assinatura de código, perfis salvos localmente.
Fase 5: compartilhamento de perfis via link.

## Recomendado

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
- Teste instalações silenciosas em uma VM limpa antes de rodar na sua máquina principal.
