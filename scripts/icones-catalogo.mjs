#!/usr/bin/env node
// Ícones do catálogo: relatório de cobertura, rascunho de mapeamento e geração dos assets.
//
// As fontes NÃO são dependências do projeto. Baixe-as fora do repositório, por exemplo:
//   mkdir %TEMP%\icones && cd %TEMP%\icones
//   npm pack simple-icons@16.37.0 @iconify-json/logos@1.2.19 lucide-static@1.73.0
//   (extraia cada .tgz em uma pasta própria: tar -xzf <arquivo>.tgz -C <pasta>)
// e passe a pasta como argumento. O script não usa a rede.
//
// Uso:
//   npm run catalogo:icones                              só o relatório de cobertura
//   npm run catalogo:icones -- <pasta> [opções]
//     --rascunho <arq.json>  grava o rascunho automático {id: "si:slug" | "logos:nome" | null}
//     --aplicar <arq.json>   grava o mapa REVISADO no catálogo (campo `icone`) e gera os assets
//     --gerar                regenera src/assets/icones a partir do `icone` do catálogo
//     --folha <arq.html>     folha de contato para revisão (precisa ficar fora do repositório)
//
// O rascunho só casa nomes; ele erra (ex.: "Cloudflare WARP" casa com o terminal "Warp").
// Todo mapeamento é conferido à mão na folha de contato antes do --aplicar. Ícone errado é
// pior que sem ícone: na dúvida, `null` (o app usa o glifo da categoria).

import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const RAIZ = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const CATALOGO = join(RAIZ, "src", "data", "catalogo.json");
const DESTINO = join(RAIZ, "src", "assets", "icones");
const GLIFOS = join(DESTINO, "glifos.json");

// Versões conferidas (as de THIRD_PARTY_NOTICES.md). Outra versão gera só um aviso.
const VERSOES = { "simple-icons": "16.37.0", "@iconify-json/logos": "1.2.19", "lucide-static": "1.73.0" };
const REGEX_ICONE = /^(si|logos):[a-z0-9-]+$/;
const TINTA = "#0E1014";
const BRANCO = "#FFFFFF";

function argumentos() {
  const a = process.argv.slice(2);
  const comValor = new Set(["--rascunho", "--aplicar", "--folha"]);
  const args = { pasta: undefined, gerar: a.includes("--gerar") };
  for (let i = 0; i < a.length; i++) {
    if (comValor.has(a[i])) args[a[i].slice(2)] = a[++i];
    else if (!a[i].startsWith("--")) args.pasta = a[i];
  }
  return args;
}

// ---------- Contraste (WCAG 2.x) ----------

function luminancia(hex) {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const l = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2];
}

function contraste(a, b) {
  const [x, y] = [luminancia(a), luminancia(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// ---------- Catálogo ----------

function lerCatalogo() {
  const texto = readFileSync(CATALOGO, "utf8");
  const catalogo = JSON.parse(texto);
  const apps = catalogo.categorias.flatMap((c) => c.apps.map((a) => ({ ...a, categoria: c.nome, cor: c.cor })));
  return { texto, catalogo, apps };
}

/** Grava o campo `icone` linha a linha, sem reformatar o arquivo nem tocar nos outros campos. */
function gravarIcones(texto, mapa) {
  const vistos = new Set();
  const linhas = texto.split("\n").map((linha) => {
    const m = /^(\s*\{ "id": "([^"]+)".*?)(?:, "icone": "[^"]*")?( \},?\r?)$/.exec(linha);
    if (!m) return linha;
    vistos.add(m[2]);
    const icone = mapa[m[2]];
    return icone ? `${m[1]}, "icone": "${icone}"${m[3]}` : `${m[1]}${m[3]}`;
  });
  return { texto: linhas.join("\n"), vistos };
}

// ---------- Fontes ----------

/** Acha um pacote extraído: `<pasta>/node_modules/<nome>`, `<pasta>/<nome>` ou `<pasta>/<x>/package`. */
function acharPacote(pasta, nome) {
  const candidatos = [join(pasta, "node_modules", nome), join(pasta, nome)];
  for (const d of readdirSync(pasta, { withFileTypes: true })) {
    if (d.isDirectory()) candidatos.push(join(pasta, d.name, "package"), join(pasta, d.name));
  }
  for (const dir of candidatos) {
    const pj = join(dir, "package.json");
    if (!existsSync(pj)) continue;
    const pacote = JSON.parse(readFileSync(pj, "utf8"));
    if (pacote.name !== nome) continue;
    if (pacote.version !== VERSOES[nome]) {
      console.warn(`aviso: ${nome} ${pacote.version} (conferido com ${VERSOES[nome]}); revise tudo de novo.`);
    }
    return { dir, versao: pacote.version };
  }
  throw new Error(`pacote ${nome} não encontrado em ${pasta}`);
}

function carregarFontes(pasta) {
  const si = acharPacote(pasta, "simple-icons");
  const logos = acharPacote(pasta, "@iconify-json/logos");
  const lucide = acharPacote(pasta, "lucide-static");
  const dados = JSON.parse(readFileSync(join(si.dir, "data", "simple-icons.json"), "utf8"));
  const lista = Array.isArray(dados) ? dados : dados.icons;
  const siPorSlug = new Map();
  for (const i of lista) {
    if (i.slug && existsSync(join(si.dir, "icons", `${i.slug}.svg`))) siPorSlug.set(i.slug, i);
  }
  const conjunto = JSON.parse(readFileSync(join(logos.dir, "icons.json"), "utf8"));
  return { si, logos, lucide, siPorSlug, conjunto };
}

/** Simple Icons: quadrado na cor da marca e o glifo por cima, na cor de maior contraste. */
function svgSimpleIcons(fontes, slug) {
  const info = fontes.siPorSlug.get(slug);
  if (!info) throw new Error(`si:${slug} não existe no Simple Icons ${fontes.si.versao}`);
  const bruto = readFileSync(join(fontes.si.dir, "icons", `${slug}.svg`), "utf8");
  const d = /<path d="([^"]+)"/.exec(bruto)?.[1];
  if (!d) throw new Error(`si:${slug}: path não encontrado`);
  const fundo = `#${info.hex.toUpperCase()}`;
  const glifo = contraste(BRANCO, fundo) >= contraste(TINTA, fundo) ? BRANCO : TINTA;
  return (
    `<!-- Simple Icons ${fontes.si.versao} (CC0-1.0): ${slug} -->\n` +
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="${fundo}"/>` +
    `<path fill="${glifo}" transform="translate(4.5 4.5) scale(.625)" d="${d}"/></svg>\n`
  );
}

/** SVG Logos: logo colorido com margem, sobre um quadrado branco. */
function svgLogos(fontes, nome) {
  const c = fontes.conjunto;
  const real = c.icons[nome] ? nome : c.aliases?.[nome]?.parent;
  const icone = real && c.icons[real];
  if (!icone) throw new Error(`logos:${nome} não existe no SVG Logos ${fontes.logos.versao}`);
  const w = icone.width ?? c.width ?? 16;
  const h = icone.height ?? c.height ?? 16;
  return (
    `<!-- SVG Logos ${fontes.logos.versao} (CC0-1.0): ${nome} -->\n` +
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="${BRANCO}"/>` +
    `<svg x="3.5" y="3.5" width="17" height="17" viewBox="${icone.left ?? 0} ${icone.top ?? 0} ${w} ${h}">${icone.body}</svg></svg>\n`
  );
}

/** Lucide: traço branco fixo (o quadrado com a cor da categoria fica no componente). */
function svgLucide(fontes, nome) {
  const arq = join(fontes.lucide.dir, "icons", `${nome}.svg`);
  if (!existsSync(arq)) throw new Error(`glifo Lucide "${nome}" não existe no lucide-static ${fontes.lucide.versao}`);
  const miolo = readFileSync(arq, "utf8")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<svg[\s\S]*?>/, "")
    .replace(/<\/svg>/, "")
    .replace(/\s*\n\s*/g, "")
    .replace(/ \/>/g, "/>");
  return (
    `<!-- @license lucide-static v${fontes.lucide.versao} - ISC: ${nome} -->\n` +
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="${BRANCO}" stroke-width="2" ` +
    `stroke-linecap="round" stroke-linejoin="round">${miolo}</svg>\n`
  );
}

function svgDoIcone(fontes, icone) {
  if (!REGEX_ICONE.test(icone)) throw new Error(`icone inválido: ${icone}`);
  const [fonte, nome] = icone.split(":");
  return fonte === "si" ? svgSimpleIcons(fontes, nome) : svgLogos(fontes, nome);
}

function glifosUsados() {
  const g = JSON.parse(readFileSync(GLIFOS, "utf8"));
  return { porCategoria: g.categorias, busca: g.busca, nomes: [...new Set([...Object.values(g.categorias), g.busca])] };
}

/** Regrava src/assets/icones/{si,logos,lucide} só com o que o catálogo e o glifos.json usam. */
function gerarAssets(fontes, apps) {
  const desejados = new Map();
  for (const icone of new Set(apps.map((a) => a.icone).filter(Boolean))) {
    const [fonte, nome] = icone.split(":");
    desejados.set(join(fonte, `${nome}.svg`), svgDoIcone(fontes, icone));
  }
  for (const nome of glifosUsados().nomes) desejados.set(join("lucide", `${nome}.svg`), svgLucide(fontes, nome));

  let gravados = 0;
  let removidos = 0;
  for (const pasta of ["si", "logos", "lucide"]) {
    const dir = join(DESTINO, pasta);
    mkdirSync(dir, { recursive: true });
    for (const arq of readdirSync(dir)) {
      if (arq.endsWith(".svg") && !desejados.has(join(pasta, arq))) {
        rmSync(join(dir, arq));
        removidos++;
      }
    }
  }
  for (const [rel, svg] of desejados) {
    const arq = join(DESTINO, rel);
    if (!existsSync(arq) || readFileSync(arq, "utf8") !== svg) {
      writeFileSync(arq, svg);
      gravados++;
    }
  }
  console.log(`assets: ${desejados.size} arquivo(s) em src/assets/icones (${gravados} gravado(s), ${removidos} removido(s))`);
}

// ---------- Rascunho (casamento por nome) ----------

function normalizar(s) {
  return s
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/\+/g, "plus")
    .replace(/[^a-z0-9]/g, "");
}

/**
 * Nomes pelos quais um app pode aparecer nas fontes: nome, nome sem parênteses, id e winget_id.
 * O editor sozinho (ex.: "Microsoft") fica de fora de propósito: casava dezenas de apps com o
 * logo genérico da empresa.
 */
function chavesDoApp(app) {
  const semParenteses = app.nome.replace(/\([^)]*\)/g, " ");
  const partes = app.winget_id.split(".");
  return [
    ["nome", app.nome],
    ["nome", semParenteses],
    // "Python 3.14" -> "Python": tira números de versão do fim.
    ["nome sem versão", semParenteses.replace(/[\s\d.]+$/g, "")],
    ["id", app.id],
    ["winget", partes.slice(1).join("")],
    ["winget", partes.join("")],
  ]
    .map(([tipo, v]) => [tipo, normalizar(v)])
    .filter(([, v]) => v.length >= 2);
}

function indiceDasFontes(fontes) {
  const indice = new Map();
  const por = (chave, icone) => {
    const k = normalizar(chave);
    if (k.length < 2) return;
    if (!indice.has(k)) indice.set(k, []);
    if (!indice.get(k).includes(icone)) indice.get(k).push(icone);
  };
  for (const [slug, i] of fontes.siPorSlug) {
    por(i.title, `si:${slug}`);
    por(slug, `si:${slug}`);
    for (const a of i.aliases?.aka ?? []) por(a, `si:${slug}`);
    for (const a of i.aliases?.dup ?? []) por(a.title, `si:${slug}`);
    for (const a of Object.values(i.aliases?.loc ?? {})) por(a, `si:${slug}`);
  }
  const nomes = new Set(Object.keys(fontes.conjunto.icons));
  for (const nome of nomes) {
    // "slack-icon" é o símbolo e "slack" o logotipo por extenso: prefira o símbolo.
    if (!nome.endsWith("-icon") && nomes.has(`${nome}-icon`)) continue;
    por(nome.replace(/-icon$/, ""), `logos:${nome}`);
  }
  return indice;
}

/** Primeira chave que casa por igualdade; Simple Icons antes do SVG Logos. */
function sugerir(app, indice) {
  for (const [tipo, chave] of chavesDoApp(app)) {
    const achados = indice.get(chave);
    if (!achados) continue;
    const icone = achados.find((i) => i.startsWith("si:")) ?? achados[0];
    return { icone, motivo: tipo, outros: achados.filter((i) => i !== icone) };
  }
  return null;
}

// ---------- Relatório ----------

function relatorio(catalogo, apps, indice, fontes) {
  console.log("Ícones de marca por categoria (com ícone / total · Simple Icons · SVG Logos):");
  let si = 0;
  let logos = 0;
  for (const c of catalogo.categorias) {
    const com = c.apps.filter((a) => a.icone);
    const nSi = com.filter((a) => a.icone.startsWith("si:")).length;
    si += nSi;
    logos += com.length - nSi;
    console.log(`  ${c.nome.padEnd(30)} ${String(com.length).padStart(3)} / ${String(c.apps.length).padStart(3)} · si ${nSi} · logos ${com.length - nSi}`);
  }
  const total = si + logos;
  console.log(`  ${"TOTAL".padEnd(30)} ${String(total).padStart(3)} / ${apps.length} (${((total / apps.length) * 100).toFixed(1)}%) · si ${si} · logos ${logos}`);

  const sem = apps.filter((a) => !a.icone);
  console.log(`\nSem ícone de marca (${sem.length}); usam o glifo da categoria:`);
  for (const c of catalogo.categorias) {
    const nomes = c.apps.filter((a) => !a.icone).map((a) => a.nome);
    if (nomes.length) console.log(`  ${c.nome}: ${nomes.join("; ")}`);
  }
  if (indice) {
    const sugestoes = sem.map((a) => [a, sugerir(a, indice)]).filter(([, s]) => s);
    if (sugestoes.length) {
      console.log(`\nCasamentos automáticos NÃO aplicados (${sugestoes.length}); recusados na revisão ou ainda por revisar:`);
      for (const [a, s] of sugestoes) console.log(`  ${a.id} (${a.nome}) -> ${s.icone} [${s.motivo}]`);
    }
  }

  if (fontes) {
    // O pacote é CC0, mas alguns ícones trazem licença própria no simple-icons.json.
    const proprias = [...new Set(apps.map((a) => a.icone).filter((i) => i?.startsWith("si:")))]
      .map((i) => fontes.siPorSlug.get(i.slice(3)))
      .filter((i) => i?.license && i.license.type !== "CC0-1.0")
      .sort((a, b) => a.slug.localeCompare(b.slug));
    console.log(`\nÍcones do Simple Icons com licença própria (${proprias.length}); precisam constar em THIRD_PARTY_NOTICES.md:`);
    for (const i of proprias) {
      console.log(`  ${i.slug.padEnd(18)} ${i.license.type}${i.license.url ? ` (${i.license.url})` : ""} · ${i.source}`);
    }
  }

  const glifos = glifosUsados();
  console.log("\nGlifo branco sobre a cor da categoria (mínimo 3:1):");
  for (const c of catalogo.categorias) {
    const r = contraste(BRANCO, c.cor);
    const glifo = glifos.porCategoria[c.nome];
    console.log(`  ${c.nome.padEnd(30)} ${c.cor} ${r.toFixed(2)}:1 ${r < 3 ? "ABAIXO DE 3:1" : ""} ${glifo ? `(${glifo})` : "SEM GLIFO em glifos.json"}`);
  }
}

// ---------- Folha de contato ----------

function folhaDeContato(fontes, catalogo, indice, destino) {
  const abs = resolve(destino);
  if (!relative(RAIZ, abs).startsWith("..")) throw new Error("--folha precisa apontar para fora do repositório");
  const uri = (svg) => `data:image/svg+xml;base64,${Buffer.from(svg).toString("base64")}`;
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const glifos = glifosUsados();
  let html =
    `<!doctype html><meta charset="utf-8"><title>Ícones do catálogo: folha de contato</title><style>` +
    `body{font:13px system-ui;margin:16px;background:#f1f5f9;color:#1e293b}h2{margin:18px 0 6px}` +
    `.g{display:grid;grid-template-columns:repeat(4,1fr);gap:6px}.c{display:flex;gap:8px;align-items:center;background:#fff;border:1px solid #e2e8f0;border-radius:8px;padding:6px;min-width:0}` +
    `.t{display:flex;gap:4px;padding:4px;border-radius:6px}.cl{background:#fff}.es{background:#161922}` +
    `img,.q{width:32px;height:32px;border-radius:6px;outline:1px solid rgb(128 128 128 / .35);outline-offset:-1px;display:block}` +
    `.q{display:flex;align-items:center;justify-content:center}.q img{width:18px;height:18px;outline:0;border-radius:0}` +
    `.x{min-width:0}.x b,.x span{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.x span{color:#475569;font-size:11px}.sem{opacity:.75}</style>` +
    `<h1>Ícones do catálogo</h1><p>Confira app por app: o ícone é o do programa certo? Na dúvida, null.</p>`;
  for (const c of catalogo.categorias) {
    const com = c.apps.filter((a) => a.icone).length;
    html += `<h2>${esc(c.nome)} (${com}/${c.apps.length})</h2><div class="g">`;
    const glifo = uri(svgLucide(fontes, glifos.porCategoria[c.nome] ?? glifos.busca));
    for (const a of c.apps) {
      let img;
      let legenda;
      if (a.icone) {
        const [fonte, nome] = a.icone.split(":");
        const titulo = fonte === "si" ? fontes.siPorSlug.get(nome)?.title : nome;
        img = `<img src="${uri(svgDoIcone(fontes, a.icone))}">`;
        legenda = `${a.icone} · ${esc(titulo ?? "?")}`;
      } else {
        img = `<span class="q" style="background:${c.cor}"><img src="${glifo}"></span>`;
        const s = sugerir({ ...a }, indice);
        legenda = s ? `sem ícone (recusado: ${s.icone})` : "sem ícone";
      }
      html +=
        `<div class="c${a.icone ? "" : " sem"}"><span class="t cl">${img}</span><span class="t es">${img}</span>` +
        `<span class="x"><b>${esc(a.nome)}</b><span>${esc(a.winget_id)}</span><span>${legenda}</span></span></div>`;
    }
    html += `</div>`;
  }
  writeFileSync(abs, html);
  console.log(`folha de contato: ${abs}`);
}

// ---------- Principal ----------

function main() {
  const args = argumentos();
  let { texto, catalogo, apps } = lerCatalogo();
  const precisaDeFontes = args.rascunho || args.aplicar || args.gerar || args.folha;
  if (!args.pasta) {
    if (precisaDeFontes) throw new Error("informe a pasta dos pacotes extraídos (veja o cabeçalho do script)");
    relatorio(catalogo, apps, null, null);
    return;
  }
  const fontes = carregarFontes(resolve(args.pasta));
  const indice = indiceDasFontes(fontes);

  if (args.rascunho) {
    const rascunho = Object.fromEntries(apps.map((a) => [a.id, sugerir(a, indice)?.icone ?? null]));
    writeFileSync(resolve(args.rascunho), JSON.stringify(rascunho, null, 1) + "\n");
    const n = Object.values(rascunho).filter(Boolean).length;
    console.log(`rascunho: ${n} de ${apps.length} casados automaticamente (NÃO revisado) em ${resolve(args.rascunho)}`);
  }

  if (args.aplicar) {
    const mapa = JSON.parse(readFileSync(resolve(args.aplicar), "utf8"));
    const ids = new Set(apps.map((a) => a.id));
    for (const [id, icone] of Object.entries(mapa)) {
      if (!ids.has(id)) throw new Error(`mapa: id fora do catálogo: ${id}`);
      if (icone !== null) svgDoIcone(fontes, icone); // falha se o ícone não existir
    }
    const r = gravarIcones(texto, mapa);
    if (r.vistos.size !== apps.length) throw new Error(`só ${r.vistos.size} de ${apps.length} linhas de app reconhecidas`);
    writeFileSync(CATALOGO, r.texto);
    ({ texto, catalogo, apps } = lerCatalogo());
    console.log(`catálogo: campo icone gravado em ${apps.filter((a) => a.icone).length} app(s)`);
  }

  if (args.aplicar || args.gerar) gerarAssets(fontes, apps);
  if (args.folha) folhaDeContato(fontes, catalogo, indice, args.folha);
  relatorio(catalogo, apps, indice, fontes);
}

try {
  main();
} catch (e) {
  console.error(`erro: ${e.message}`);
  process.exit(2);
}
