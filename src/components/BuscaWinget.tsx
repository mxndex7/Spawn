import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppEntry, ResultadoBusca } from "../types";
import { GLIFO_BUSCA } from "./Glifo";
import { IconeApp } from "./IconeApp";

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
    <div>
      <div className="border-b border-borda px-4 pb-3 pt-4">
        <h2 className="text-base font-semibold text-texto">Buscar no winget</h2>
        <input
          type="search"
          value={consulta}
          onChange={(e) => setConsulta(e.target.value)}
          placeholder="Nome do pacote (ex.: vlc, 7zip, obs)"
          aria-label="Buscar no repositório do winget"
          autoFocus
          className="mt-2 w-full rounded-controle border border-borda-controle bg-painel px-2.5 py-1.5 text-[13px] text-texto outline-none focus:border-acento-borda"
        />
        <p className="mt-1.5 text-xs text-suave">
          Pesquisa em todo o repositório do winget. Os apps adicionados vão para a seção
          "Adicionados da busca" e entram nos perfis salvos.
        </p>
      </div>

      <div aria-live="polite">
        {estado.tipo === "ocioso" && (
          <p className="p-8 text-center text-[13px] text-suave">
            Digite pelo menos {MIN_CARACTERES} letras para buscar.
          </p>
        )}
        {estado.tipo === "carregando" && (
          <p className="p-8 text-center text-[13px] text-suave">Buscando no winget...</p>
        )}
        {estado.tipo === "erro" && (
          <p role="alert" className="border-b border-erro-borda bg-erro-fundo px-4 py-2 text-[13px] text-erro-texto">
            Não foi possível buscar: {estado.texto}
          </p>
        )}
        {estado.tipo === "ok" && estado.resultados.length === 0 && (
          <p className="p-8 text-center text-[13px] text-suave">
            Nenhum pacote encontrado para "{estado.consulta}".
          </p>
        )}
        {estado.tipo === "ok" && estado.resultados.length > 0 && (
          <ul className="divide-y divide-divisor">
            {estado.resultados.map((r) => {
              const doCatalogo = catalogoPorWinget.get(r.id.toLowerCase());
              const chave = doCatalogo ? doCatalogo.id : chaveDaBusca(r.id);
              const marcado = selected.has(chave);
              return (
                <li
                  key={r.id}
                  className={`flex items-center gap-3 border-l-2 py-2 pl-4 pr-3 ${
                    marcado ? "border-l-acento-borda bg-acento-fundo" : "border-l-transparent hover:bg-elevado"
                  }`}
                >
                  <IconeApp icone={doCatalogo?.icone} categoria={GLIFO_BUSCA} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-medium text-texto" title={r.nome}>
                      {r.nome}
                    </span>
                    <span className="block truncate text-[13px] text-suave">
                      <span className="font-mono text-xs">{r.id}</span>
                      {r.versao && (
                        <>
                          {" · "}
                          <span className="font-mono text-xs tabular-nums">{r.versao}</span>
                        </>
                      )}
                      {doCatalogo && <> · já está no catálogo</>}
                    </span>
                  </span>
                  <button
                    type="button"
                    disabled={marcado}
                    onClick={() => (doCatalogo ? onMarcarCatalogo(doCatalogo) : onAdicionar(r))}
                    className="shrink-0 whitespace-nowrap rounded-controle border border-borda-controle bg-painel px-3 py-1 text-xs font-medium text-texto hover:bg-elevado disabled:cursor-not-allowed disabled:border-transparent disabled:bg-transparent disabled:text-acento-texto"
                  >
                    {marcado ? "Na fila ✓" : doCatalogo ? "Marcar" : "Adicionar"}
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
