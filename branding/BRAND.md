# Spawn: guia da marca

## Ideia

O símbolo é um **marcador de ponto de origem**: um anel aberto em dois parênteses com um quadrado sólido no
centro. Lido como código, é a chamada `spawn()`. Lido como forma, é o anel se abrindo para liberar o que acabou
de nascer: o PC recém-formatado que já sai pronto. O wordmark `spawn` é desenhado à mão com geometria simples
(círculos, retas e pernas a 15°), em minúsculas.

## Arquivos

| Arquivo | Uso |
|---|---|
| `spawn-symbol.svg` | Símbolo sozinho, todo âmbar, fundo transparente (ícone, favicon, avatar) |
| `spawn-logo-light.svg` | Símbolo + wordmark para fundo claro (anel e wordmark `#0E1014`, quadrado âmbar) |
| `spawn-logo-dark.svg` | Símbolo + wordmark para fundo escuro (símbolo âmbar, wordmark `#F2F3F5`) |
| `png/spawn-symbol-<N>.png` | Símbolo em N × N px (1024 a 16), transparente |
| `png/spawn-logo-<light\|dark>-<N>.png` | Logo com **N px de altura** (a largura acompanha a proporção 698 : 256) |
| `spawn.ico` | Ícone Windows com 16, 24, 32, 48, 64, 128 e 256 px |
| `preview.html` | Folha de teste: tamanhos, fundos claro e escuro, pixel em 16 px, uma cor, contraste |
| `build_brand.py` | Gera os três SVGs a partir das primitivas (fonte da verdade da geometria) |

Os PNGs e o `.ico` foram renderizados com o `render_png.py` da skill logo-design (backend: Chrome headless).
Para regenerar: `python build_brand.py` e depois os comandos de render da seção "Regenerar".

## Cores

| Papel | HEX | RGB | Onde |
|---|---|---|---|
| Âmbar (acento, símbolo) | `#F2B705` | 242, 183, 5 | Quadrado nos dois temas (**nunca muda**); anel no tema escuro; símbolo inteiro no ícone do app e no favicon |
| Tinta | `#0E1014` | 14, 16, 20 | Anel e wordmark no tema claro; superfície escura |
| Off-white | `#F2F3F5` | 242, 243, 245 | Wordmark no tema escuro |
| Superfície clara | `#FFFFFF` / `#F6F7F9` | 255, 255, 255 / 246, 247, 249 | Fundos aprovados da versão clara |
| Superfície escura | `#0E1014` | 14, 16, 20 | Fundo aprovado da versão escura |

Não há equivalente Pantone/CMYK definido. Se houver material impresso, defina a cor com prova física.

### Contraste medido (WCAG 2.x, luminância relativa)

| Elemento | Fundo | Contraste |
|---|---|---|
| Símbolo âmbar `#F2B705` | `#0E1014` | 10,47 : 1 |
| Anel `#0E1014` (versão clara) | `#FFFFFF` | 19,04 : 1 |
| Anel `#0E1014` (versão clara) | `#F6F7F9` | 17,76 : 1 |
| Âmbar `#F2B705` | `#FFFFFF` | 1,82 : 1 ✗ |
| Âmbar `#F2B705` | `#F6F7F9` | 1,70 : 1 ✗ |
| Wordmark `#0E1014` | `#FFFFFF` | 19,04 : 1 |
| Wordmark `#0E1014` | `#F6F7F9` | 17,76 : 1 |
| Wordmark `#F2F3F5` | `#0E1014` | 17,15 : 1 |
| Tinta (uma cor) `#0E1014` | `#F2B705` | 10,47 : 1 |
| Branco (uma cor) `#FFFFFF` | `#0E1014` | 19,04 : 1 |
| Branco `#FFFFFF` (proibido) | `#F2B705` | 1,82 : 1 ✗ |

O mínimo da marca é 3 : 1 para elementos gráficos. Âmbar sobre branco dá **1,8 : 1**, abaixo dele: por isso a
versão clara usa o **anel em tinta** e deixa o âmbar só no quadrado, que fica emoldurado pelo anel escuro.
O símbolo todo âmbar (`spawn-symbol.svg`, ícone do app e favicon) só atinge o mínimo sobre fundo escuro; sobre
fundo claro (aba clara do navegador, barra de tarefas clara) fica em 1,8 : 1.

## Tipografia

- **Wordmark:** letras construídas geometricamente, já em curvas no SVG. **Não é uma fonte** e não depende de
  nenhuma fonte instalada nem de licença. Não tente redigitar "spawn" em outra fonte: use sempre os arquivos.
- **Texto de apoio (UI, site, README):** livre. Se quiser uma sugestão alinhada ao wordmark, use uma sans
  geométrica de licença aberta (SIL OFL), como Inter ou Manrope. É só uma sugestão; nenhuma faz parte da marca.

## Construção

- Símbolo em canvas de 256 × 256, grade de 16 unidades (1 unidade de grade = 1 px quando exportado a 16 px):
  anel com raio externo 112 e espessura 32, fendas verticais de 32, quadrado central de 64.
  As bordas retas caem na grade de pixels em 16 px, por isso o quadrado e as fendas continuam nítidos no favicon.
- Logo horizontal: o símbolo ocupa 75% da altura; a altura-x do wordmark é metade da altura do desenho do símbolo
  e fica centrada nele.

## Área de respeito

Use como medida **x = o lado do quadrado central** (64 de 256 unidades: 25% do canvas do símbolo).

- Em volta do símbolo sozinho: no mínimo **x** livre em todos os lados, medido a partir do desenho (não do canvas).
- Em volta da logo completa: no mínimo **x** livre em todos os lados. Na logo de 256 px de altura, x = 48 px.
- A distância entre o símbolo e o wordmark é fixa. Não a altere.

## Tamanho mínimo

| Peça | Tela | Observação |
|---|---|---|
| Símbolo | **16 px** | Testado: quadrado e fendas legíveis em 16 px nos dois fundos |
| Logo completa | **24 px de altura de arquivo** (≈ 66 px de largura) | Em 20 px o wordmark começa a empastar. Abaixo disso, use só o símbolo |

Tamanho mínimo em impressão não foi testado.

## Uma cor

O símbolo e a logo funcionam em uma cor só:
- **Tinta** `#0E1014` sobre fundos claros e **sobre o âmbar** (o símbolo âmbar some sobre fundo âmbar).
- **Branco** `#FFFFFF` sobre fundos escuros. **Nunca branco sobre âmbar** (1,82 : 1).

Para gerar a versão de uma cor, troque o `fill` dos paths do SVG por uma única cor. Não aplique contorno.

## Usos proibidos

- Mudar a cor do quadrado (é sempre âmbar), trocar a cor do anel fora da regra (âmbar no escuro, tinta no claro)
  ou usar qualquer cor além das listadas.
- Aplicar gradiente, sombra, brilho, contorno, bisel ou qualquer efeito.
- Distorcer, inclinar, girar ou espelhar.
- Redesenhar o wordmark com outra fonte, trocar para maiúsculas ou mudar o espaçamento.
- Fechar as fendas do anel, trocar o quadrado por círculo/ponto ou reposicionar o quadrado.
  (Anel fechado + ponto aproxima a marca de logos existentes como CircleCI, Target e do botão "stop" de player.)
- Colocar o símbolo dentro de grades de quatro quadrados ou formas de "janela" (risco de confusão com o logo
  do Windows).
- Associar a marca ao personagem ou ao logotipo de quadrinhos/filme *Spawn* (Todd McFarlane): nada de capa,
  caveira, correntes, olhos, silhuetas, tipografia pontiaguda, "rasgada", grunge ou metal.
- Usar a logo clara sobre fundo escuro, ou a escura sobre fundo claro.
- Colocar a logo sobre fotos ou padrões sem contraste mínimo de 3 : 1. Nesses casos use a versão de uma cor.

## Marca registrada

Os testes de semelhança feitos aqui (biblioteca de 1.400+ logos da skill e comparação com CircleCI,
DigitalOcean, Convox, Vaddy e Sidekick) **não substituem uma busca de marca registrada**. O nome "Spawn" é marca
de terceiros em quadrinhos e entretenimento. Antes de publicar, faça uma busca no INPI (e no USPTO/EUIPO, se
houver distribuição fora do Brasil) na classe de software, e uma busca reversa de imagem do símbolo.

## Regenerar

```bash
cd branding
python build_brand.py
```

Os PNGs e o `.ico` vêm do `render_png.py` da skill logo-design (`~/.claude/skills/logo-design/scripts/`):
`render_png.py spawn-symbol.svg -o png/spawn-symbol-<N>.png --size <N>`,
`render_png.py spawn-logo-light.svg -o png/spawn-logo-light-<N>.png --width <round(N*698/256)> --height <N>` e
`render_png.py spawn-symbol.svg --ico spawn.ico --ico-sizes 16 24 32 48 64 128 256`.
