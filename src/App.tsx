import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import catalogoData from "./data/catalogo.json";
import logoClaro from "./assets/spawn-logo-light.svg";
import logoEscuro from "./assets/spawn-logo-dark.svg";
import type {
  AppEntry,
  Catalogo,
  Categoria,
  Desfecho,
  ResumoDaExportacao,
  InstallLogEvent,
  InfoInicial,
  InstallProgressEvent,
  PerfilCarregado,
  ResultadoBusca,
} from "./types";
import { BuscaWinget, chaveDaBusca } from "./components/BuscaWinget";
import { CategorySection } from "./components/CategorySection";
import { WingetMissingBanner } from "./components/WingetMissingBanner";
import { InstallProgressPanel } from "./components/InstallProgressPanel";
import { NotElevatedBanner } from "./components/NotElevatedBanner";
import { Aviso, type AvisoInfo } from "./components/Aviso";
import { Desinstalador } from "./components/Desinstalador";
import { SeletorTema } from "./components/SeletorTema";

const catalogo = catalogoData as Catalogo;

type WingetStatus = "checking" | "ok" | { error: string };

const BOTAO_SECUNDARIO =
  "whitespace-nowrap rounded-md border border-borda-controle bg-painel px-3 py-1 text-xs font-medium text-texto transition-colors hover:bg-elevado disabled:cursor-not-allowed disabled:text-texto-desabilitado";

const SECAO_BUSCA = "Adicionados da busca";
/** Item do catálogo oferecido quando o BCU não acha o runtime (id confirmado no winget). */
const ID_RUNTIME_DO_BCU = "dotnetdesktop8";
const TOTAL_NO_CATALOGO = catalogo.categorias.reduce((n, c) => n + c.apps.length, 0);

/** Minúsculas e sem acentos, para a busca por nome/descrição não depender deles. */
function normalizar(texto: string): string {
  return texto.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/** Dados do app já combinados com o catálogo pelo backend. */
function entradasDoPerfil(perfil: PerfilCarregado): AppEntry[] {
  return perfil.apps.map((a) => ({
    id: a.id,
    nome: a.nome,
    winget_id: a.winget_id,
    choco_id: a.choco_id ?? undefined,
  }));
}

/** Formato de app que os comandos `save_profile` gravam no arquivo. */
function paraPerfil(app: AppEntry) {
  return {
    id: app.id,
    nome: app.nome,
    winget_id: app.winget_id,
    choco_id: app.choco_id ?? null,
  };
}

function App() {
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [wingetStatus, setWingetStatus] = useState<WingetStatus>("checking");
  const [installing, setInstalling] = useState(false);
  const [progressItems, setProgressItems] = useState<InstallProgressEvent[]>([]);
  const [showPanel, setShowPanel] = useState(false);
  const [elevated, setElevated] = useState(true);
  const [aviso, setAviso] = useState<AvisoInfo | null>(null);
  const [aba, setAba] = useState<"catalogo" | "busca">("catalogo");
  const [secao, setSecao] = useState<"instalar" | "desinstalar">("instalar");
  const [desinstalando, setDesinstalando] = useState(false);
  // Categorias expandidas (por nome); começam todas recolhidas.
  const [abertas, setAbertas] = useState<Set<string>>(new Set());
  // Apps que o catálogo não conhece: adicionados pela busca ou vindos de perfis.
  const [customApps, setCustomApps] = useState<AppEntry[]>([]);

  const allApps = useMemo<AppEntry[]>(
    () => [...catalogo.categorias.flatMap((c) => c.apps), ...customApps],
    [customApps],
  );
  const appsById = useMemo(() => new Map(allApps.map((a) => [a.id, a])), [allApps]);
  const catalogoPorWinget = useMemo(
    () =>
      new Map(
        catalogo.categorias.flatMap((c) => c.apps).map((a) => [a.winget_id.toLowerCase(), a]),
      ),
    [],
  );

  const categorias = useMemo<Categoria[]>(
    () =>
      customApps.length > 0
        ? [{ nome: SECAO_BUSCA, cor: "#64748b", apps: customApps }, ...catalogo.categorias]
        : catalogo.categorias,
    [customApps],
  );

  useEffect(() => {
    invoke<string>("check_winget")
      .then(() => setWingetStatus("ok"))
      .catch((err) => setWingetStatus({ error: String(err) }));
    invoke<boolean>("is_elevated")
      .then(setElevated)
      .catch(() => setElevated(true));
  }, []);

  // Linha de comando: marca o perfil de --perfil e, com --auto, começa a instalar.
  const inicializado = useRef(false);
  useEffect(() => {
    if (inicializado.current) return;
    inicializado.current = true;
    invoke<InfoInicial>("get_startup")
      .then((info) => {
        if (!info.perfil) return;
        aplicarPerfil(info.perfil);
        if (info.auto) void startInstall(entradasDoPerfil(info.perfil), true);
      })
      .catch((err) =>
        setAviso({ tipo: "erro", texto: `Falha ao ler a linha de comando: ${String(err)}` }),
      );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const termoBusca = normalizar(search.trim());
  const filteredCategorias = useMemo(() => {
    if (!termoBusca) return categorias;
    return categorias
      .map((categoria) => ({
        ...categoria,
        apps: categoria.apps.filter(
          (app) =>
            normalizar(app.nome).includes(termoBusca) ||
            normalizar(app.descricao ?? "").includes(termoBusca),
        ),
      }))
      .filter((categoria) => categoria.apps.length > 0);
  }, [termoBusca, categorias]);

  function toggleApp(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function marcarTodos(apps: AppEntry[], marcar: boolean) {
    setSelected((prev) => {
      const next = new Set(prev);
      for (const app of apps) {
        if (marcar) next.add(app.id);
        else next.delete(app.id);
      }
      return next;
    });
  }

  function alternarCategoria(nome: string) {
    setAbertas((prev) => {
      const next = new Set(prev);
      if (next.has(nome)) next.delete(nome);
      else next.add(nome);
      return next;
    });
  }

  function abrirCategoria(nome: string) {
    setAbertas((prev) => new Set(prev).add(nome));
  }

  /** Adiciona um resultado da busca como app customizado (chave `winget:<id>`) e o marca. */
  function adicionarDaBusca(r: ResultadoBusca) {
    const chave = chaveDaBusca(r.id);
    setCustomApps((prev) =>
      prev.some((a) => a.id === chave)
        ? prev
        : [...prev, { id: chave, nome: r.nome, descricao: r.id, winget_id: r.id }],
    );
    setSelected((prev) => new Set(prev).add(chave));
    abrirCategoria(SECAO_BUSCA);
  }

  /** O resultado já existe no catálogo: só marca a entrada do catálogo. */
  function marcarDoCatalogo(app: AppEntry) {
    setSelected((prev) => new Set(prev).add(app.id));
    const categoria = catalogo.categorias.find((c) => c.apps.some((a) => a.id === app.id));
    if (categoria) abrirCategoria(categoria.nome);
  }

  function removerCustom(id: string) {
    setCustomApps((prev) => prev.filter((a) => a.id !== id));
    setSelected((prev) => {
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
  }

  /** Apps marcados, na ordem em que foram marcados (é a ordem de instalação). */
  function appsEscolhidos(): AppEntry[] {
    return Array.from(selected)
      .map((id) => appsById.get(id))
      .filter((a): a is AppEntry => Boolean(a));
  }

  async function saveProfile() {
    const escolhidos = appsEscolhidos();
    if (escolhidos.length === 0) return;
    try {
      // O diálogo de salvar é aberto pelo backend; o frontend nunca informa caminho.
      const r = await invoke<Desfecho<string>>("save_profile", { apps: escolhidos.map(paraPerfil) });
      if (r.estado === "concluido") {
        setAviso({ tipo: "ok", texto: `Perfil salvo em ${r.valor}` });
      }
    } catch (err) {
      setAviso({ tipo: "erro", texto: `Não foi possível salvar o perfil: ${String(err)}` });
    }
  }

  async function loadProfile() {
    try {
      const r = await invoke<Desfecho<PerfilCarregado>>("load_profile");
      if (r.estado === "concluido") aplicarPerfil(r.valor);
    } catch (err) {
      setAviso({ tipo: "erro", texto: `Não foi possível carregar o perfil: ${String(err)}` });
    }
  }

  /** Marca os apps do perfil: ids do catálogo usam o catálogo, os demais entram em "Adicionados da busca". */
  function aplicarPerfil(perfil: PerfilCarregado) {
    const entradas = entradasDoPerfil(perfil);
    const novos = entradas
      .filter((_, i) => perfil.apps[i].customizado)
      .map((a) => ({ ...a, descricao: a.winget_id }));
    setCustomApps(novos);
    setSelected(new Set(perfil.apps.map((a) => a.id)));
    // Abre as categorias que têm apps marcados pelo perfil.
    const ids = new Set(perfil.apps.map((a) => a.id));
    setAbertas(
      new Set([
        ...(novos.length > 0 ? [SECAO_BUSCA] : []),
        ...catalogo.categorias.filter((c) => c.apps.some((a) => ids.has(a.id))).map((c) => c.nome),
      ]),
    );
    setAviso({
      tipo: "ok",
      texto: `Perfil "${perfil.nome}" carregado: ${perfil.apps.length} app(s) marcado(s).`,
    });
  }

  async function exportWinget() {
    const escolhidos = appsEscolhidos();
    if (escolhidos.length === 0) return;
    try {
      const r = await invoke<Desfecho<ResumoDaExportacao>>("export_winget", {
        wingetIds: escolhidos.map((a) => a.winget_id),
      });
      if (r.estado === "concluido") {
        const { total, caminho } = r.valor;
        setAviso({
          tipo: "ok",
          texto: `${total} pacote(s) exportado(s) em ${caminho}\nPara instalar em outra máquina: winget import -i "${caminho}"`,
        });
      }
    } catch (err) {
      setAviso({ tipo: "erro", texto: `Não foi possível exportar: ${String(err)}` });
    }
  }

  async function startInstall(lista?: AppEntry[], auto = false) {
    const chosen = lista ?? appsEscolhidos();
    if (chosen.length === 0) return;

    const initial: InstallProgressEvent[] = chosen.map((app, index) => ({
      id: app.id,
      name: app.nome,
      status: "installing",
      index,
      total: chosen.length,
    }));
    setProgressItems(initial);
    setShowPanel(true);
    setInstalling(true);

    const unlistenProgress = await listen<InstallProgressEvent>(
      "install-progress",
      (event) => {
        setProgressItems((prev) =>
          prev.map((item) =>
            // Cada evento de progresso reinicia a linha de log (pode ter trocado de motor).
            item.id === event.payload.id
              ? { ...item, ...event.payload, log: undefined }
              : item,
          ),
        );
      },
    );
    const unlistenLog = await listen<InstallLogEvent>("install-log", (event) => {
      setProgressItems((prev) =>
        prev.map((item) =>
          item.id === event.payload.id &&
          item.status === "installing"
            ? { ...item, log: event.payload.line }
            : item,
        ),
      );
    });

    try {
      await invoke("install_apps", {
        apps: chosen.map((app) => ({
          id: app.id,
          name: app.nome,
          winget_id: app.winget_id,
          choco_id: app.choco_id ?? null,
        })),
        modoAuto: auto,
      });
    } catch (err) {
      console.error("Falha ao instalar aplicativos", err);
    } finally {
      setInstalling(false);
      unlistenProgress();
      unlistenLog();
    }
  }

  /** Vindo do desinstalador: marca o .NET 8 Desktop Runtime e volta para a aba Instalar. */
  function prepararInstalacaoDoRuntime() {
    const categoria = catalogo.categorias.find((c) => c.apps.some((a) => a.id === ID_RUNTIME_DO_BCU));
    setSelected((prev) => new Set(prev).add(ID_RUNTIME_DO_BCU));
    if (categoria) abrirCategoria(categoria.nome);
    setAba("catalogo");
    setSecao("instalar");
    setAviso({
      tipo: "ok",
      texto: "O .NET 8 Desktop Runtime foi marcado. Clique em \"Instalar agora\" e depois volte à aba Desinstalar.",
    });
  }

  const wingetReady = wingetStatus === "ok";
  // Não troca de seção no meio de uma instalação/desinstalação.
  const trocaBloqueada = installing || desinstalando;

  return (
    <div className="min-h-screen bg-canvas">
      <header className="sticky top-0 z-10 border-b border-borda bg-painel/90 backdrop-blur">
        <div className="mx-auto flex max-w-5xl flex-col gap-3 px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h1 className="sr-only">Spawn</h1>
            {/* Uma logo por tema (o guia da marca proíbe a clara sobre fundo escuro). A oculta
                fica com display:none e sai da árvore de acessibilidade. */}
            <img src={logoClaro} alt="Spawn" className="h-8 w-auto dark:hidden" />
            <img src={logoEscuro} alt="Spawn" className="hidden h-8 w-auto dark:block" />
            <p className="text-xs text-suave">
              {secao === "instalar"
                ? "Selecione os apps e instale tudo de uma vez, sempre na versão mais recente."
                : "Desinstale pelo Bulk Crap Uninstaller, com revisão dos restos e ponto de restauração."}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <nav role="tablist" className="flex gap-1 rounded-lg bg-sutil p-1">
              {(
                [
                  ["instalar", "Instalar"],
                  ["desinstalar", "Desinstalar"],
                ] as const
              ).map(([id, rotulo]) => {
                const semAdmin = id === "desinstalar" && !elevated;
                return (
                  <button
                    key={id}
                    role="tab"
                    aria-selected={secao === id}
                    disabled={semAdmin || (trocaBloqueada && secao !== id)}
                    title={semAdmin ? "Requer o app rodando como administrador" : undefined}
                    onClick={() => setSecao(id)}
                    className={`rounded-md px-4 py-1 text-sm font-medium transition-colors disabled:cursor-not-allowed disabled:text-texto-desabilitado ${
                      secao === id ? "bg-painel text-texto shadow-sm" : "text-suave hover:text-texto"
                    }`}
                  >
                    {rotulo}
                  </button>
                );
              })}
            </nav>
            <SeletorTema />
          </div>
          <div className={`flex flex-wrap items-center gap-2 ${secao === "instalar" ? "" : "invisible"}`}>
            <button onClick={saveProfile} disabled={selected.size === 0 || installing} className={BOTAO_SECUNDARIO}>
              Salvar perfil
            </button>
            <button onClick={loadProfile} disabled={installing} className={BOTAO_SECUNDARIO}>
              Carregar perfil
            </button>
            <button onClick={exportWinget} disabled={selected.size === 0 || installing} className={BOTAO_SECUNDARIO}>
              Exportar para winget (.json)
            </button>
          </div>
        </div>
      </header>

      {typeof wingetStatus === "object" && (
        <WingetMissingBanner detail={wingetStatus.error} />
      )}
      {!elevated && <NotElevatedBanner />}
      {aviso && <Aviso aviso={aviso} onClose={() => setAviso(null)} />}

      <main className="mx-auto max-w-5xl px-4 pb-28 pt-4">
        {secao === "desinstalar" && elevated ? (
          <Desinstalador
            onInstalarRuntime={prepararInstalacaoDoRuntime}
            onOcupadoChange={setDesinstalando}
          />
        ) : (
          <>
            <div role="tablist" className="mb-4 flex gap-1 border-b border-borda">
              {(
                [
                  ["catalogo", `Catálogo (${TOTAL_NO_CATALOGO})`],
                  ["busca", "Buscar no winget"],
                ] as const
              ).map(([id, rotulo]) => (
                <button
                  key={id}
                  role="tab"
                  aria-selected={aba === id}
                  onClick={() => setAba(id)}
                  className={`-mb-px border-b-2 px-4 py-2 text-sm font-medium transition-colors ${
                    aba === id
                      ? "border-acento-texto text-acento-texto"
                      : "border-transparent text-suave hover:text-texto"
                  }`}
                >
                  {rotulo}
                </button>
              ))}
            </div>

            {aba === "busca" ? (
              <BuscaWinget
                selected={selected}
                catalogoPorWinget={catalogoPorWinget}
                onAdicionar={adicionarDaBusca}
                onMarcarCatalogo={marcarDoCatalogo}
              />
            ) : (
              <>
                <div className="mb-4 flex flex-wrap items-center gap-2">
                  <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Filtrar por nome ou descrição..."
                    className="w-64 max-w-full rounded-md border border-borda-controle bg-painel px-3 py-1.5 text-sm outline-none focus:border-acento-texto"
                  />
                  <button
                    onClick={() => setAbertas(new Set(categorias.map((c) => c.nome)))}
                    className={BOTAO_SECUNDARIO}
                  >
                    Expandir tudo
                  </button>
                  <button onClick={() => setAbertas(new Set())} className={BOTAO_SECUNDARIO}>
                    Recolher tudo
                  </button>
                </div>
                <div className="grid grid-cols-1 items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
                  {filteredCategorias.map((categoria) => (
                    <CategorySection
                      key={categoria.nome}
                      categoria={categoria}
                      selected={selected}
                      // Com um filtro ativo, as categorias com resultados abrem sozinhas.
                      aberta={termoBusca !== "" || abertas.has(categoria.nome)}
                      onAlternar={alternarCategoria}
                      onToggle={toggleApp}
                      onMarcarTodos={marcarTodos}
                      onRemove={categoria.nome === SECAO_BUSCA ? removerCustom : undefined}
                    />
                  ))}
                  {filteredCategorias.length === 0 && (
                    <p className="col-span-full text-center text-sm text-suave">
                      Nenhum aplicativo encontrado para "{search}".
                    </p>
                  )}
                </div>
              </>
            )}
          </>
        )}
      </main>

      {secao === "instalar" && (
        <div className="fixed inset-x-0 bottom-0 z-10 border-t border-borda bg-painel/95 backdrop-blur">
          <div className="mx-auto flex max-w-5xl items-center justify-between gap-3 px-4 py-3">
            <span className="text-sm font-medium text-texto">
              {selected.size} app{selected.size === 1 ? "" : "s"} selecionado
              {selected.size === 1 ? "" : "s"}
            </span>
            <div className="flex items-center gap-2">
              <button
                onClick={() => setSelected(new Set())}
                disabled={selected.size === 0 || installing}
                className={BOTAO_SECUNDARIO}
              >
                Limpar seleção
              </button>
              <button
                onClick={() => startInstall()}
                disabled={!wingetReady || selected.size === 0 || installing}
                className="whitespace-nowrap rounded-md bg-acento px-4 py-1.5 text-sm font-medium text-sobre-solido transition-colors hover:bg-acento-hover disabled:cursor-not-allowed disabled:bg-desabilitado disabled:text-texto-desabilitado"
              >
                {installing ? "Instalando..." : "Instalar agora"}
              </button>
            </div>
          </div>
        </div>
      )}

      {showPanel && (
        <InstallProgressPanel
          items={progressItems}
          total={progressItems.length}
          finished={!installing}
          onClose={() => setShowPanel(false)}
        />
      )}
    </div>
  );
}

export default App;
