import type { AppEntry, Categoria } from "../types";
import { LinhaApp } from "./LinhaApp";

interface Props {
  categorias: Categoria[];
  /** Posição de cada app marcado na fila (1 em diante). */
  posicoes: Map<string, number>;
  onToggle: (id: string) => void;
  /** Marca (true) ou desmarca (false) todos os apps exibidos da categoria. */
  onMarcarTodos: (apps: AppEntry[], marcar: boolean) => void;
  /** Categorias cujos apps podem sair da lista (só "Adicionados da busca"). */
  removivel: (categoria: string) => boolean;
  onRemove: (id: string) => void;
  /** Registra o elemento de cada seção (rolagem pela lateral e seção ativa). */
  registrar: (nome: string, el: HTMLElement | null) => void;
}

/** Todas as categorias em sequência, sem recolher, cada uma com cabeçalho fixo ao rolar. */
export function ListaCatalogo({ categorias, posicoes, onToggle, onMarcarTodos, removivel, onRemove, registrar }: Props) {
  return (
    <div>
      {categorias.map((categoria) => {
        const todos = categoria.apps.every((a) => posicoes.has(a.id));
        const total = categoria.apps.length;
        return (
          <section
            key={categoria.nome}
            ref={(el) => registrar(categoria.nome, el)}
            aria-label={categoria.nome}
          >
            <header className="sticky top-0 z-[1] flex items-baseline gap-3 border-b border-borda bg-painel px-4 pb-2 pt-5">
              <h2 className="text-base font-semibold text-texto">
                {categoria.nome}
              </h2>
              <span className="text-xs text-suave">
                {total} {total === 1 ? "app" : "apps"}
              </span>
              <button
                type="button"
                onClick={() => onMarcarTodos(categoria.apps, !todos)}
                className="ml-auto text-xs font-medium text-suave hover:text-texto"
              >
                {todos ? "Desmarcar todos" : "Marcar todos"}
              </button>
            </header>
            <div className="divide-y divide-divisor">
              {categoria.apps.map((app) => (
                <LinhaApp
                  key={app.id}
                  app={app}
                  categoria={categoria.nome}
                  posicao={posicoes.get(app.id) ?? 0}
                  onToggle={onToggle}
                  onRemove={removivel(categoria.nome) ? onRemove : undefined}
                />
              ))}
            </div>
          </section>
        );
      })}
    </div>
  );
}
