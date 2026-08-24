import type { Categoria } from "../types";
import { AppCheckboxCard } from "./AppCheckboxCard";

interface Props {
  categoria: Categoria;
  selected: Set<string>;
  onToggle: (id: string) => void;
}

export function CategorySection({ categoria, selected, onToggle }: Props) {
  if (categoria.apps.length === 0) return null;

  return (
    <section className="overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm">
      <header
        className="border-b border-slate-100 px-4 py-3"
        style={{ borderTopColor: categoria.cor, borderTopWidth: 3 }}
      >
        <h2 className="text-sm font-semibold uppercase tracking-wide text-slate-600">
          {categoria.nome}
        </h2>
      </header>
      <div className="flex flex-col gap-1 p-2">
        {categoria.apps.map((app) => (
          <AppCheckboxCard
            key={app.id}
            app={app}
            cor={categoria.cor}
            checked={selected.has(app.id)}
            onToggle={onToggle}
          />
        ))}
      </div>
    </section>
  );
}
