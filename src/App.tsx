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
import { BarraLateral } from "./components/BarraLateral";
import { ListaCatalogo } from "./components/ListaCatalogo";
import { Fila } from "./components/Fila";
import { WingetMissingBanner } from "./components/WingetMissingBanner";
import { NotElevatedBanner } from "./components/NotElevatedBanner";
import { Aviso, type AvisoInfo } from "./components/Aviso";
import { Desinstalador } from "./components/Desinstalador";
import { SeletorTema } from "./components/SeletorTema";

const catalogo = catalogoData as Catalogo;

type WingetStatus = "checking" | "ok" | { error: string };

const SECAO_BUSCA = "Adicionados da busca";
/** Valor do `<select>` de categorias (telas estreitas) que abre a busca no winget. */
const OPCAO_BUSCA = "__busca__";
/** Item do catálogo oferecido quando o BCU não acha o runtime (id confirmado no winget). */
const ID_RUNTIME_DO_BCU = "dotnetdesktop8";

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
  // Categoria visível na lista (destacada na lateral); null = a primeira.
  const [ativa, setAtiva] = useState<string | null>(null);
  const listaRef = useRef<HTMLDivElement>(null);
  const secoes = useRef(new Map<string, HTMLElement>());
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
        ? // `cor` não é mais usada na UI; fica vazia nesta seção sintética.
          [{ nome: SECAO_BUSCA, cor: "", apps: customApps }, ...catalogo.categorias]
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

  // Filtro novo: volta ao topo da lista.
  useEffect(() => {
    if (listaRef.current) listaRef.current.scrollTop = 0;
    setAtiva(null);
  }, [termoBusca]);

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

  /** Rola a lista até a categoria (sai da busca, se for o caso). */
  function irPara(nome: string) {
    setAba("catalogo");
    // Espera o commit: vindo da busca (ou de outra seção) a lista ainda não está montada.
    requestAnimationFrame(() => {
      const el = secoes.current.get(nome);
      const lista = listaRef.current;
      if (el && lista) lista.scrollTo({ top: el.offsetTop });
      setAtiva(nome);
    });
  }

  /** Categoria visível: a última cujo topo já passou do topo da lista. */
  function aoRolar() {
    const lista = listaRef.current;
    if (!lista) return;
    const topo = lista.scrollTop + 8;
    let atual: string | null = null;
    for (const c of filteredCategorias) {
      const el = secoes.current.get(c.nome);
      if (el && el.offsetTop <= topo) atual = c.nome;
    }
    setAtiva(atual);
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
  }

  /** O resultado já existe no catálogo: só marca a entrada do catálogo. */
  function marcarDoCatalogo(app: AppEntry) {
    setSelected((prev) => new Set(prev).add(app.id));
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
    setAviso({
      tipo: "ok",
      texto: `Perfil "${perfil.nome}" carregado: ${perfil.apps.length} app(s) na fila.`,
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

  /** Vindo do desinstalador: põe o .NET 8 Desktop Runtime na fila e volta para a aba Instalar. */
  function prepararInstalacaoDoRuntime() {
    const categoria = catalogo.categorias.find((c) => c.apps.some((a) => a.id === ID_RUNTIME_DO_BCU));
    setSelected((prev) => new Set(prev).add(ID_RUNTIME_DO_BCU));
    setSecao("instalar");
    if (categoria) irPara(categoria.nome);
    setAviso({
      tipo: "ok",
      texto: "O .NET 8 Desktop Runtime entrou na fila. Instale e depois volte à aba Desinstalar.",
    });
  }

  const wingetReady = wingetStatus === "ok";
  // Não troca de seção no meio de uma instalação/desinstalação.
  const trocaBloqueada = installing || desinstalando;

  const escolhidos = appsEscolhidos();
  const posicoes = new Map(escolhidos.map((a, i) => [a.id, i + 1]));
  const marcadosPorCategoria = new Map(
    categorias.map((c) => [c.nome, c.apps.filter((a) => selected.has(a.id)).length]),
  );
  const categoriaAtiva = ativa ?? filteredCategorias[0]?.nome ?? null;

  function aoFiltrar(texto: string) {
    setSearch(texto);
    setAba("catalogo");
  }

  return (
    <div className="flex h-screen flex-col bg-canvas text-texto">
      <header className="flex h-12 shrink-0 items-center gap-8 border-b border-borda bg-painel px-4">
        <h1 className="sr-only">Spawn</h1>
        {/* Uma logo por tema (o guia da marca proíbe a clara sobre fundo escuro). A oculta
            fica com display:none e sai da árvore de acessibilidade. */}
        <img src={logoClaro} alt="Spawn" className="h-6 w-auto dark:hidden" />
        <img src={logoEscuro} alt="Spawn" className="hidden h-6 w-auto dark:block" />
        <nav role="tablist" aria-label="Seção" className="flex h-full gap-6">
          {(
            [
              ["instalar", "Instalar"],
              ["desinstalar", "Desinstalar"],
            ] as const
          ).map(([id, rotulo]) => {
            const semAdmin = id === "desinstalar" && !elevated;
            const atual = secao === id;
            return (
              <button
                key={id}
                role="tab"
                aria-selected={atual}
                disabled={semAdmin || (trocaBloqueada && !atual)}
                title={semAdmin ? "Requer o app rodando como administrador" : undefined}
                onClick={() => setSecao(id)}
                className={`-mb-px border-b-2 text-sm font-medium disabled:cursor-not-allowed disabled:text-texto-desabilitado ${
                  atual ? "border-acento-borda text-texto" : "border-transparent text-suave hover:text-texto"
                }`}
              >
                {rotulo}
              </button>
            );
          })}
        </nav>
        <div className="ml-auto">
          <SeletorTema />
        </div>
      </header>

      {typeof wingetStatus === "object" && <WingetMissingBanner detail={wingetStatus.error} />}
      {!elevated && <NotElevatedBanner />}
      {aviso && <Aviso aviso={aviso} onClose={() => setAviso(null)} />}

      {secao === "desinstalar" && elevated ? (
        <main className="flex min-h-0 flex-1 flex-col bg-painel">
          <Desinstalador onInstalarRuntime={prepararInstalacaoDoRuntime} onOcupadoChange={setDesinstalando} />
        </main>
      ) : (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_288px] min-[900px]:grid-cols-[232px_minmax(0,1fr)_288px]">
          <div
            className={`hidden min-h-0 border-r border-borda bg-canvas min-[900px]:block ${
              installing ? "pointer-events-none opacity-60" : ""
            }`}
          >
            <BarraLateral
              categorias={categorias}
              marcadosPorCategoria={marcadosPorCategoria}
              ativa={categoriaAtiva}
              modo={aba}
              filtro={search}
              onFiltro={aoFiltrar}
              onIr={irPara}
              onBusca={() => setAba("busca")}
            />
          </div>
          <div
            inert={installing || undefined}
            className={`flex min-h-0 flex-col bg-painel ${installing ? "opacity-60" : ""}`}
          >
            {/* Telas estreitas (< 900 px): a lateral some e filtro + categoria vêm para cá. */}
            <div className="flex shrink-0 gap-2 border-b border-borda bg-canvas p-2 min-[900px]:hidden">
              <input
                type="search"
                value={search}
                onChange={(e) => aoFiltrar(e.target.value)}
                placeholder="Filtrar o catálogo"
                aria-label="Filtrar o catálogo por nome ou descrição"
                className="min-w-0 flex-1 rounded-controle border border-borda-controle bg-painel px-2.5 py-1.5 text-[13px] text-texto outline-none focus:border-acento-borda"
              />
              <select
                value={aba === "busca" ? OPCAO_BUSCA : (categoriaAtiva ?? "")}
                onChange={(e) => {
                  if (e.target.value === OPCAO_BUSCA) setAba("busca");
                  else irPara(e.target.value);
                }}
                aria-label="Ir para a categoria"
                className="min-w-0 flex-1 rounded-controle border border-borda-controle bg-painel px-2 py-1.5 text-[13px] text-texto"
              >
                {categorias.map((c) => {
                  const marcados = marcadosPorCategoria.get(c.nome) ?? 0;
                  return (
                    <option key={c.nome} value={c.nome}>
                      {marcados > 0 ? `${c.nome} (${marcados})` : c.nome}
                    </option>
                  );
                })}
                <option value={OPCAO_BUSCA}>Buscar no winget</option>
              </select>
            </div>
            <main ref={listaRef} onScroll={aoRolar} className="relative min-h-0 flex-1 overflow-y-auto">
              {aba === "busca" ? (
                <BuscaWinget
                  selected={selected}
                  catalogoPorWinget={catalogoPorWinget}
                  onAdicionar={adicionarDaBusca}
                  onMarcarCatalogo={marcarDoCatalogo}
                />
              ) : filteredCategorias.length === 0 ? (
                <p className="p-8 text-center text-[13px] text-suave">
                  Nenhum app do catálogo corresponde a "{search.trim()}".
                </p>
              ) : (
                <ListaCatalogo
                  categorias={filteredCategorias}
                  posicoes={posicoes}
                  onToggle={toggleApp}
                  onMarcarTodos={marcarTodos}
                  removivel={(nome) => nome === SECAO_BUSCA}
                  onRemove={removerCustom}
                  registrar={(nome, el) => {
                    if (el) secoes.current.set(nome, el);
                    else secoes.current.delete(nome);
                  }}
                />
              )}
            </main>
          </div>
          <div className="min-h-0 border-l border-borda bg-canvas">
            <Fila
              escolhidos={escolhidos}
              progresso={showPanel ? progressItems : null}
              instalando={installing}
              podeInstalar={wingetReady && !installing}
              onRemover={toggleApp}
              onLimpar={() => setSelected(new Set())}
              onInstalar={() => startInstall()}
              onFecharProgresso={() => setShowPanel(false)}
              onSalvar={saveProfile}
              onCarregar={loadProfile}
              onExportar={exportWinget}
            />
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
