import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import catalogoData from "./data/catalogo.json";
import type {
  AppEntry,
  Catalogo,
  Categoria,
  InstallLogEvent,
  InfoInicial,
  InstallProgressEvent,
  PerfilCarregado,
} from "./types";
import { CategorySection } from "./components/CategorySection";
import { WingetMissingBanner } from "./components/WingetMissingBanner";
import { InstallProgressPanel } from "./components/InstallProgressPanel";
import { NotElevatedBanner } from "./components/NotElevatedBanner";
import { Aviso, type AvisoInfo } from "./components/Aviso";

const catalogo = catalogoData as Catalogo;

type WingetStatus = "checking" | "ok" | { error: string };

const BOTAO_SECUNDARIO =
  "whitespace-nowrap rounded-md border border-slate-300 bg-white px-3 py-1 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50 disabled:cursor-not-allowed disabled:text-slate-300";

const FILTRO_PERFIL = [{ name: "Perfil Dex WinKit", extensions: ["json"] }];
const FILTRO_JSON = [{ name: "JSON", extensions: ["json"] }];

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
  // Apps de perfis que o catálogo não conhece (aparecem na seção "Personalizados").
  const [customApps, setCustomApps] = useState<AppEntry[]>([]);

  const allApps = useMemo<AppEntry[]>(
    () => [...catalogo.categorias.flatMap((c) => c.apps), ...customApps],
    [customApps],
  );
  const appsById = useMemo(() => new Map(allApps.map((a) => [a.id, a])), [allApps]);

  const categorias = useMemo<Categoria[]>(
    () =>
      customApps.length > 0
        ? [
            ...catalogo.categorias,
            { nome: "Personalizados", cor: "#64748b", apps: customApps },
          ]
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

  const filteredCategorias = useMemo(() => {
    const term = search.trim().toLowerCase();
    if (!term) return categorias;
    return categorias
      .map((categoria) => ({
        ...categoria,
        apps: categoria.apps.filter((app) =>
          app.nome.toLowerCase().includes(term),
        ),
      }))
      .filter((categoria) => categoria.apps.length > 0);
  }, [search, categorias]);

  function toggleApp(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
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
      const path = await save({
        title: "Salvar perfil",
        defaultPath: "perfil.dexkit.json",
        filters: FILTRO_PERFIL,
      });
      if (!path) return;
      await invoke("save_profile", { path, apps: escolhidos.map(paraPerfil) });
      setAviso({ tipo: "ok", texto: `Perfil salvo em ${path}` });
    } catch (err) {
      setAviso({ tipo: "erro", texto: `Não foi possível salvar o perfil: ${String(err)}` });
    }
  }

  async function loadProfile() {
    try {
      const path = await open({
        title: "Carregar perfil",
        multiple: false,
        directory: false,
        filters: FILTRO_PERFIL,
      });
      if (!path) return;
      const perfil = await invoke<PerfilCarregado>("load_profile", { path });
      aplicarPerfil(perfil);
    } catch (err) {
      setAviso({ tipo: "erro", texto: `Não foi possível carregar o perfil: ${String(err)}` });
    }
  }

  /** Marca os apps do perfil: ids do catálogo usam o catálogo, os demais viram "Personalizados". */
  function aplicarPerfil(perfil: PerfilCarregado) {
    const entradas = entradasDoPerfil(perfil);
    const novos = entradas
      .filter((_, i) => perfil.apps[i].customizado)
      .map((a) => ({ ...a, descricao: "Adicionado por um perfil" }));
    setCustomApps(novos);
    setSelected(new Set(perfil.apps.map((a) => a.id)));
    setAviso({
      tipo: "ok",
      texto: `Perfil "${perfil.nome}" carregado: ${perfil.apps.length} app(s) marcado(s).`,
    });
  }

  async function exportWinget() {
    const escolhidos = appsEscolhidos();
    if (escolhidos.length === 0) return;
    try {
      const path = await save({
        title: "Exportar para winget",
        defaultPath: "winget-import.json",
        filters: FILTRO_JSON,
      });
      if (!path) return;
      const total = await invoke<number>("export_winget", {
        path,
        wingetIds: escolhidos.map((a) => a.winget_id),
      });
      setAviso({
        tipo: "ok",
        texto: `${total} pacote(s) exportado(s) em ${path}\nPara instalar em outra máquina: winget import -i "${path}"`,
      });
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

  const wingetReady = wingetStatus === "ok";

  return (
    <div className="min-h-screen bg-slate-100">
      <header className="sticky top-0 z-10 border-b border-slate-200 bg-white/90 backdrop-blur">
        <div className="mx-auto flex max-w-5xl flex-col gap-3 px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h1 className="text-lg font-bold text-slate-900">Dex WinKit</h1>
            <p className="text-xs text-slate-500">
              Selecione os apps e instale tudo de uma vez, sempre na versão mais recente.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar aplicativo..."
              className="w-48 rounded-md border border-slate-300 px-3 py-1.5 text-sm outline-none focus:border-slate-500"
            />
            <span className="whitespace-nowrap text-sm text-slate-600">
              {selected.size} selecionado{selected.size === 1 ? "" : "s"}
            </span>
            <button
              onClick={() => startInstall()}
              disabled={!wingetReady || selected.size === 0 || installing}
              className="whitespace-nowrap rounded-md bg-slate-900 px-4 py-1.5 text-sm font-medium text-white transition-colors hover:bg-slate-800 disabled:cursor-not-allowed disabled:bg-slate-300"
            >
              {installing ? "Instalando..." : "Instalar agora"}
            </button>
          </div>
          <div className="flex flex-wrap items-center gap-2 sm:col-span-2">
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

      <main className="mx-auto max-w-5xl px-4 py-6">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredCategorias.map((categoria) => (
            <CategorySection
              key={categoria.nome}
              categoria={categoria}
              selected={selected}
              onToggle={toggleApp}
            />
          ))}
          {filteredCategorias.length === 0 && (
            <p className="col-span-full text-center text-sm text-slate-500">
              Nenhum aplicativo encontrado para "{search}".
            </p>
          )}
        </div>
      </main>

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
