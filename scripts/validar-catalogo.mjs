#!/usr/bin/env node
// Valida src/data/catalogo.json contra o winget instalado nesta máquina.
//
// Para cada app roda: winget show --id <id> -e --source winget
//   --accept-source-agreements --disable-interactivity
// e classifica pelo CÓDIGO DE SAÍDA (não pelo texto, que muda com o idioma do Windows):
//   0           -> ok
//   0x8A150014  -> não encontrado (APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND)
//   outro       -> erro (rede, fonte indisponível, timeout...); tenta mais uma vez
// Também confere estrutura (campos obrigatórios, ids duplicados, formato dos ids) e, se o
// Chocolatey estiver instalado, cada choco_id: choco search <id> --exact --limit-output
// (a saída são linhas "id|versão"; sem linha correspondente = não encontrado).
// A estrutura inclui os ícones (sem rede): formato do campo `icone`, arquivo em
// src/assets/icones, mesmo ícone em apps sem relação, glifo de cada categoria e arquivos sem uso.
//
// Uso:
//   npm run catalogo:validar                       valida o catálogo inteiro
//   npm run catalogo:validar -- --so-estrutura     só a estrutura, sem chamar o winget
//   npm run catalogo:validar -- --sem-choco        não confere os choco_id
//   npm run catalogo:validar -- --ids A.B,C.D      valida ids candidatos (fora do catálogo)
//   npm run catalogo:validar -- --json saida.json  grava o resultado em JSON
// Código de saída diferente de zero se houver qualquer falha.

import { execFile } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";

const CONCORRENCIA = 3;
const TIMEOUT_MS = 90_000;
const NAO_ENCONTRADO = 0x8a150014;
// Mesma regex de src-tauri/src/validacao.rs
const REGEX_ID = /^[A-Za-z0-9][A-Za-z0-9._+-]*$/;
const REGEX_COR = /^#[0-9a-fA-F]{6}$/;
const REGEX_ICONE = /^(si|logos):[a-z0-9-]+$/;
// Ícones que podem se repetir em apps de editores (primeiro trecho do winget_id) diferentes.
// Do mesmo editor a repetição é aceita (ex.: Python e Python Install Manager). Fora disso,
// ícone repetido costuma ser engano de mapeamento: só entra aqui depois de conferido.
// Formato: { "si:exemplo": ["id-do-app-1", "id-do-app-2"] }
const ICONES_COMPARTILHADOS = {};

const caminhoCatalogo = new URL("../src/data/catalogo.json", import.meta.url);
const pastaIcones = new URL("../src/assets/icones/", import.meta.url);

function argumentos() {
  const a = process.argv.slice(2);
  const valor = (nome) => {
    const i = a.indexOf(nome);
    return i >= 0 ? a[i + 1] : undefined;
  };
  return {
    soEstrutura: a.includes("--so-estrutura"),
    semChoco: a.includes("--sem-choco"),
    ids: valor("--ids")?.split(",").map((s) => s.trim()).filter(Boolean),
    json: valor("--json"),
  };
}

/** Confere a estrutura do catálogo; devolve a lista de apps e os problemas encontrados. */
function checarEstrutura(catalogo) {
  const problemas = [];
  const apps = [];
  const idsVistos = new Map();
  const wingetVistos = new Map();

  if (!Array.isArray(catalogo.categorias) || catalogo.categorias.length === 0) {
    problemas.push("catálogo sem 'categorias'");
    return { apps, problemas };
  }
  const nomesDeCategoria = new Set();
  for (const [ci, cat] of catalogo.categorias.entries()) {
    const rotuloCat = `categorias[${ci}] (${cat.nome ?? "?"})`;
    if (!cat.nome) problemas.push(`${rotuloCat}: sem 'nome'`);
    else if (nomesDeCategoria.has(cat.nome)) problemas.push(`${rotuloCat}: nome de categoria repetido`);
    else nomesDeCategoria.add(cat.nome);
    if (!REGEX_COR.test(cat.cor ?? "")) problemas.push(`${rotuloCat}: 'cor' deve ser #rrggbb`);
    if (!Array.isArray(cat.apps) || cat.apps.length === 0) {
      problemas.push(`${rotuloCat}: sem apps`);
      continue;
    }
    for (const app of cat.apps) {
      const rotulo = `${cat.nome} / ${app.id ?? app.nome ?? "?"}`;
      for (const campo of ["id", "nome", "descricao", "winget_id"]) {
        if (!app[campo] || typeof app[campo] !== "string") {
          problemas.push(`${rotulo}: campo '${campo}' ausente`);
        }
      }
      if (app.id && !REGEX_ID.test(app.id)) problemas.push(`${rotulo}: id fora do formato`);
      if (app.winget_id && !REGEX_ID.test(app.winget_id)) problemas.push(`${rotulo}: winget_id fora do formato`);
      if (app.choco_id !== undefined && !REGEX_ID.test(app.choco_id)) {
        problemas.push(`${rotulo}: choco_id fora do formato`);
      }
      if (app.id) {
        if (idsVistos.has(app.id)) problemas.push(`${rotulo}: id duplicado (já em ${idsVistos.get(app.id)})`);
        else idsVistos.set(app.id, cat.nome);
      }
      if (app.winget_id) {
        const chave = app.winget_id.toLowerCase();
        if (wingetVistos.has(chave)) problemas.push(`${rotulo}: winget_id duplicado (já em ${wingetVistos.get(chave)})`);
        else wingetVistos.set(chave, app.id);
      }
      apps.push({ categoria: cat.nome, id: app.id, winget_id: app.winget_id, choco_id: app.choco_id, icone: app.icone });
    }
  }
  problemas.push(...checarIcones(catalogo, apps));
  return { apps, problemas };
}

/** Ícones: formato, arquivo presente, repetição entre apps sem relação, glifos e arquivos sem uso. */
function checarIcones(catalogo, apps) {
  const problemas = [];
  const porIcone = new Map();
  for (const app of apps) {
    if (app.icone === undefined) continue;
    const rotulo = `${app.categoria} / ${app.id}`;
    if (typeof app.icone !== "string" || !REGEX_ICONE.test(app.icone)) {
      problemas.push(`${rotulo}: icone fora do formato (si:<slug> ou logos:<nome>)`);
      continue;
    }
    const [fonte, nome] = app.icone.split(":");
    if (!existsSync(new URL(`${fonte}/${nome}.svg`, pastaIcones))) {
      problemas.push(`${rotulo}: icone ${app.icone} sem arquivo em src/assets/icones/${fonte}/ (rode npm run catalogo:icones -- <pasta> --gerar)`);
    }
    if (!porIcone.has(app.icone)) porIcone.set(app.icone, []);
    porIcone.get(app.icone).push(app);
  }
  for (const [icone, usos] of porIcone) {
    const editores = new Set(usos.map((a) => (a.winget_id ?? "").split(".")[0].toLowerCase()));
    if (editores.size <= 1) continue;
    const liberados = new Set(ICONES_COMPARTILHADOS[icone] ?? []);
    const fora = usos.filter((a) => !liberados.has(a.id));
    if (fora.length > 0) {
      problemas.push(`icone ${icone} repetido em apps de editores diferentes: ${usos.map((a) => a.id).join(", ")} (se for de propósito, liste em ICONES_COMPARTILHADOS)`);
    }
  }

  let glifos;
  try {
    glifos = JSON.parse(readFileSync(new URL("glifos.json", pastaIcones), "utf8"));
  } catch (e) {
    return [...problemas, `src/assets/icones/glifos.json ilegível: ${e.message}`];
  }
  const nomesDeGlifo = new Set([glifos.busca]);
  for (const cat of catalogo.categorias) {
    const glifo = glifos.categorias?.[cat.nome];
    if (!glifo) problemas.push(`categoria "${cat.nome}" sem glifo em glifos.json`);
    else nomesDeGlifo.add(glifo);
  }
  for (const nome of nomesDeGlifo) {
    if (!nome || !existsSync(new URL(`lucide/${nome}.svg`, pastaIcones))) {
      problemas.push(`glifo "${nome}" sem arquivo em src/assets/icones/lucide/`);
    }
  }
  // Arquivos que nada usa (sobras de um mapeamento antigo).
  const usados = new Set([...porIcone.keys()].map((i) => i.replace(":", "/")));
  for (const n of nomesDeGlifo) usados.add(`lucide/${n}`);
  for (const pasta of ["si", "logos", "lucide"]) {
    const dir = new URL(`${pasta}/`, pastaIcones);
    if (!existsSync(dir)) continue;
    for (const arq of readdirSync(dir)) {
      if (arq.endsWith(".svg") && !usados.has(`${pasta}/${arq.slice(0, -4)}`)) {
        problemas.push(`src/assets/icones/${pasta}/${arq} não é usado por nenhum app`);
      }
    }
  }
  return problemas;
}

function wingetShow(wingetId) {
  const args = [
    "show", "--id", wingetId, "-e", "--source", "winget",
    "--accept-source-agreements", "--disable-interactivity",
  ];
  return new Promise((resolve) => {
    execFile("winget", args, { windowsHide: true, timeout: TIMEOUT_MS }, (erro, stdout) => {
      if (!erro) return resolve({ estado: "ok" });
      if (erro.code === "ENOENT") return resolve({ estado: "erro", detalhe: "winget não encontrado no PATH" });
      if (erro.killed) return resolve({ estado: "erro", detalhe: "timeout" });
      const codigo = typeof erro.code === "number" ? erro.code >>> 0 : null;
      if (codigo === NAO_ENCONTRADO) return resolve({ estado: "nao_encontrado" });
      const ultima = String(stdout).trim().split(/\r?\n/).pop() ?? "";
      resolve({ estado: "erro", detalhe: `código 0x${(codigo ?? 0).toString(16).toUpperCase()} ${ultima}`.trim() });
    });
  });
}

function executar(programa, args) {
  return new Promise((resolve) => {
    execFile(programa, args, { windowsHide: true, timeout: TIMEOUT_MS, maxBuffer: 8 * 1024 * 1024 }, (erro, stdout) => {
      resolve({ erro, stdout: String(stdout ?? "") });
    });
  });
}

async function chocoDisponivel() {
  const { erro } = await executar("choco", ["--version"]);
  return !erro;
}

/** Confere o choco_id no repositório do Chocolatey (a busca exata devolve linhas "id|versão"). */
async function chocoBuscar(chocoId) {
  const args = ["search", chocoId, "--exact", "--limit-output"];
  for (let tentativa = 0; tentativa < 2; tentativa++) {
    const { erro, stdout } = await executar("choco", args);
    if (!erro) {
      const alvo = `${chocoId.toLowerCase()}|`;
      const achou = stdout.split(/\r?\n/).some((l) => l.trim().toLowerCase().startsWith(alvo));
      return achou ? { estado: "ok" } : { estado: "nao_encontrado" };
    }
  }
  return { estado: "erro", detalhe: "falha ao consultar o choco" };
}

async function verificar(wingetId) {
  let r = await wingetShow(wingetId);
  if (r.estado === "erro") r = await wingetShow(wingetId); // uma nova tentativa para falhas transitórias
  return r;
}

/** Executa `tarefa` para cada item com no máximo `limite` em paralelo, mantendo a ordem. */
async function emLotes(itens, limite, tarefa) {
  const resultados = new Array(itens.length);
  let proximo = 0;
  const trabalhadores = Array.from({ length: Math.min(limite, itens.length) }, async () => {
    while (proximo < itens.length) {
      const i = proximo++;
      resultados[i] = await tarefa(itens[i], i);
    }
  });
  await Promise.all(trabalhadores);
  return resultados;
}

async function main() {
  const args = argumentos();
  let alvos;
  let problemas = [];

  if (args.ids) {
    const invalidos = args.ids.filter((id) => !REGEX_ID.test(id));
    problemas = invalidos.map((id) => `id candidato fora do formato: ${id}`);
    alvos = args.ids.filter((id) => REGEX_ID.test(id)).map((id) => ({ categoria: "(candidato)", id, winget_id: id }));
  } else {
    const catalogo = JSON.parse(readFileSync(caminhoCatalogo, "utf8"));
    const estrutura = checarEstrutura(catalogo);
    alvos = estrutura.apps.filter((a) => a.winget_id);
    problemas = estrutura.problemas;
    console.log(`Catálogo: ${catalogo.categorias?.length ?? 0} categorias, ${estrutura.apps.length} apps.`);
  }

  const resultados = [];
  if (!args.soEstrutura) {
    console.log(`Consultando o winget (${alvos.length} ids, ${CONCORRENCIA} em paralelo)...`);
    let feitos = 0;
    const rs = await emLotes(alvos, CONCORRENCIA, async (alvo) => {
      const r = await verificar(alvo.winget_id);
      feitos++;
      if (feitos % 20 === 0) console.log(`  ${feitos}/${alvos.length}`);
      return { ...alvo, ...r };
    });
    resultados.push(...rs);
  }

  // Chocolatey: só para apps do catálogo com choco_id.
  const resultadosChoco = [];
  if (!args.soEstrutura && !args.ids && !args.semChoco) {
    if (await chocoDisponivel()) {
      const comChoco = alvos.filter((a) => a.choco_id);
      console.log(`Consultando o Chocolatey (${comChoco.length} ids)...`);
      const rs = await emLotes(comChoco, CONCORRENCIA, async (alvo) => ({ ...alvo, ...(await chocoBuscar(alvo.choco_id)) }));
      resultadosChoco.push(...rs);
    } else {
      console.log("AVISO: choco não encontrado; os choco_id não foram conferidos.");
    }
  }

  const ok = resultados.filter((r) => r.estado === "ok");
  const naoEncontrados = resultados.filter((r) => r.estado === "nao_encontrado");
  const erros = resultados.filter((r) => r.estado === "erro");

  const chocoRuins = resultadosChoco.filter((r) => r.estado !== "ok");

  console.log("\n=== Relatório ===");
  if (!args.soEstrutura) {
    console.log(`ok: ${ok.length} | não encontrados: ${naoEncontrados.length} | erros: ${erros.length}`);
    for (const r of naoEncontrados) console.log(`  NÃO ENCONTRADO  ${r.winget_id}  (${r.categoria} / ${r.id})`);
    for (const r of erros) console.log(`  ERRO            ${r.winget_id}  (${r.categoria} / ${r.id}): ${r.detalhe}`);
  }
  if (resultadosChoco.length > 0) {
    console.log(`choco_id conferidos: ${resultadosChoco.length - chocoRuins.length} ok, ${chocoRuins.length} com problema`);
    for (const r of chocoRuins) console.log(`  CHOCO ${r.estado === "erro" ? "ERRO" : "NÃO ENCONTRADO"}  ${r.choco_id}  (${r.categoria} / ${r.id})`);
  }
  if (problemas.length > 0) {
    console.log(`problemas de estrutura: ${problemas.length}`);
    for (const p of problemas) console.log(`  ESTRUTURA       ${p}`);
  } else {
    console.log("estrutura: sem problemas");
  }

  if (args.json) {
    writeFileSync(args.json, JSON.stringify({ resultados, resultadosChoco, problemas }, null, 2));
    console.log(`resultado gravado em ${args.json}`);
  }

  const falhas = naoEncontrados.length + erros.length + chocoRuins.length + problemas.length;
  console.log(falhas === 0 ? "\nTudo validado." : `\n${falhas} falha(s).`);
  process.exit(falhas === 0 ? 0 : 1);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
