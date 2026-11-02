# Plano de teste manual do desinstalador (VM)

O desinstalador remove programas de verdade. **Rode estes testes só numa VM com snapshot**,
nunca na máquina de desenvolvimento.

O plano cobre:

- o caminho da etapa 1: lista, proteção, simulação, ponto de restauração, janela do BCU e conferência no registro;
- as dúvidas que ficaram em aberto no [spike](bcu-spike.md).

Anote o resultado de cada passo (ok/falhou + observação) e guarde os logs de
`%LOCALAPPDATA%\DexWinKit\logs\`.

> **Já testado em 2026-11-01**, na máquina principal, com o roteiro seguro (lista, simulação,
> integridade e desinstalação do 7-Zip; sem restauração). Resultados em
> [bcu-spike.md](bcu-spike.md#resultado-dos-testes-da-etapa-1-2026-11-01). As perguntas
> do passo 6.4 estão respondidas: a janela do BCU só filtra (é preciso marcar os apps), não mostra
> diálogo de primeira execução e oferece outro ponto de restauração, que deve ser recusado quando o
> Dex WinKit já criou o dele. Continuam pendentes os passos 4 (sem .NET 8) e 9 (restauração).

## Preparação

1. **VM:** Windows 11 recente, com rede, Restauração do Sistema **ativada** no C:
   (`Enable-ComputerRestore -Drive C:\` num PowerShell elevado, dentro da VM).
2. **Build:** `npm run tauri build -- --no-bundle` na máquina de desenvolvimento. Copie
   `src-tauri\target\release\dex-winkit.exe` para a VM, por exemplo em `C:\DexWinKit\`.
3. **Não** copie o BCU junto: o teste cobre o download. O .NET 8 Desktop Runtime **não** deve
   estar instalado na VM no começo.
4. **Snapshot `base`.**

## Passo 1: apps de teste

1. Abra o Dex WinKit (UAC uma vez).
2. Na aba Instalar, marque **7-Zip** e **Notepad++** e clique em "Instalar agora". Espere os dois
   ficarem "Instalado".
3. Abra o 7-Zip e o Notepad++ uma vez e altere qualquer opção, para gerarem configurações em
   AppData e no registro.
4. **Snapshot `com-apps`.**

## Passo 2: inventário antes

Num PowerShell elevado da VM, grave o estado antes de cada teste destrutivo:

```powershell
$saida = "C:\inventario-$(Get-Date -Format yyyyMMdd-HHmmss).txt"
& {
  'Uninstall:'
  'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall',
  'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall',
  'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall' |
    ForEach-Object { Get-ChildItem $_ -ErrorAction SilentlyContinue } |
    ForEach-Object { "$($_.Name) | $((Get-ItemProperty $_.PSPath).DisplayName)" }
  'Pastas:'
  "$env:ProgramFiles\7-Zip", "$env:ProgramFiles\Notepad++", "${env:ProgramFiles(x86)}\Notepad++",
  "$env:APPDATA\Notepad++", "$env:LOCALAPPDATA\Notepad++", "$env:ProgramData\Notepad++" |
    ForEach-Object { "$_ : $(Test-Path $_)" }
  'Chaves:'
  'HKCU:\Software\7-Zip', 'HKLM:\SOFTWARE\7-Zip', 'HKCU:\Software\Notepad++', 'HKLM:\SOFTWARE\Notepad++',
  'HKLM:\SOFTWARE\WOW6432Node\Notepad++' | ForEach-Object { "$_ : $(Test-Path $_)" }
  'Pontos de restauração:'
  Get-ComputerRestorePoint | Format-Table SequenceNumber, Description, CreationTime | Out-String
} | Out-File $saida -Encoding utf8
$saida
```

## Passo 3: lista e proteção (não destrutivo)

| # | Ação | Esperado |
|---|---|---|
| 3.1 | Abra a aba Desinstalar | A lista mostra 7-Zip e Notepad++, sem componentes de sistema (KBs, "Update for") e sem itens repetidos |
| 3.2 | Filtre por "visual" e ordene por tamanho e por publisher | Busca e ordenações funcionam |
| 3.3 | Procure Visual C++ Redistributable, WebView2 e (se houver) .NET | Aparecem com o selo "protegido" e a caixa travada |
| 3.4 | Clique em "Forçar" num protegido e digite algo diferente de FORÇAR | "Liberar seleção" continua desabilitado |
| 3.5 | Digite FORÇAR e confirme; depois clique em "Travar" | A caixa destrava; depois volta a travar e o item sai da seleção |
| 3.6 | Abra o app sem elevação (`DEXWINKIT_SEM_MANIFESTO_ADMIN=1` no build, ou rode o build de dev num terminal comum) | A aba Desinstalar fica desabilitada e o banner de administrador aparece |

## Passo 4: runtime ausente

| # | Ação | Esperado |
|---|---|---|
| 4.1 | Marque 7-Zip → Desinstalar selecionados → Desinstalar | O painel mostra "Falta o .NET 8 Desktop Runtime"; nada é baixado nem desinstalado |
| 4.2 | Clique em "Ir para a instalação do .NET 8" | Volta à aba Instalar com ".NET Desktop Runtime 8" marcado |
| 4.3 | Instale-o | Instalado (`Microsoft.DotNet.DesktopRuntime.8`) |

## Passo 5: simulação (dry-run)

| # | Ação | Esperado |
|---|---|---|
| 5.1 | Grave o inventário (passo 2). Marque 7-Zip e Notepad++ → "Simular (dry-run)" | O BCU ainda não existe: o painel informa o download que *seria* feito e que a simulação do BCU não rodou. `%LOCALAPPDATA%\DexWinKit\tools\bcu\` **não** é criado |
| 5.2 | Confira o log `uninstall-*.log` | Tem a seleção, o XML do `.bcul` e as 4 linhas de comando (list, uninstall `/N /F=json`, Checkpoint-Computer, BCUninstaller.exe) |
| 5.3 | Grave o inventário de novo e compare | Idêntico; nenhum ponto de restauração novo |

## Passo 6: desinstalação real

| # | Ação | Esperado |
|---|---|---|
| 6.1 | Marque 7-Zip e Notepad++ → Desinstalar, com "Criar ponto de restauração" ligado | Etapas: seleção ok → runtime ok → BCU baixado e conferido → simulação "casou exatamente os 2" → ponto criado → janela do BCU aberta |
| 6.2 | Confira o log | A linha do zip com o SHA-256 `4bfa6025…ce5c17` e a saída do dry-run com os 2 nomes |
| 6.3 | `Get-ComputerRestorePoint` | Há um ponto "Dex WinKit - antes de desinstalar" |
| 6.4 | Na janela do BCU | **Anote:** a lista vem só com os 2 apps? Eles já vêm marcados ou é preciso marcar? Aparece algum diálogo de primeira execução? O BCU oferece criar **outro** ponto de restauração? |
| 6.5 | Desinstale os 2 pelo BCU e, na revisão de restos, anote o que ele achou (caminho e confiança) e se oferece backup `.reg`. Remova só o que for claramente dos 2 apps | O BCU conclui sem erro |
| 6.6 | Feche a janela do BCU | O Dex WinKit mostra "✓ Removido" para os 2 e a lista é atualizada |
| 6.7 | Grave o inventário e compare | Chaves Uninstall dos 2 sumiram. **Anote** quais pastas e chaves de restos sobraram |
| 6.8 | Confira que Visual C++, WebView2 e .NET 8 continuam no registro | Continuam |
| 6.9 | Veja se o BCU gravou arquivos em `%LOCALAPPDATA%\DexWinKit\tools\bcu\6.3.0\` e rode outra simulação | Se aparecer "arquivo inesperado na pasta do BCU", **anote o nome**: a lista de extensões toleradas em `bcu.rs` precisa ser ajustada |

## Passo 7: ponto de restauração recusado (limite de 24 h)

| # | Ação | Esperado |
|---|---|---|
| 7.1 | Reinstale o 7-Zip pela aba Instalar e desinstale de novo com o ponto ligado | O painel mostra "O ponto de restauração não foi criado", com o aviso do Windows |
| 7.2 | Clique em "Continuar sem ponto" | A janela do BCU abre. O log registra "usuário optou por continuar sem ponto de restauração" |
| 7.3 | Feche a janela do BCU **sem** desinstalar | O resultado mostra "✕ Ainda instalado" |
| 7.4 | Clique em "Verificar novamente" depois de desinstalar pelo BCU (abra o BCU pelo menu Iniciar) | Passa a mostrar "✓ Removido" |

## Passo 8: integridade do BCU

| # | Ação | Esperado |
|---|---|---|
| 8.1 | Crie um arquivo vazio `version.dll` em `%LOCALAPPDATA%\DexWinKit\tools\bcu\6.3.0\` e rode uma simulação | Falha com "arquivo inesperado na pasta do BCU: version.dll"; o BCU não é executado |
| 8.2 | Remova o `version.dll`, altere um byte do `Licence.txt` e simule | Falha com "SHA-256 divergente" |
| 8.3 | Restaure o snapshot ou apague a pasta `6.3.0` e simule de novo | Volta a funcionar (a desinstalação real baixa de novo, reaproveitando o zip já conferido) |

## Passo 9: restauração

1. Restaure o ponto do passo 6.3 (`rstrui.exe` → escolher "Dex WinKit - antes de desinstalar").
2. Depois do reinício, confira:
   - 7-Zip e Notepad++ voltaram às chaves Uninstall e aparecem na aba Desinstalar;
   - os executáveis abrem;
   - os protegidos continuam presentes.
3. Anote o que **não** voltou (por exemplo, arquivos de AppData removidos como restos não
   costumam voltar com a Restauração do Sistema).

## Passo 10: modo direto (etapa 2)

Pode ser feito na máquina principal com um app descartável (7-Zip), como na etapa 1.

| # | Ação | Esperado |
|---|---|---|
| 10.1 | Instale o 7-Zip pela aba Instalar. Marque-o → Desinstalar selecionados → escolha **"Direto, sem janela do BCU"** → Simular | O painel diz "Modo direto". O 4º comando é `BCU-console.exe uninstall … /U /Q /F=json`, sem `/J` e sem `BCUninstaller.exe` |
| 10.2 | Force um protegido e selecione-o junto | No modal, "Direto" fica desabilitado, com a explicação |
| 10.3 | Só o 7-Zip, modo direto, ponto ligado → Desinstalar | Etapas até "Desinstalação direta pelo BCU". Se o ponto for recusado (24 h), "Continuar sem ponto" segue no modo direto. A janela do BCU **não** abre. O painel mostra a última linha do BCU (`Running: …`) |
| 10.4 | Espere terminar | "BCU terminou (código …)" e "✓ Removido" para o 7-Zip. O log tem as linhas `bcu> …` |
| 10.5 | Confira `C:\Program Files\7-Zip` e `HKCU\Software\7-Zip` | Podem ter sobrado: o modo direto não limpa restos (anote o que ficou) |
| 10.6 | **Anote:** apareceu alguma janela de desinstalador durante o processo? | Com `/Q` o 7-Zip deve usar o desinstalador silencioso; se aparecer janela, ela é conduzida pelo BCU |

## Ao final

- Restaure o snapshot `base`, se estiver numa VM.
- Envie as anotações dos passos 6.4, 6.5, 6.7, 6.9, 9 e 10, junto com os logs `uninstall-*.log`.
