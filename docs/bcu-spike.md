# Spike: Bulk Crap Uninstaller (BCU) como motor do desinstalador

Fase 0 do desinstalador, feita em 2026-11-01 na máquina de desenvolvimento.

O spike rodou só comandos de leitura: nenhuma desinstalação, nenhum dry-run contra app real,
nenhum ponto de restauração criado e nenhuma alteração de registro.

As evidências vêm de duas fontes:

- **Execução:** saídas dos comandos abaixo.
- **Código-fonte:** a tag `v6.3` do repositório oficial, citado como `arquivo:linhas`.

## Origem e integridade

- **Site:** https://www.bcuninstaller.com aponta para `https://github.com/Klocman/Bulk-Crap-Uninstaller`.
  Esse endereço responde `301` para `https://github.com/BCUninstaller/Bulk-Crap-Uninstaller`
  (repositório transferido para a organização). O `NOTICE` do pacote ainda cita o endereço Klocman.
- **Release estável mais recente:** `v6.3`, publicada em 2026-09-07T23:12:13Z, `prerelease: false`.
  - Fonte: `GET https://api.github.com/repos/Klocman/Bulk-Crap-Uninstaller/releases/latest`.
  - A API redireciona para a organização nova.

| Arquivo | Bytes | SHA-256 | Como foi conferido |
|---|---|---|---|
| `BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip` | 12.362.694 | `4bfa602517b0cd4e81519ae12f4fdb087625aa93f2fed5c99f5c049117ce5c17` | Baixado e conferido com `Get-FileHash`: **confere** com o `digest` da API |
| `BCUninstaller_6.3.0_portable.7z` | 104.837.088 | `1ab75c8fdb88cfc8c05012ef21136f35e7c477bb58b7f69d7d3b4495179c5dc3` | Só pelo `digest` da API (não baixado) |

URL do zip:
`https://github.com/BCUninstaller/Bulk-Crap-Uninstaller/releases/download/v6.3/BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip`

- **Versão do `BCU-console.exe`:** `FileVersion 6.3.0.0`, `ProductVersion 6.3+572f16347d8fd461e8725e88a5704478137dbe88`.
- **Assinatura:** `Get-AuthenticodeSignature` devolve **`NotSigned`**. O exe não tem assinatura digital, então
  a única garantia de integridade é o SHA-256 fixo.
- **Conteúdo do zip:**
  - `BCU-console.exe` e `BCUninstaller.exe` (GUI), com os helpers `UninstallerAutomatizer`,
    `StoreAppHelper`, `SteamHelper`, `ScriptHelper`, `WinUpdateHelper`, `UniversalUninstaller` e `OculusHelper`.
  - `UninstallTools.dll`, o motor.
  - `Licence.txt` (Apache 2.0) e `NOTICE`.
- **Os dois pacotes:**
  - O zip é o build AnyCPU **dependente de framework**.
  - O 7z é self-contained, x64 + ARM64 + launcher (`publish.bat`, rótulos `:publish` e `AnyCPU`).

## Comandos executados

As saídas foram gravadas como bytes crus, com stdin redirecionado e fechado, em um PowerShell elevado aberto via UAC.

| Comando | Saída | Tempo | Observação |
|---|---|---|---|
| `BCU-console.exe help` (sem elevação) | erro Win32 **740** | – | "A operação solicitada requer elevação" |
| `BCU-console.exe help` | 0 | 1 s | stdout em **UTF-16LE** (bytes `42 00 43 00`) |
| `BCU-console.exe list` | 0 | 35 s | Tabela de texto em UTF-16LE, 344 linhas |
| `BCU-console.exe list /F=json` | 0 | 11 s | stdout = JSON **UTF-8** sem BOM; progresso no stderr (UTF-8) |
| `uninstall spike.bcul /N /F=json` | **1** | 10 s | "No applications matched the supplied uninstall list." (stderr) |
| `uninstall spike.bcul /N` | **1** | 11 s | Mesmo resultado, em UTF-16LE no stdout |
| `uninstall malformado.bcul /N /F=json` | **87** | 0 s | "Expected root element 'UninstallList' but found 'NaoEhLista'." |
| `uninstall nao-existe.bcul /N /F=json` | **87** | 0 s | "Invalid path or missing list file" |

O `spike.bcul` foi escrito à mão no formato que o app vai gerar (ver "Formato do `.bcul`"). Ele foi
**aceito** pelo parser, e nenhum dos 329 apps casou com ele. Com isso o formato ficou validado sem
tocar em app real.

Trecho do stderr do `list /F=json`:

```
BCU-console, Version=6.3.0.0, Culture=neutral, PublicKeyToken=null

Looking for applications...
Scanning installed MSI products...
Scanning registry for uninstallers...
Generating missing uninstaller information...
Scanning drives for applications...
Scanning application stores...
Merging discovered applications...
Generating missing information...
Searching for start-up entries
Found 329 applications.
```

Trecho do stderr do `uninstall spike.bcul /N /F=json`:

```
DRY RUN: Nothing will be uninstalled and no files or registry entries will be deleted.
Starting bulk uninstall...
Looking for applications...
(...)
Found 329 applications.
No applications matched the supplied uninstall list.
```

Texto da ajuda (igual ao `ShowHelp` em `source/BCU-console/Program.cs:28-67`):

```
BCU-console uninstall [drive:][path]filename [/Q] [/U] [/V] [/N] [/J=<Level>] - Uninstall applications.
BCU-console export [drive:][path]filename [/Q] [/U] [/V] [/F=<Format>] - Export installed application data to a file.
BCU-console list [/Q] [/U] [/V] [/F=<Format>] - Display a list of installed applications.
 /Q  quiet uninstallers quando possível   /U  sem confirmação (unattended)
 /J=<Level>  limpar restos (VeryGood, Good, Questionable, Bad, Unknown; padrão VeryGood)
 /V  verboso   /N ou --dry-run  simulação   /F=json|xml ou --format=  saída serializada
Return codes: 0 ok; 1 argumentos inválidos ou dry-run sem correspondência; 1223 cancelado pelo usuário.
```

## Respostas

### (a) Lista os apps instalados?

**Sim.** Use `list /F=json`. O JSON é um array com estes campos:

`DisplayName, DisplayVersion, Publisher, Comment, AboutUrl, InstallLocation, InstallSource,
InstallDate, EstimatedSizeKb, UninstallString, QuietUninstallString, UninstallerKind,
UninstallerLocation, Is64Bit, IsProtected, IsRegistered, IsOrphaned, IsUpdate, IsValid,
IsWebBrowser, SystemComponent, RegistryKeyName, RegistryPath, ParentKeyName,
BundleProviderKey, QuietUninstallPossible, UninstallPossible`

Exemplo de uma entrada de pacote público (`InstallDate` omitido):

```json
{
  "DisplayName": "Microsoft Edge WebView2 Runtime",
  "Publisher": "Microsoft Corporation",
  "InstallLocation": "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application",
  "UninstallString": "\"...\\Installer\\setup.exe\" --uninstall --msedgewebview --system-level --verbose-logging",
  "QuietUninstallString": null,
  "UninstallerKind": "Unknown",
  "Is64Bit": "X86",
  "IsProtected": true,
  "SystemComponent": true,
  "RegistryKeyName": "Microsoft EdgeWebView",
  "RegistryPath": "HKEY_LOCAL_MACHINE\\SOFTWARE\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Microsoft EdgeWebView",
  "QuietUninstallPossible": false,
  "UninstallPossible": true
}
```

Números desta máquina (a lista em si não é registrada aqui):

- **Total:** 329 entradas.
  - Por tipo: Msiexec 151, StoreApp 76, Unknown 35, WindowsFeature 22, SimpleDelete 18, InnoSetup 14, Nsis 9 e Steam 4.
  - `SystemComponent=true`: 176. `IsProtected=true`: 51. `IsOrphaned`: 18.
  - Com `RegistryKeyName` preenchido: 205, sem duplicatas.
- **O BCU vê mais do que o registro de desinstalação:** Store, Steam, recursos do Windows e pastas
  órfãs encontradas varrendo os discos.
- **Comparação com o registro, lido em modo somente leitura com os filtros planejados para a Fase 1:**
  - Filtros: tem `DisplayName`, não tem `SystemComponent=1`, não tem `ParentKeyName`.
  - Resultado: 245 chaves, das quais 73 ficam visíveis (HKLM 64 bits 19, HKLM 32 bits 32, HKCU 22),
    sem nomes repetidos entre as raízes.
  - **Cruzamento por `RegistryPath`:** as 73 existem no BCU e as 73 têm o mesmo `RegistryKeyName`.
  - **Em 2 delas o BCU mostra outro `DisplayName`.** Num driver de chipset, a entrada vira o nome
    do pacote MSI; num navegador, o nome ganha um sufixo. Por isso o `DisplayName` do registro **não
    serve** como critério de seleção no `.bcul` (ver "Implicações").

### (b) Desinstala por nome, chave ou arquivo de lista?

**Só por arquivo de lista `.bcul`** (`Program.cs:243-288`). Não há argumento de nome nem de chave.

O `.bcul` é o XML do `UninstallList`, gravado com `XmlSerializer`:

- **Estrutura:** `UninstallList` → `Filters` → `Filter` → `ComparisonEntries` → `FilterCondition`
  (`Lists/UninstallList.cs`, `Lists/Filter.cs`, `Lists/FilterCondition.cs`).
- **Regra de seleção:**
  - Um app entra se casar com **algum** Filter de inclusão e com **nenhum** de exclusão.
  - Dentro de um Filter, **todas** as condições precisam casar (`UninstallList.cs:TestEntry`, `Filter.cs:TestEntry`).
- **Métodos de comparação:** `Equals`, `Any`, `Contains`, `StartsWith`, `EndsWith` e `Regex`, todos sem diferenciar maiúsculas.
- **Alvos possíveis (`TargetPropertyId`):** as propriedades com `[ComparisonTarget]` em
  `ApplicationUninstallerEntry.cs`. Entre elas estão `DisplayName`, `RegistryKeyName`,
  `UninstallString`, `InstallLocation`, `Publisher`, `DisplayVersion` e `Is64Bit`.
  `RegistryPath` **não** está entre elas.
- **Cuidado:** um `TargetPropertyId` desconhecido **não dá erro**. A condição passa a valer para
  *todas* as propriedades (`FilterCondition.cs`, setter de `TargetPropertyId`). O app precisa gerar
  ids fixos e conferir o resultado com o dry-run.
- **GUI:** `BCUninstaller.exe <arquivo.bcul>` carrega a lista como filtro ao abrir
  (`Functions/Tools/StartupArgumentTools.cs`, `Forms/Windows/MainWindow.cs:1451-1460`).

Formato do `.bcul` usado no teste:

```xml
<?xml version="1.0" encoding="utf-8"?>
<UninstallList xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema">
  <Filters>
    <Filter>
      <Name>DexWinKit spike</Name>
      <Exclude>false</Exclude>
      <ComparisonEntries>
        <FilterCondition>
          <InvertResults>false</InvertResults>
          <ComparisonMethod>Equals</ComparisonMethod>
          <FilterText>DexWinKit-Spike-Inexistente-7f3c9a1e</FilterText>
          <TargetPropertyId>DisplayName</TargetPropertyId>
          <Enabled>true</Enabled>
        </FilterCondition>
        <FilterCondition>
          <InvertResults>false</InvertResults>
          <ComparisonMethod>Equals</ComparisonMethod>
          <FilterText>DexWinKit-Spike-Chave-Inexistente-7f3c9a1e</FilterText>
          <TargetPropertyId>RegistryKeyName</TargetPropertyId>
          <Enabled>true</Enabled>
        </FilterCondition>
      </ComparisonEntries>
      <Enabled>true</Enabled>
    </Filter>
  </Filters>
  <Enabled>true</Enabled>
</UninstallList>
```

### (c) Modo silencioso ou sem interação?

- **`/Q`** usa o `QuietUninstallString` quando existe.
- **`/U`** pula as confirmações.
- **Sem `/U`, por pipe, o console quebra.** Ele chama `Console.ReadKey` (`Program.cs:316` e
  `:375`). Com o stdin redirecionado, o .NET lança `InvalidOperationException`, que o `Main`
  captura e transforma em saída **13** (`Program.cs:153-157`). Uma integração por pipe precisa de
  `/U`, e o próprio BCU adverte: *"ONLY USE AFTER THOROUGH TESTING"*.
- **O console automatiza os desinstaladores com interface.** `ConfigureUninstallTools`
  (`Program.cs:449-457`) liga `QuietAutomatization` e `UseQuietUninstallDaemon`, e o
  `UninstallerAutomatizer` clica nos botões dessas janelas.
- **Desinstaladores rodam em paralelo.** Os quiet rodam ao mesmo tempo, os com interface um por vez
  (`BulkUninstallTask.cs`, `ConcurrentUninstallerCount`/`OneLoudLimit`).

### (d) Varredura de restos via console

- **Existe:** `/J=<nível>`, com os níveis `VeryGood`(12), `Good`(9), `Questionable`(7), `Bad`(5) e `Unknown`(0)
  (`Junk/Confidence/ConfidenceLevel.cs`). O padrão é `VeryGood`.
- **Só listar:** `/N /J=<nível>` lista e não apaga (`Program.cs:354-390`). Porém, a varredura roda com os
  apps **ainda instalados**, e o próprio console avisa: *"results may differ from the actual cleanup"*.
  A lista prevista não é a lista que será apagada.
- **Na execução real, listar e apagar acontecem no mesmo processo**, logo depois das desinstalações:
  - A confirmação usa `ReadKey`. Por pipe, só funciona com `/U`, e aí tudo acima do nível é apagado.
  - **Não há como escolher item a item.**
  - Arquivos e pastas vão para a Lixeira (`Junk/Containers/FileSystemJunk.cs`).
  - Chaves de registro são apagadas com `DeleteSubKeyTree` **sem backup `.reg`**
    (`RegistryKeyJunk.cs`). O console não chama `Backup()`, quem faz o `.reg` é a GUI.
  - A saída mostra o tipo e o caminho (`FileSystemJunk - C:\...`), sem o nível de confiança.
- **Conclusão: pelo console não é possível revisar os restos antes de apagar.**
  - A revisão item a item, com nível de confiança e backup, só existe na GUI.
  - Depois da desinstalação, um novo `uninstall /N /J` não ajuda: os apps já não casam com a lista e
    a varredura nem roda (`Program.cs:301-305`).

### (e) Códigos de saída e formato da saída

- **Códigos:**
  - 0: ok, inclusive dry-run sem erros.
  - 1: argumentos inválidos, nível `/J` inválido, ou **dry-run sem correspondência** (confirmado).
  - 87: sintaxe ou lista inválida (confirmado com lista malformada e com arquivo ausente).
  - 1223: cancelado.
  - 13: exceção não tratada, inclusive `ReadKey` sem console.
- **Falha de desinstalador não muda o código de saída.** A tarefa termina, imprime
  `Error: <nome> - <mensagem>` e o `RunUninstall` devolve **0** (`Program.cs:346` e `:390`).
  O código de saída não diz se a desinstalação funcionou.
- **Formato:**
  - Sem `/F`: texto em **UTF-16LE** no stdout (`Console.OutputEncoding = Encoding.Unicode`,
    `Program.cs:117`; confirmado pelos bytes `42 00 43 00`).
  - Com `/F=json` ou `/F=xml`, em **qualquer** comando, inclusive `uninstall`: saída em UTF-8,
    e todas as mensagens vão para o stderr (`Program.cs:115-123`). Só o `list` e o `export` escrevem
    dados serializados. O resultado do `uninstall` continua sendo texto livre.
  - O progresso do `uninstall` é a linha `Running: X, Waiting: Y, Finished: Z, Failed: W`, uma por evento quando a saída é redirecionada.
  - A seleção feita pelo dry-run aparece em
    `"{n} application(s) were matched by the list: a; b; c"` (`Program.cs:307`).

### (f) Precisa de .NET específico?

- **O zip exige .NET 8.** O `BCU-console.runtimeconfig.json` (e o de todos os exes) pede
  `Microsoft.NETCore.App 8.0.0` + `Microsoft.WindowsDesktop.App 8.0.0`. Não há `rollForward`, então
  vale a política padrão `Minor`: roda em qualquer 8.0.x, mas **não** num .NET 9 ou 10 sozinho.
  Nesta máquina estão instalados `Microsoft.WindowsDesktop.App 8.0.12` e `Microsoft.NETCore.App 8.0.12`.
- **O 7z não exige runtime instalado.** Ele é self-contained e leva o próprio .NET 8.
- **Pacote no winget:** `Microsoft.DotNet.DesktopRuntime.8`, confirmado com
  `winget show --id Microsoft.DotNet.DesktopRuntime.8 --exact`: versão 8.0.33, Microsoft Corporation,
  instalador `burn`. Esse id já está no catálogo do app (`dotnetdesktop8`).
- **O .NET 8 sai de suporte em 2026-11-10**, segundo a política oficial em
  https://dotnet.microsoft.com/en-us/platform/support/policy/dotnet-core (última correção, 8.0.33,
  em 2026-10-25). O BCU 6.3 e o `master` ainda miram `net8.0-windows10.0.18362.0`. Existem PRs abertos
  para migrar ao .NET 10, mas nenhum foi publicado.
- **Elevação:** o manifesto embutido pede `requireAdministrator`. Iniciado sem elevação, falha com o
  erro 740. O Dex WinKit já roda elevado em release, então não é um problema.
- **O BCU também está no winget:** `Klocman.BulkCrapUninstaller`, versão 6.3.0.0. Ele já está no
  catálogo do app (`bcuninstaller`).

### (g) Desinstaladores que se relançam do %TEMP%

Trecho relevante: `Uninstaller/BulkUninstallEntry.cs:292-450` e `:542-591`.

- **Acompanhamento de processos:**
  - Antes de iniciar, o BCU tira uma foto dos processos em execução.
  - A cada ciclo, ele acrescenta os **processos filhos** de todos os processos que está vigiando.
  - Para desinstaladores MSI, ele também vigia os filhos de todo `msiexec`.
- **Quando a árvore esvazia:** se o app tem `InstallLocation`, o BCU procura processos **novos** cujo
  executável ou linha de comando contém o `InstallLocation`. Isso cobre o NSIS que se copia para o
  `%TEMP%\~nsuA.tmp\Au_.exe _?=<pasta>`, porque a pasta aparece na linha de comando. Ele só termina
  quando não sobra nenhum.
- **Sem `InstallLocation`:** o BCU considera terminado assim que a árvore de filhos esvazia.
- **Timeout:**
  - Só existe para desinstaladores quiet travados (`AutoKillStuckQuiet`, ativo no console): mais de 30
    ciclos sem CPU (≥1%) ou E/S (≥10 KB/s) matam a árvore e marcam falha.
  - Desinstaladores com interface não têm timeout.
- **Processos ignorados:** os navegadores instalados (`NamesOfIgnoredProcesses`), para uma página de
  "sentimos muito" não segurar a tarefa.

### Dry-run (`/N`) no código

- `UninstallManager.RunUninstaller(..., simulate: true)` monta o `ProcessStartInfo`, espera
  `SimulationDelay` e **retorna `null` antes de `Process.Start`** (`Uninstaller/UninstallManager.cs:70-132`, simulação em `:118-123`).
- Os restos só são apagados quando `!isDryRun` (`Program.cs:383-384`).
- Neste spike o dry-run só rodou contra uma lista **sem correspondência**. O dry-run contra um app
  real fica para o plano da VM.

## Restauração do sistema (só leitura)

- **Ativa:** `Get-ComputerRestorePoint` lista o ponto 120 ("Windows Update", 2026-10-30).
- **Limite de frequência:** não há `SystemRestorePointCreationFrequency` em
  `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore`, então vale o padrão do Windows
  de **1 ponto a cada 24 h**.
  - Dentro dessa janela, o `Checkpoint-Computer` emite só um *warning*, não um erro. O app precisa
    tratar esse warning como "não criado".
  - O ponto acima é de 2026-10-30, então um novo seria aceito agora. O spike não criou nenhum.
- **A GUI do BCU cria o próprio ponto de restauração** (`BulkCrapUninstaller/Functions/Tools/SystemRestore.cs`).
  Falta confirmar na VM em que condição ela faz isso, para não criar dois pontos.

## O que o BCU cobre e o que não cobre

**Cobre:**

- Listagem completa, inclusive Store, Steam e órfãos, em JSON.
- Seleção programática por `.bcul` gerado pelo app.
- Dry-run real e seguro no código.
- Desinstalação em lote com espera correta por relançamentos do %TEMP%.
- Automação de desinstaladores com interface.
- Varredura de restos com níveis de confiança.
- Revisão de restos com backup `.reg`, **só na GUI**.

**Não cobre:**

- Revisar restos item a item pelo console.
- Código de saída confiável para falhas de desinstalação.
- Resultado estruturado do `uninstall`: só texto.
- Backup `.reg` dos restos apagados pelo console.
- Executável assinado.
- Runtime com suporte depois de 2026-11-10.

## Implicações para a Fase 1

1. **Seleção no `.bcul` por `RegistryKeyName` com `Equals`**, um Filter por app, e não pelo
   `DisplayName`. O BCU às vezes troca o nome (2 de 73 casos aqui). O `RegistryKeyName` bateu nos 73.
2. **Pré-checagem com `/N /F=json`.** O app lê a linha "matched by the list" no stderr e só continua se o
   conjunto casado for **exatamente** o esperado. Os nomes esperados vêm de `list /F=json`, cruzado
   pelo `RegistryPath`. Qualquer diferença ou erro de leitura aborta, ou seja, a checagem falha fechada.
3. **O resultado nunca vem do console.** Depois da desinstalação, o app relê o registro: a chave que
   sumiu foi removida, a que ficou é mostrada como falha.
4. **Restos só pela GUI do BCU**, com revisão e backup. O console nunca recebe `/J`.

## Decisão: pacote e runtime (2026-11-01)

Escolha: **zip framework-dependent + .NET 8 Desktop Runtime via winget**.

- **Pacote fixo:** `BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip`, com o SHA-256 da tabela acima.
  Se o hash divergir, o download é abortado.
- **Runtime:** quando o `Microsoft.WindowsDesktop.App 8.0.x` não estiver presente, o app oferece instalar
  `Microsoft.DotNet.DesktopRuntime.8` pelo fluxo de instalação que já existe (winget, id confirmado com
  `winget show`, entrada `dotnetdesktop8` do catálogo).
- **Motivo:** o download é pequeno, o hash é fixado por nós e o runtime continua recebendo correções
  pelo canal normal.
- **Risco aceito:** o .NET 8 perde suporte em 2026-11-10. Quando sair um BCU em .NET 10, basta trocar a
  versão e o hash fixos (e o id do runtime).

## Resultado dos testes da etapa 1 (2026-11-01)

O usuário testou na máquina principal (sem VM), com o build de release e o BCU 6.3.0 ao lado do
exe, seguindo o roteiro seguro. Não houve teste de Restauração do Sistema.

- **Dry-run (`/N`) contra apps reais:** casou exatamente os apps selecionados, inclusive um de
  HKCU que o BCU mostra com outro nome.
- **Integridade:** um `version.dll` a mais na pasta impediu o uso do BCU, como esperado.
- **GUI aberta com `.bcul`:** só **filtra** a lista; **não marca** os itens, e o usuário precisa
  marcá-los. A UI do app passou a dizer isso.
- **Ponto de restauração:** a GUI **oferece** criar outro antes de desinstalar. Decisão: o
  Dex WinKit continua criando o dele (conferido pelo `SequenceNumber`, com a escolha no modal), e
  o painel orienta a recusar o do BCU quando o nosso foi criado e a aceitar quando não foi.
- **Primeira execução da GUI:** nenhum diálogo apareceu.
- **Arquivos gravados pelo BCU na própria pasta:** nenhum que a conferência acusasse. Depois de
  usar a GUI, a simulação continuou passando.
- **Desinstalação real** (7-Zip instalado pelo app) e **limite de 24 h** ("ponto não criado" →
  "Continuar sem ponto"): funcionaram como descrito no plano.
- **Ainda sem teste:** comportamento sem o .NET 8 Desktop Runtime e restauração pelo ponto criado.

## Etapa 2: modo direto (2026-11-01)

Implementada depois da validação acima. O modo é escolhido no modal e fixado no plano.

- **Comando:** `BCU-console uninstall <bcul> /U /Q /F=json`. O `/U` é obrigatório por pipe
  (`ReadKey` quebra), e o `/F=json` deixa as mensagens em UTF-8 no stderr. **Nunca `/J`.**
- **Antes de executar:** a lista conferida pela pré-checagem é regravada imediatamente antes, para
  não usar um arquivo alterado no meio.
- **Resultado:** o código de saída vai só para o log (sai 0 mesmo com falha) e o resultado vem da
  releitura do registro.
- **Protegidos forçados:** recusados no modo direto (sem confirmação no BCU, só pela janela).
- **Limite:** 30 min por app, até 4 h; ao estourar, o `runner` encerra a árvore. O próprio BCU já
  encerra desinstaladores silenciosos parados.
- **Teste real:** pendente (passo 10 do roteiro).

## Arquivos do spike (fora do repositório)

Pasta temporária da sessão:
`%LOCALAPPDATA%\Temp\claude\...\scratchpad\`

- `bcu-6.3\`: zip e conteúdo extraído.
- `scripts\`: `spike.bcul`, `malformado.bcul` e `rodar-elevado.ps1`.
- `saidas\`: `*.stdout.raw`, `*.stderr.raw`, `*.exit` e `restauracao.txt`.
