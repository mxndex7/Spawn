import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import catalogoData from "./data/catalogo.json";
import type {
  AppEntry,
  Catalogo,
  InstallLogEvent,
  InstallProgressEvent,
} from "./types";
import { CategorySection } from "./components/CategorySection";
import { WingetMissingBanner } from "./components/WingetMissingBanner";
import { InstallProgressPanel } from "./components/InstallProgressPanel";
import { NotElevatedBanner } from "./components/NotElevatedBanner";

const catalogo = catalogoData as Catalogo;

type WingetStatus = "checking" | "ok" | { error: string };

function App() {
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [wingetStatus, setWingetStatus] = useState<WingetStatus>("checking");
  const [installing, setInstalling] = useState(false);
  const [progressItems, setProgressItems] = useState<InstallProgressEvent[]>([]);
  const [showPanel, setShowPanel] = useState(false);
  const [elevated, setElevated] = useState(true);

  const allApps = useMemo<AppEntry[]>(
    () => catalogo.categorias.flatMap((c) => c.apps),
    [],
  );
  const appsById = useMemo(() => new Map(allApps.map((a) => [a.id, a])), [allApps]);

  useEffect(() => {
    invoke<string>("check_winget")
      .then(() => setWingetStatus("ok"))
      .catch((err) => setWingetStatus({ error: String(err) }));
    invoke<boolean>("is_elevated")
      .then(setElevated)
      .catch(() => setElevated(true));
  }, []);

  const filteredCategorias = useMemo(() => {
    const term = search.trim().toLowerCase();
    if (!term) return catalogo.categorias;
    return catalogo.categorias
      .map((categoria) => ({
        ...categoria,
        apps: categoria.apps.filter((app) =>
          app.nome.toLowerCase().includes(term),
        ),
      }))
      .filter((categoria) => categoria.apps.length > 0);
  }, [search]);

  function toggleApp(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function startInstall() {
    const chosen = Array.from(selected)
      .map((id) => appsById.get(id))
      .filter((a): a is AppEntry => Boolean(a));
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
              onClick={startInstall}
              disabled={!wingetReady || selected.size === 0 || installing}
              className="whitespace-nowrap rounded-md bg-slate-900 px-4 py-1.5 text-sm font-medium text-white transition-colors hover:bg-slate-800 disabled:cursor-not-allowed disabled:bg-slate-300"
            >
              {installing ? "Instalando..." : "Instalar agora"}
            </button>
          </div>
        </div>
      </header>

      {typeof wingetStatus === "object" && (
        <WingetMissingBanner detail={wingetStatus.error} />
      )}
      {!elevated && <NotElevatedBanner />}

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
