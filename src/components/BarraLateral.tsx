import type { Categoria } from "../types";
import { GLIFO_BUSCA, Glifo } from "./Glifo";

interface Props {
  categorias: Categoria[];
  marcadosPorCategoria: Map<string, number>;
  /** Categoria visível na lista (acompanha a rolagem). */
  ativa: string | null;
  modo: "catalogo" | "busca";
  filtro: string;
  onFiltro: (texto: string) => void;
  onIr: (nome: string) => void;
  onBusca: () => void;
}

/** Lateral do catálogo: filtro, categorias (com contagem) e o atalho para a busca no winget. */
export function BarraLateral({ categorias, marcadosPorCategoria, ativa, modo, filtro, onFiltro, onIr, onBusca }: Props) {
  return (
    <nav aria-label="Categorias" className="flex h-full flex-col">
      <div className="p-3">
        <input
          type="search"
          value={filtro}
          onChange={(e) => onFiltro(e.target.value)}
          placeholder="Filtrar o catálogo"
          aria-label="Filtrar o catálogo por nome ou descrição"
          className="w-full rounded-controle border border-borda-controle bg-painel px-2.5 py-1.5 text-[13px] text-texto outline-none focus:border-acento-borda"
        />
      </div>
      <ul className="min-h-0 flex-1 overflow-y-auto pb-2">
        {categorias.map((c) => {
          const marcados = marcadosPorCategoria.get(c.nome) ?? 0;
          const atual = modo === "catalogo" && ativa === c.nome;
          return (
            <li key={c.nome}>
              <button
                type="button"
                onClick={() => onIr(c.nome)}
                aria-current={atual ? "true" : undefined}
                className={`flex w-full items-center gap-2.5 border-l-2 py-1.5 pl-3 pr-3 text-left text-[13px] ${
                  atual ? "border-acento-borda font-medium text-texto" : "border-transparent text-suave hover:text-texto"
                }`}
              >
                <Glifo categoria={c.nome} className="h-4 w-4" />
                <span className="min-w-0 flex-1 truncate" title={c.nome}>
                  {c.nome}
                </span>
                <span
                  className={`font-mono text-xs tabular-nums ${
                    marcados > 0 ? "font-medium text-acento-texto" : "text-texto-desabilitado"
                  }`}
                  title={marcados > 0 ? `${marcados} marcado(s) de ${c.apps.length}` : `${c.apps.length} apps`}
                >
                  {marcados > 0 ? marcados : c.apps.length}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
      <div className="border-t border-borda p-2">
        <button
          type="button"
          onClick={onBusca}
          aria-current={modo === "busca" ? "true" : undefined}
          className={`flex w-full items-center gap-2.5 rounded-controle px-2 py-2 text-left text-[13px] ${
            modo === "busca" ? "bg-sutil font-medium text-texto" : "text-suave hover:bg-sutil hover:text-texto"
          }`}
        >
          <Glifo categoria={GLIFO_BUSCA} className="h-4 w-4" />
          Buscar no winget
        </button>
      </div>
    </nav>
  );
}
