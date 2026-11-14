import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppInstalado,
  EtapaDesinstalacao,
  LinhaDesinstalacao,
  ModoDesinstalacao,
  ProgressoDesinstalacao,
  RespostaExecucao,
  RespostaPreparo,
  ResultadoDesinstalacao,
} from "../types";
import { ConfirmarDesinstalacao } from "./ConfirmarDesinstalacao";
import { ConfirmarForcar } from "./ConfirmarForcar";
import { PainelDesinstalacao, type FaseDesinstalacao } from "./PainelDesinstalacao";

type Ordem = "nome" | "tamanho" | "publisher";

const BOTAO_SECUNDARIO =
  "whitespace-nowrap rounded-md border border-borda-controle bg-painel px-3 py-1 text-xs font-medium text-texto transition-colors hover:bg-elevado disabled:cursor-not-allowed disabled:text-texto-desabilitado";

function normalizar(texto: string): string {
  return texto.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

function formatarTamanho(kb: number | null): string {
  if (kb === null) return "";
  if (kb >= 1024 * 1024) return `${(kb / 1024 / 1024).toFixed(1)} GB`;
  if (kb >= 1024) return `${(kb / 1024).toFixed(0)} MB`;
  return `${kb} KB`;
}

interface Props {
  /** Falta o .NET 8 Desktop Runtime: leva à aba Instalar com o item marcado. */
  onInstalarRuntime: () => void;
  onOcupadoChange: (ocupado: boolean) => void;
}

export function Desinstalador({ onInstalarRuntime, onOcupadoChange }: Props) {
  const [apps, setApps] = useState<AppInstalado[] | null>(null);
  const [erroLista, setErroLista] = useState<string | null>(null);
  const [busca, setBusca] = useState("");
  const [ordem, setOrdem] = useState<Ordem>("nome");
  const [selecionados, setSelecionados] = useState<Set<string>>(new Set());
  const [forcados, setForcados] = useState<Set<string>>(new Set());
  const [paraForcar, setParaForcar] = useState<AppInstalado | null>(null);
  const [confirmando, setConfirmando] = useState(false);
  const [fluxo, setFluxo] = useState<FaseDesinstalacao | null>(null);
  const [etapas, setEtapas] = useState<EtapaDesinstalacao[]>([]);
  const [parciais, setParciais] = useState<ResultadoDesinstalacao[]>([]);
  const [ultimaLinha, setUltimaLinha] = useState<string | null>(null);

  const ocupado = fluxo?.fase === "preparando" || fluxo?.fase === "executando";
  useEffect(() => onOcupadoChange(ocupado), [ocupado, onOcupadoChange]);

  async function carregar() {
    setErroLista(null);
    try {
      const lista = await invoke<AppInstalado[]>("list_installed_apps");
      setApps(lista);
      // Tira da seleção o que não existe mais.
      const ids = new Set(lista.map((a) => a.id));
      setSelecionados((prev) => new Set([...prev].filter((id) => ids.has(id))));
      setForcados((prev) => new Set([...prev].filter((id) => ids.has(id))));
    } catch (err) {
      setErroLista(String(err));
    }
  }

  useEffect(() => {
    void carregar();
    // Etapas e resultados chegam por eventos enquanto os comandos rodam.
    const desligar = [
      listen<EtapaDesinstalacao>("uninstall-step", (e) =>
        setEtapas((prev) => {
          const resto = prev.filter((x) => x.etapa !== e.payload.etapa);
          return [...resto, e.payload];
        }),
      ),
      listen<LinhaDesinstalacao>("uninstall-log", (e) => setUltimaLinha(e.payload.line)),
      listen<ProgressoDesinstalacao>("uninstall-progress", (e) =>
        setParciais((prev) => [
          ...prev.filter((r) => r.id !== e.payload.id),
          { id: e.payload.id, nome: e.payload.name, removido: e.payload.status === "removed" },
        ]),
      ),
    ];
    return () => {
      for (const d of desligar) void d.then((f) => f());
    };
  }, []);

  const visiveis = useMemo(() => {
    if (!apps) return [];
    const termo = normalizar(busca.trim());
    const filtrados = termo
      ? apps.filter(
          (a) => normalizar(a.nome).includes(termo) || normalizar(a.publisher ?? "").includes(termo),
        )
      : apps;
    const ordenados = [...filtrados];
    if (ordem === "tamanho") ordenados.sort((a, b) => (b.tamanho_kb ?? -1) - (a.tamanho_kb ?? -1));
    else if (ordem === "publisher")
      // Sem publisher vai para o fim.
      ordenados.sort((a, b) =>
        a.publisher && b.publisher
          ? a.publisher.localeCompare(b.publisher, "pt-BR")
          : Number(!a.publisher) - Number(!b.publisher),
      );
    else ordenados.sort((a, b) => a.nome.localeCompare(b.nome, "pt-BR"));
    return ordenados;
  }, [apps, busca, ordem]);

  const escolhidos = useMemo(
    () => (apps ?? []).filter((a) => selecionados.has(a.id)),
    [apps, selecionados],
  );

  function alternar(app: AppInstalado) {
    if (app.protegido && !forcados.has(app.id)) return;
    setSelecionados((prev) => {
      const next = new Set(prev);
      if (next.has(app.id)) next.delete(app.id);
      else next.add(app.id);
      return next;
    });
  }

  function desfazerForcar(id: string) {
    setForcados((prev) => {
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
    setSelecionados((prev) => {
      const next = new Set(prev);
      next.delete(id);
      return next;
    });
  }

  async function iniciar(criarPonto: boolean, modo: ModoDesinstalacao, dryRun: boolean) {
    setConfirmando(false);
    setEtapas([]);
    setParciais([]);
    setUltimaLinha(null);
    setFluxo({ fase: "preparando" });
    try {
      const r = await invoke<RespostaPreparo>("prepare_uninstall", {
        ids: escolhidos.map((a) => a.id),
        forcar: escolhidos.filter((a) => forcados.has(a.id)).map((a) => a.id),
        criarPonto,
        modo,
        dryRun,
      });
      if (r.estado === "runtime_ausente") {
        setFluxo({ fase: "runtime_ausente", mensagem: r.mensagem, log: r.log });
      } else if (dryRun) {
        setFluxo({ fase: "simulado", preparo: r.preparo });
      } else {
        await executar(criarPonto, modo);
      }
    } catch (err) {
      setFluxo({ fase: "erro", erro: String(err) });
    }
  }

  async function executar(criarPonto: boolean, modo: ModoDesinstalacao) {
    setFluxo({ fase: "executando", modo });
    try {
      const r = await invoke<RespostaExecucao>("run_uninstall", { criarPonto });
      if (r.estado === "ponto_nao_criado") {
        setFluxo({ fase: "ponto_nao_criado", motivo: r.motivo, modo });
      } else {
        setFluxo({ fase: "concluido", resultados: r.resultados, log: r.log });
        void carregar();
      }
    } catch (err) {
      setFluxo({ fase: "erro", erro: String(err) });
    }
  }

  async function verificar() {
    try {
      const resultados = await invoke<ResultadoDesinstalacao[]>("verify_uninstall");
      setParciais(resultados);
      setFluxo((f) => (f?.fase === "concluido" ? { ...f, resultados } : f));
      void carregar();
    } catch (err) {
      setFluxo((f) => (f?.fase === "executando" ? f : { fase: "erro", erro: String(err) }));
    }
  }

  function fecharPainel() {
    // Depois de uma simulação a seleção fica, para desinstalar de verdade em seguida.
    if (fluxo?.fase === "concluido") {
      setSelecionados(new Set());
      setForcados(new Set());
    }
    setFluxo(null);
  }

  return (
    <>
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <input
          type="text"
          value={busca}
          onChange={(e) => setBusca(e.target.value)}
          placeholder="Filtrar por nome ou publisher..."
          className="w-64 max-w-full rounded-md border border-borda-controle bg-painel px-3 py-1.5 text-sm outline-none focus:border-acento-texto"
        />
        <label className="flex items-center gap-1 text-xs text-suave">
          Ordenar por
          <select
            value={ordem}
            onChange={(e) => setOrdem(e.target.value as Ordem)}
            className="rounded-md border border-borda-controle bg-painel px-2 py-1 text-xs"
          >
            <option value="nome">nome</option>
            <option value="tamanho">tamanho</option>
            <option value="publisher">publisher</option>
          </select>
        </label>
        <button onClick={() => void carregar()} disabled={ocupado} className={BOTAO_SECUNDARIO}>
          Atualizar lista
        </button>
        {apps && (
          <span className="text-xs text-suave">
            {visiveis.length} de {apps.length} app(s)
          </span>
        )}
      </div>

      {erroLista && (
        <p className="mb-3 rounded-md border border-erro-borda bg-erro-fundo px-3 py-2 text-sm text-erro-texto">
          Não foi possível ler os apps instalados: {erroLista}
        </p>
      )}
      {!apps && !erroLista && <p className="text-sm text-suave">Lendo o registro...</p>}

      <ul className="divide-y divide-divisor rounded-lg border border-borda bg-painel">
        {visiveis.map((app) => {
          const travado = Boolean(app.protegido) && !forcados.has(app.id);
          return (
            <li key={app.id} className="flex items-center gap-3 px-3 py-2">
              <input
                type="checkbox"
                checked={selecionados.has(app.id)}
                disabled={travado || ocupado}
                onChange={() => alternar(app)}
                aria-label={`Selecionar ${app.nome}`}
                className="h-4 w-4 shrink-0 accent-acento disabled:opacity-40"
              />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-sm font-medium text-texto" title={app.caminho_registro}>
                  {app.nome}
                  {app.versao && <span className="font-normal text-suave"> {app.versao}</span>}
                </span>
                <span className="block truncate text-xs text-suave">
                  {app.publisher ?? "publisher desconhecido"}
                  {" · "}
                  {app.escopo === "usuario" ? "só este usuário" : "todos os usuários"}
                  {app.arquitetura && ` · ${app.arquitetura}`}
                  {app.duplicatas.length > 0 && ` · também em ${app.duplicatas.join(", ")}`}
                </span>
              </span>
              <span className="w-16 shrink-0 text-right text-xs text-suave">
                {formatarTamanho(app.tamanho_kb)}
              </span>
              {app.protegido && (
                <span className="flex shrink-0 items-center gap-1">
                  <span
                    title={app.protegido}
                    className="rounded bg-aviso-fundo-forte px-1.5 py-0.5 text-xs font-medium text-aviso-texto"
                  >
                    {forcados.has(app.id) ? "protegido (forçado)" : "protegido"}
                  </span>
                  {forcados.has(app.id) ? (
                    <button onClick={() => desfazerForcar(app.id)} disabled={ocupado} className={BOTAO_SECUNDARIO}>
                      Travar
                    </button>
                  ) : (
                    <button onClick={() => setParaForcar(app)} disabled={ocupado} className={BOTAO_SECUNDARIO}>
                      Forçar
                    </button>
                  )}
                </span>
              )}
            </li>
          );
        })}
        {apps && visiveis.length === 0 && (
          <li className="px-3 py-4 text-center text-sm text-suave">Nenhum app encontrado.</li>
        )}
      </ul>

      <div className="fixed inset-x-0 bottom-0 z-10 border-t border-borda bg-painel/95 backdrop-blur">
        <div className="mx-auto flex max-w-5xl items-center justify-between gap-3 px-4 py-3">
          <span className="text-sm font-medium text-texto">
            {escolhidos.length} app{escolhidos.length === 1 ? "" : "s"} selecionado
            {escolhidos.length === 1 ? "" : "s"}
          </span>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setSelecionados(new Set())}
              disabled={escolhidos.length === 0 || ocupado}
              className={BOTAO_SECUNDARIO}
            >
              Limpar seleção
            </button>
            <button
              onClick={() => setConfirmando(true)}
              disabled={escolhidos.length === 0 || ocupado}
              className="whitespace-nowrap rounded-md bg-perigo px-4 py-1.5 text-sm font-medium text-sobre-solido transition-colors hover:bg-perigo-hover disabled:cursor-not-allowed disabled:bg-desabilitado disabled:text-texto-desabilitado"
            >
              Desinstalar selecionados
            </button>
          </div>
        </div>
      </div>

      {paraForcar && (
        <ConfirmarForcar
          app={paraForcar}
          onCancelar={() => setParaForcar(null)}
          onConfirmar={() => {
            setForcados((prev) => new Set(prev).add(paraForcar.id));
            setParaForcar(null);
          }}
        />
      )}

      {confirmando && (
        <ConfirmarDesinstalacao
          apps={escolhidos}
          forcados={forcados}
          onCancelar={() => setConfirmando(false)}
          onSimular={(criarPonto, modo) => void iniciar(criarPonto, modo, true)}
          onDesinstalar={(criarPonto, modo) => void iniciar(criarPonto, modo, false)}
        />
      )}

      {fluxo && (
        <PainelDesinstalacao
          estado={fluxo}
          etapas={etapas}
          parciais={parciais}
          ultimaLinha={ultimaLinha}
          onFechar={fecharPainel}
          onContinuarSemPonto={() => {
            if (fluxo.fase === "ponto_nao_criado") void executar(false, fluxo.modo);
          }}
          onVerificar={() => void verificar()}
          onInstalarRuntime={() => {
            fecharPainel();
            onInstalarRuntime();
          }}
        />
      )}
    </>
  );
}
