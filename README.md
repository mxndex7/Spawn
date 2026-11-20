# Spawn

Para usar logo após formatar o Windows. Hoje é um instalador em massa estilo Ninite (com um desinstalador pelo Bulk Crap
Uninstaller, veja "Desinstalador"): marque os apps numa lista por categorias (eles entram
numa fila, na ordem em que você marca) e instale tudo de uma vez, sempre na versão mais recente, via `winget` (com fallback para
Chocolatey). Nenhum instalador de terceiros é hospedado ou redistribuído — tudo é buscado
diretamente da fonte oficial no momento da instalação.

## Stack

- Tauri v2 (Rust) + React + TypeScript + Tailwind CSS v4
- Motor de instalação: `winget` (principal) / `choco` (fallback)
- Catálogo: [src/data/catalogo.json](src/data/catalogo.json), curado e validado contra o winget
  (veja "Catálogo e busca")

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
"Instalar N apps" na fila, o backend Rust roda `winget install --id <ID> --silent
--accept-package-agreements --accept-source-agreements` para cada app selecionado,
em sequência, emitindo eventos `install-progress` que a própria fila mostra (não há modal).

Se `winget` não for encontrado, um banner é exibido com um atalho para instalar o
App Installer pela Microsoft Store.

### Administrador em dev vs. release

- **Release** (`npm run tauri build`) embute um manifesto `requireAdministrator`: ao abrir o
  exe o Windows pede o UAC uma única vez e todos os instaladores herdam a elevação.
- **Dev** (`npm run tauri dev`) **não** usa o manifesto (ele faria o `cargo run` falhar com
  erro 740 em terminal comum). Para testar instalações de verdade em dev, abra o terminal
  **como administrador**; sem isso o app abre normalmente e mostra um banner avisando que
  não está elevado.
- Para gerar um release sem o manifesto (por exemplo, para testar a CLI sem UAC):
  `$env:SPAWN_SEM_MANIFESTO_ADMIN = 1` antes de compilar.
- Só em builds de debug: `SPAWN_TIMEOUT_SEGUNDOS=<n>` reduz o limite de 30 minutos por
  app, útil para testar o encerramento de instaladores travados.

### Progresso e timeout

A saída do `winget`/`choco` é lida em streaming (dividida por `\r` e `\n`, sem spinners e
barras) e a última linha útil aparece na fila, ao lado do app em instalação (evento `install-log`, ~4/s por app). Se um
instalador passa de 30 minutos, o processo **e todos os filhos** são encerrados
(`taskkill /T /F`) e a fila segue. Códigos de retorno do winget que significam "nada a fazer"
viram "já instalado"; "reinicialização necessária" vira sucesso com aviso.

## Catálogo e busca

O catálogo tem 378 apps em 15 categorias (navegadores, desenvolvimento, runtimes, mídia,
comunicação, utilitários, segurança, acesso remoto, hardware, gravação de USB, escritório,
jogos, rede, design e virtualização).

**Regra: nenhum `winget_id` é inventado.** Todo id só entra depois de confirmado com o winget
desta máquina, e o catálogo é conferido por:

```bash
npm run catalogo:validar                    # tudo (winget + choco_id); sai com código 1 se algo falhar
npm run catalogo:validar -- --so-estrutura  # só campos, ids duplicados, formato e ícones (sem rede)
npm run catalogo:validar -- --sem-choco     # não confere os choco_id
npm run catalogo:validar -- --ids A.B,C.D   # confere ids candidatos que ainda não estão no catálogo
```

Cada `winget_id` roda `winget show --id <id> -e --source winget` (3 em paralelo) e é classificado
pelo **código de saída** (0 = ok, `0x8A150014` = não encontrado), não pelo texto, que muda com o
idioma do Windows. Cada `choco_id` roda `choco search <id> --exact` e, além de existir, foi
conferido à mão contra o título do pacote (pacotes `[Deprecated]` ou de outro produto ficam sem
`choco_id`). O `choco_id` é opcional; na dúvida, omita.

**IDs com versão no nome (Python e similares).** O winget não tem um id "mais recente" para o
Python: `winget search Python.Python` lista um id por série (`Python.Python.3.0` … `3.14`), além de
`Python.PythonEmbeddablePackage.3.14` e `Python.PythonInstallManager`. A escolha foi manter
`Python.Python.3.14` (a série estável mais nova na data da validação; o winget instala o último
patch dela) e oferecer também o `Python.PythonInstallManager`, o gerenciador oficial que alterna
versões. Quando sair uma série nova, troque o id e rode o validador. O mesmo vale para .NET
(`Microsoft.DotNet.SDK.8/9/10`), Temurin (`EclipseAdoptium.Temurin.17/21/25.JDK`) e os
redistribuíveis do Visual C++ (um id por ano).

**Busca ao vivo.** A aba "Buscar no winget" consulta todo o repositório (`winget search <termo>
--source winget -n 50`, com debounce de 400 ms; respostas de buscas antigas são descartadas).
Cada resultado vira um app "customizado" com a chave `winget:<id>`, listado na seção "Adicionados
da busca" (onde pode ser removido) e salvo normalmente nos perfis. O `winget search` não tem
saída JSON, então a tabela é interpretada assim (detalhes em [busca.rs](src-tauri/src/busca.rs)):

- a linha de separação (só hífens) e o cabeçalho acima dela localizam a tabela, sem depender do
  idioma; as colunas são Nome, Id, Versão nessa ordem (a coluna "Match" é ignorada);
- o início de cada coluna é a posição do cabeçalho em que as linhas têm uma "calha" de espaço, em
  **colunas de exibição** (nomes em chinês/japonês ocupam 2 colunas, como em `winget search wechat`);
- spinners (`\r`), o aviso de resultados truncados e ids fora da regex
  `^[A-Za-z0-9][A-Za-z0-9._+-]*$` são descartados; "nenhum pacote" é reconhecido pelo código de
  saída `0x8A150014`.

As fixtures em [src-tauri/tests/fixtures](src-tauri/tests/fixtures) são saídas reais capturadas
(winget 1.29.380, em inglês). Os testes de outros idiomas e de spinner usam variações
**sintéticas** dessas amostras (só os rótulos do cabeçalho mudam / um prefixo de spinner é
acrescentado), porque nesta máquina o winget responde em inglês e, por pipe, não imprime spinner.

### Ícones

Cada linha da lista mostra o ícone do app. 189 dos 378 apps têm ícone de marca (campo opcional `icone` do
catálogo: `si:<slug>` do [Simple Icons](https://simpleicons.org) ou `logos:<nome>` do
[SVG Logos](https://github.com/gilbarbara/logos)); os demais mostram o glifo da categoria
([Lucide](https://lucide.dev)) num quadrado neutro, e os apps adicionados pela busca mostram um
glifo de pacote. **Sem ícone é melhor que ícone errado:** o casamento automático por nome erra
(o terminal "Warp" não é o Cloudflare WARP, "Files" é o Files do Google), então todo `icone` é
conferido à mão e, na dúvida, fica de fora.

Os SVGs ficam em `src/assets/icones/` (`si/`, `logos/`, `lucide/` e o `glifos.json`, que diz o
glifo de cada categoria) e são gerados, nunca editados à mão. As fontes não são dependências do
projeto: baixe-as numa pasta fora do repositório e passe a pasta ao script.

```bash
# uma vez, fora do repositório (ex.: %TEMP%\icones): baixar e extrair cada .tgz na sua pasta
npm pack simple-icons@16.37.0 @iconify-json/logos@1.2.19 lucide-static@1.73.0

npm run catalogo:icones                                   # relatório de cobertura (sem as fontes)
npm run catalogo:icones -- <pasta> --rascunho r.json      # rascunho automático (NÃO revisado)
npm run catalogo:icones -- <pasta> --aplicar mapa.json    # grava o mapa revisado no catálogo e gera os SVGs
npm run catalogo:icones -- <pasta> --gerar                # regenera os SVGs a partir do catálogo
npm run catalogo:icones -- <pasta> --folha folha.html     # folha de contato para conferir (fora do repo)
```

Para mudar um ícone: edite o `icone` do app no catálogo (ou apague o campo), rode `--gerar`,
confira na folha de contato e rode `npm run catalogo:validar -- --so-estrutura` (formato,
arquivo presente, ícone repetido em apps de editores diferentes, arquivos sem uso). Ao trocar a
versão de uma fonte, confira tudo de novo e atualize o [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md),
inclusive a lista de ícones com licença própria que o script imprime.

## Perfis

- **Salvar perfil / Carregar perfil**: grava/lê a seleção em um arquivo `.spawn.json`:

  ```json
  {"versao":1,"nome":"Meu setup","criado_em":"2026-11-01T14:00:00Z",
   "apps":[{"id":"git","nome":"Git","winget_id":"Git.Git","choco_id":"git"}]}
  ```

  Ids que existem no catálogo usam os dados do catálogo; os demais aparecem na seção
  "Adicionados da busca" com o `winget_id` gravado no perfil. Como o arquivo é externo, ele é
  validado: versão suportada, `winget_id`/`choco_id` com `^[A-Za-z0-9][A-Za-z0-9._+-]*$` (não
  pode começar com `-`) e no máximo 500 apps.
- Perfis antigos `.dexkit.json` (de quando o app se chamava Dex WinKit) continuam abrindo: o
  formato é o mesmo e "Carregar perfil" aceita qualquer `.json`.
- **Exportar para winget import** (na fila): gera um arquivo no mesmo formato do `winget export`,
  só com os apps marcados, para usar em outra máquina com `winget import -i arquivo.json`.

## Desinstalador

Aba **Desinstalar** (só com o app elevado). O motor é o
[Bulk Crap Uninstaller](https://www.bcuninstaller.com) 6.3 (Apache 2.0, ver
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)); a investigação que levou a este desenho está em
[docs/bcu-spike.md](docs/bcu-spike.md).

- **Lista**: chaves `Uninstall` de HKLM (64 e 32 bits) e HKCU, sem entradas sem nome, com
  `SystemComponent=1` ou com `ParentKeyName` (atualizações). Duplicatas (mesmo nome, versão e
  publisher) aparecem uma vez só, preferindo HKLM 64 > HKLM 32 > HKCU.
- **Protegidos** (Visual C++ Redistributable, .NET, WebView2, Windows SDK, drivers/software da
  NVIDIA, AMD e Intel, o próprio Spawn e o BCU): aparecem travados; "Forçar" exige digitar
  FORÇAR, e o backend recusa protegidos que não vierem também na lista de forçados.
- **Fluxo**: revisão no modal → o backend relê o registro e valida a seleção → confere o .NET 8
  Desktop Runtime (se faltar, a aba Instalar abre com ele marcado) → localiza/baixa o BCU → gera a
  lista `.bcul` (um filtro por app, pela subchave do registro) → **simulação do BCU** (`/N`) que
  aborta se o conjunto casado não for exatamente o selecionado → ponto de restauração (se ele não
  for criado, por limite de 24 h ou Restauração desativada, o app pergunta se continua) → abre a
  **janela do BCU filtrada nos apps** (o BCU não os marca: o usuário marca, desinstala e revisa os
  restos; se o ponto já foi criado aqui, recuse o que o BCU oferece) → ao fechar, o app
  **relê o registro** e mostra o que saiu ("Verificar novamente" repete a conferência).
- **Modo direto** (escolhido no modal): no lugar da janela, roda
  `BCU-console uninstall <lista> /U /Q /F=json` com a saída em streaming (evento `uninstall-log`).
  Não há confirmação no BCU e **os restos não são limpos**. Itens protegidos forçados só pela
  janela. O código de saída do BCU vai só para o log, e o resultado continua vindo do registro.
  Limite de 30 min por app (até 4 h); ao estourar, a árvore de processos é encerrada.
- **Simular (dry-run)**: roda só a validação e os comandos de leitura do BCU; não baixa nada, não
  cria ponto e não desinstala. Mostra e grava no log as linhas de comando exatas.
- **Nenhum código do app apaga arquivos ou chaves.** O console do BCU nunca recebe `/J`; `/U`
  só no modo direto.
- **BCU**: primeiro `<pasta do exe>\tools\bcu\`, senão `%LOCALAPPDATA%\Spawn\tools\bcu\6.3.0\`,
  baixado da release oficial com o SHA-256 do zip conferido antes de gravar. Como o exe do BCU
  não é assinado e roda elevado, **cada arquivo** é conferido contra um manifesto embutido
  (`src-tauri/src/bcu-6.3.0.sha256`) antes de cada uso; DLL/exe a mais na pasta impede o uso.
- Log: `%LOCALAPPDATA%\Spawn\logs\uninstall-<data-hora>.log`; listas `.bcul` em
  `%LOCALAPPDATA%\Spawn\desinstalacoes\`.
- A pasta antiga `%LOCALAPPDATA%\DexWinKit\` (do nome anterior do app) não é mais usada e pode
  ser removida manualmente; o BCU é baixado de novo na pasta nova.
- Roteiro de teste manual: [docs/teste-desinstalador-vm.md](docs/teste-desinstalador-vm.md).

## Tema

Claro, escuro ou "Sistema" (padrão, acompanha o Windows mesmo com o app aberto), no seletor ao
lado das abas Instalar/Desinstalar. A escolha fica no `localStorage` (chave `spawn-tema`); sem
storage, vale "Sistema". As cores são tokens semânticos (`bg-canvas`, `bg-painel`, `text-texto`,
`text-suave`, `bg-acento`, `text-erro-texto` etc.) definidos em [src/index.css](src/index.css),
com contraste WCAG conferido nos dois temas (texto >= 4,5:1, controles >= 3:1). O
[public/tema.js](public/tema.js) aplica a classe `dark` no `<html>` antes do primeiro desenho
(arquivo externo porque a CSP não permite script inline).

## Segurança do webview

- **CSP restritiva** (`src-tauri/tauri.conf.json`): só recursos do próprio app, sem scripts
  inline, sem `eval` e sem conexões externas (`connect-src 'self' ipc: http://ipc.localhost`).
  Em dev a `devCsp` acrescenta o Vite (`http://localhost:1420`, `ws://localhost:1420` para o HMR
  e `unsafe-inline` por causa do preâmbulo do React Refresh); o `vite.config.ts` envia essa mesma
  política como cabeçalho, já que no `tauri dev` o Tauri não serve a página.
- **O webview nunca informa caminhos.** Salvar/carregar perfil e exportar para winget abrem o
  diálogo nativo dentro do backend e só usam o que o diálogo devolver; cancelar não é erro.
  Caminhos de `--perfil` e `--log` vêm da linha de comando (do usuário que iniciou o app).
- **Permissões mínimas** (`capabilities/default.json`): ouvir eventos e abrir apenas os dois
  links do banner do winget (a Microsoft Store e a página web do App Installer).

## Linha de comando

```
spawn.exe [--perfil <arquivo>] [--auto] [--dry-run] [--log <arquivo>] [--fechar-ao-final] [--help]
```

| Uso | Efeito |
| --- | --- |
| `--perfil x.spawn.json` | abre a interface com o perfil marcado |
| `--perfil x.spawn.json --auto` | abre a interface e já inicia a instalação |
| `... --auto --fechar-ao-final` | fecha o app ao terminar |
| `--perfil x.spawn.json --dry-run` | valida o perfil, imprime/loga o plano e sai (nada é instalado) |
| `--log arquivo.log` | log neste arquivo (padrão: `%LOCALAPPDATA%\Spawn\logs\<data-hora>.log`) |

Códigos de saída: `0` tudo ok ou já instalado · `1` ao menos um app falhou · `2` perfil
inválido/ilegível (ou argumentos inválidos) · `3` winget indisponível (com `--auto`).

O exe é de interface gráfica, então o PowerShell não espera por ele. Para ler a saída e o
código de saída:

```powershell
$p = Start-Process .\spawn.exe -ArgumentList '--perfil','x.spawn.json','--dry-run' -Wait -PassThru
$p.ExitCode
```

(A saída impressa aparece no console do PowerShell; para capturá-la use
`-RedirectStandardOutput arquivo.txt`.) Sem `--fechar-ao-final`, o código de saída de uma
execução `--auto` é devolvido quando a janela é fechada.

## Build de produção

```bash
npm run tauri build -- --no-bundle
```

Gera só o exe (sem instalador), já com o manifesto de administrador. O perfil de release é
enxuto (`opt-level = "z"`, LTO, `panic = "abort"`, `strip`), então o exe fica em ~3,4 MB e
traz o frontend embutido; o BCU é baixado à parte, só quando o desinstalador é usado.

## Estrutura

```
src/                     frontend React + TS
  data/catalogo.json     catálogo de apps (categorias, winget_id, choco_id, icone)
  assets/icones/         SVGs dos ícones (si/, logos/, lucide/) e glifos.json; gerados pelo script
  components/            lateral de categorias, lista do catálogo, fila (e progresso), busca no winget, banners,
                         aba Desinstalar (Desinstalador, ConfirmarDesinstalacao, ConfirmarForcar,
                         PainelDesinstalacao)
  App.tsx                seções Instalar | Desinstalar, abas, seleção, filtro, perfis e instalação
  index.css              fontes, tokens de cor do tema (claro/escuro), variante `dark` e classes .caixa/.glifo
  assets/fontes/         IBM Plex Sans/Mono (woff2, SIL OFL 1.1)
  tema.ts                preferência de tema (useTema): localStorage + prefers-color-scheme
public/tema.js           aplica o tema antes do bundle (sem flash; CSP sem inline)
scripts/
  validar-catalogo.mjs   npm run catalogo:validar (winget show / choco search)
  icones-catalogo.mjs    npm run catalogo:icones (relatório, rascunho, geração dos SVGs, folha de contato)
src-tauri/
  tests/fixtures/        saídas reais do `winget search` usadas nos testes do parser
  src/busca.rs           search_winget: executa o winget e interpreta a tabela de saída
  build.rs               manifesto de administrador (só release)
  src/lib.rs             montagem do app Tauri e comandos check_winget, is_elevated, get_startup
  src/instalador.rs      install_apps: winget -> choco, eventos install-progress / install-log
  src/runner.rs          execução de processos: streaming, timeout, taskkill da árvore
  src/perfil.rs          perfis .spawn.json, save/load_profile, export_winget
  src/dialogos.rs        diálogos nativos de abrir/salvar (o webview nunca informa caminhos)
  src/uninstall.rs       list_installed_apps, prepare/run/verify_uninstall, proteção, .bcul
  src/bcu.rs             BCU: localização, download com hash, manifesto, list e dry-run do console
  src/bcu-6.3.0.sha256   SHA-256 de cada arquivo do BCU 6.3.0
  src/restauracao.rs     ponto de restauração (Checkpoint-Computer)
  src/cli.rs             argumentos, --dry-run, estado do --auto
  src/console.rs         AttachConsole para imprimir no terminal
  src/{log,tempo,validacao,saida,elevacao}.rs
```

## Roadmap

Em andamento: instalação de apps (feito), desinstalador pelo BCU (etapa 1, com a janela do BCU,
testada; etapa 2, modo direto sem limpeza de restos, implementada e aguardando teste real),
ajustes do Windows que o usuário liga e desliga, detecção de drivers faltando (depois).

## Recomendado

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
- Teste instalações silenciosas em uma VM limpa antes de rodar na sua máquina principal.
