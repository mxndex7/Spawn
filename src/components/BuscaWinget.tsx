import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppEntry, ResultadoBusca } from "../types";

const ATRASO_MS = 400;
const MIN_CARACTERES = 2;

type Estado =
  | { tipo: "ocioso" }
  | { tipo: "carregando" }
  | { tipo: "erro"; texto: string }
  | { tipo: "ok"; consulta: string; resultados: ResultadoBusca[] };

/** Chave do app adicionado pela busca na seleção e nos perfis. */
export function chaveDaBusca(wingetId: string): string {
  return `winget:${wingetId}`;
}

interface Props {
  selected: Set<string>;
  /** Apps do catálogo indexados por winget_id em minúsculas. */
  catalogoPorWinget: Map<string, AppEntry>;
  onAdicionar: (resultado: ResultadoBusca) => void;
  onMarcarCatalogo: (app: AppEntry) => void;
}

export function BuscaWinget({ selected, catalogoPorWinget, onAdicionar, onMarcarCatalogo }: Props) {
  const [consulta, setConsulta] = useState("");
  const [estado, setEstado] = useState<Estado>({ tipo: "ocioso" });
  // Cada digitação invalida as respostas das consultas anteriores.
  const sequencia = useRef(0);

  useEffect(() => {
    const minha = ++sequencia.current;
    const q = consulta.trim();
    if (q.length < MIN_CARACTERES) {
      setEstado({ tipo: "ocioso" });
      return;
    }
    setEstado({ tipo: "carregando" });
    const timer = setTimeout(() => {
      invoke<ResultadoBusca[]>("search_winget", { query: q })
        .then((resultados) => {
          if (minha === sequencia.current) setEstado({ tipo: "ok", consulta: q, resultados });
        })
        .catch((err) => {
          if (minha === sequencia.current) setEstado({ tipo: "erro", texto: String(err) });
        });
    }, ATRASO_MS);
    return () => clearTimeout(timer);
  }, [consulta]);

  return (
    <div className="mx-auto max-w-3xl">
      <input
        type="text"
        value={consulta}
        onChange={(e) => setConsulta(e.target.value)}
        placeholder="Buscar no repositório do winget (ex.: vlc, 7zip, obs)..."
        autoFocus
        className="w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-slate-500"
      />
      <p className="mt-1 text-xs text-slate-500">
        Pesquisa em todo o repositório do winget. Os apps adicionados vão para a seção
        "Adicionados da busca" e entram nos perfis salvos.
      </p>

      <div className="mt-4" aria-live="polite">
        {estado.tipo === "ocioso" && (
          <p className="text-center text-sm text-slate-500">
            Digite pelo menos {MIN_CARACTERES} letras para buscar.
          </p>
        )}
        {estado.tipo === "carregando" && (
          <p className="text-center text-sm text-slate-500">Buscando no winget...</p>
        )}
        {estado.tipo === "erro" && (
          <p role="alert" className="rounded-lg border border-red-300 bg-red-50 px-4 py-2 text-sm text-red-800">
            Não foi possível buscar: {estado.texto}
          </p>
        )}
        {estado.tipo === "ok" && estado.resultados.length === 0 && (
          <p className="text-center text-sm text-slate-500">
            Nenhum pacote encontrado para "{estado.consulta}".
          </p>
        )}
        {estado.tipo === "ok" && estado.resultados.length > 0 && (
          <ul className="divide-y divide-slate-100 overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm">
            {estado.resultados.map((r) => {
              const doCatalogo = catalogoPorWinget.get(r.id.toLowerCase());
              const chave = doCatalogo ? doCatalogo.id : chaveDaBusca(r.id);
              const marcado = selected.has(chave);
              return (
                <li key={r.id} className="flex items-center gap-3 px-3 py-2.5">
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium text-slate-800" title={r.nome}>
                      {r.nome}
                    </span>
                    <span className="block truncate text-xs text-slate-500">
                      <span className="font-mono">{r.id}</span>
                      {r.versao && <> · v{r.versao}</>}
                      {doCatalogo && <> · já está no catálogo</>}
                    </span>
                  </span>
                  <button
                    type="button"
                    disabled={marcado}
                    onClick={() => (doCatalogo ? onMarcarCatalogo(doCatalogo) : onAdicionar(r))}
                    className="shrink-0 rounded-md bg-slate-900 px-3 py-1 text-xs font-medium text-white transition-colors hover:bg-slate-800 disabled:cursor-not-allowed disabled:bg-slate-200 disabled:text-slate-500"
                  >
                    {marcado ? "Adicionado ✓" : doCatalogo ? "Marcar" : "Adicionar"}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
