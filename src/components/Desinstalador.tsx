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
  "whitespace-nowrap rounded-controle border border-borda-controle bg-painel px-3 py-1 text-xs font-medium text-texto transition-colors hover:bg-elevado disabled:cursor-not-allowed disabled:text-texto-desabilitado";

/** Grade comum ao cabeçalho e às linhas: caixa, nome, versão, publisher, escopo, tamanho, ação. */
const COLUNAS =
  "grid grid-cols-[16px_minmax(0,2fr)_minmax(0,7rem)_minmax(0,1.2fr)_5rem_4.5rem_5rem] items-center gap-3";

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
      <div className="flex shrink-0 flex-wrap items-center gap-3 border-b border-borda bg-canvas px-4 py-2">
        <input
          type="search"
          value={busca}
          onChange={(e) => setBusca(e.target.value)}
          placeholder="Filtrar por nome ou publisher"
          aria-label="Filtrar apps instalados por nome ou publisher"
          className="w-64 max-w-full rounded-controle border border-borda-controle bg-painel px-2.5 py-1.5 text-[13px] text-texto outline-none focus:border-acento-borda"
        />
        <label className="flex items-center gap-1.5 text-xs text-suave">
          Ordenar por
          <select
            value={ordem}
            onChange={(e) => setOrdem(e.target.value as Ordem)}
            className="rounded-controle border border-borda-controle bg-painel px-2 py-1 text-xs text-texto"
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
          <span className="ml-auto text-xs text-suave">
            <span className="font-mono tabular-nums">{visiveis.length}</span> de{" "}
            <span className="font-mono tabular-nums">{apps.length}</span> apps
          </span>
        )}
      </div>

      {erroLista && (
        <p role="alert" className="shrink-0 border-b border-erro-borda bg-erro-fundo px-4 py-2 text-[13px] text-erro-texto">
          Não foi possível ler os apps instalados: {erroLista}
        </p>
      )}

      <div aria-hidden className={`${COLUNAS} shrink-0 border-b border-borda py-1.5 pl-4 pr-4 text-xs text-suave`}>
        <span />
        <span>Nome</span>
        <span>Versão</span>
        <span>Publisher</span>
        <span>Escopo</span>
        <span className="text-right">Tamanho</span>
        <span />
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {!apps && !erroLista && <p className="p-8 text-center text-[13px] text-suave">Lendo o registro...</p>}
        <ul className="divide-y divide-divisor">
          {visiveis.map((app) => {
            const travado = Boolean(app.protegido) && !forcados.has(app.id);
            const marcado = selecionados.has(app.id);
            const detalhes = [
              app.arquitetura,
              app.duplicatas.length > 0 ? `também em ${app.duplicatas.join(", ")}` : null,
            ].filter(Boolean);
            return (
              <li
                key={app.id}
                className={`${COLUNAS} border-l-2 py-2 pl-3.5 pr-4 ${
                  marcado ? "border-l-acento-borda bg-acento-fundo" : "border-l-transparent hover:bg-elevado"
                }`}
              >
                <input
                  type="checkbox"
                  className="caixa"
                  checked={marcado}
                  disabled={travado || ocupado}
                  onChange={() => alternar(app)}
                  aria-label={`Selecionar ${app.nome}`}
                />
                <span className="min-w-0">
                  <span className="flex min-w-0 items-center gap-2">
                    <span className="truncate font-medium text-texto" title={app.caminho_registro}>
                      {app.nome}
                    </span>
                    {app.protegido && (
                      <span
                        title={app.protegido}
                        className="shrink-0 rounded-controle bg-aviso-fundo px-1.5 py-px text-xs font-medium text-aviso-texto"
                      >
                        {forcados.has(app.id) ? "protegido (forçado)" : "protegido"}
                      </span>
                    )}
                  </span>
                  {detalhes.length > 0 && (
                    <span className="block truncate text-xs text-suave">{detalhes.join(" · ")}</span>
                  )}
                </span>
                <span className="truncate font-mono text-xs tabular-nums text-suave" title={app.versao ?? undefined}>
                  {app.versao}
                </span>
                <span className="truncate text-[13px] text-suave" title={app.publisher ?? undefined}>
                  {app.publisher ?? "desconhecido"}
                </span>
                <span
                  className="truncate text-[13px] text-suave"
                  title={app.escopo === "usuario" ? "Só este usuário" : "Todos os usuários"}
                >
                  {app.escopo === "usuario" ? "Usuário" : "Máquina"}
                </span>
                <span className="text-right font-mono text-xs tabular-nums text-suave">
                  {formatarTamanho(app.tamanho_kb)}
                </span>
                <span className="text-right">
                  {app.protegido &&
                    (forcados.has(app.id) ? (
                      <button onClick={() => desfazerForcar(app.id)} disabled={ocupado} className={BOTAO_SECUNDARIO}>
                        Travar
                      </button>
                    ) : (
                      <button onClick={() => setParaForcar(app)} disabled={ocupado} className={BOTAO_SECUNDARIO}>
                        Forçar
                      </button>
                    ))}
                </span>
              </li>
            );
          })}
        </ul>
        {apps && visiveis.length === 0 && (
          <p className="p-8 text-center text-[13px] text-suave">Nenhum app encontrado.</p>
        )}
      </div>

      <div className="flex shrink-0 items-center justify-between gap-3 border-t border-borda bg-canvas px-4 py-3">
        <span className="text-[13px] text-texto">
          <span className="font-mono font-medium tabular-nums text-acento-texto">{escolhidos.length}</span>{" "}
          app{escolhidos.length === 1 ? "" : "s"} selecionado{escolhidos.length === 1 ? "" : "s"}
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
            className="whitespace-nowrap rounded-controle bg-perigo px-4 py-1.5 text-[13px] font-semibold text-sobre-solido transition-colors hover:bg-perigo-hover disabled:cursor-not-allowed disabled:bg-desabilitado disabled:text-texto-desabilitado"
          >
            Desinstalar selecionados
          </button>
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
