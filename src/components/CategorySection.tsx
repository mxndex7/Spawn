import type { AppEntry, Categoria } from "../types";
import { AppCheckboxCard } from "./AppCheckboxCard";

interface Props {
  categoria: Categoria;
  selected: Set<string>;
  aberta: boolean;
  onAlternar: (nome: string) => void;
  onToggle: (id: string) => void;
  /** Marca (true) ou desmarca (false) todos os apps exibidos da categoria. */
  onMarcarTodos: (apps: AppEntry[], marcar: boolean) => void;
  onRemove?: (id: string) => void;
}

export function CategorySection({
  categoria,
  selected,
  aberta,
  onAlternar,
  onToggle,
  onMarcarTodos,
  onRemove,
}: Props) {
  if (categoria.apps.length === 0) return null;

  const marcados = categoria.apps.filter((a) => selected.has(a.id)).length;
  const todosMarcados = marcados === categoria.apps.length;

  return (
    <section className="overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm">
      <header
        className="flex items-center gap-2 border-b border-slate-100 px-3 py-2"
        style={{ borderTopColor: categoria.cor, borderTopWidth: 3 }}
      >
        <button
          type="button"
          onClick={() => onAlternar(categoria.nome)}
          aria-expanded={aberta}
          className="flex min-w-0 flex-1 items-center gap-2 text-left"
        >
          <span aria-hidden className="w-3 shrink-0 text-xs text-slate-400">
            {aberta ? "▾" : "▸"}
          </span>
          <h2 className="min-w-0 break-words text-sm font-semibold uppercase leading-tight tracking-wide text-slate-600">
            {categoria.nome}
          </h2>
          <span
            className={`shrink-0 rounded-full px-2 py-0.5 text-xs font-medium ${
              marcados > 0 ? "bg-slate-900 text-white" : "bg-slate-100 text-slate-500"
            }`}
          >
            {marcados}/{categoria.apps.length}
          </span>
        </button>
        <button
          type="button"
          onClick={() => onMarcarTodos(categoria.apps, !todosMarcados)}
          className="shrink-0 rounded px-2 py-1 text-xs font-medium text-slate-500 hover:bg-slate-100 hover:text-slate-800"
        >
          {todosMarcados ? "Desmarcar" : "Marcar todos"}
        </button>
      </header>
      {aberta && (
        <div className="flex flex-col gap-1 p-2">
          {categoria.apps.map((app) => (
            <AppCheckboxCard
              key={app.id}
              app={app}
              cor={categoria.cor}
              checked={selected.has(app.id)}
              onToggle={onToggle}
              onRemove={onRemove}
            />
          ))}
        </div>
      )}
    </section>
  );
}
