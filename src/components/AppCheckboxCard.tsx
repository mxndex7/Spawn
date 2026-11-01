import type { AppEntry } from "../types";

function initials(nome: string): string {
  const parts = nome.trim().split(/\s+/);
  const first = parts[0]?.[0] ?? "";
  const second = parts.length > 1 ? parts[1][0] : "";
  return (first + second).toUpperCase();
}

interface Props {
  app: AppEntry;
  cor: string;
  checked: boolean;
  onToggle: (id: string) => void;
  /** Se informado, mostra um botão para tirar o app da lista (apps adicionados pela busca). */
  onRemove?: (id: string) => void;
}

export function AppCheckboxCard({ app, cor, checked, onToggle, onRemove }: Props) {
  return (
    <div
      className={`flex items-center rounded-lg border transition-colors ${
        checked
          ? "border-slate-300 bg-slate-50"
          : "border-transparent hover:bg-slate-50"
      }`}
    >
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 px-3 py-2.5">
        <input
          type="checkbox"
          checked={checked}
          onChange={() => onToggle(app.id)}
          className="h-4 w-4 shrink-0 rounded border-slate-300 accent-slate-900"
        />
        <span
          className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-xs font-semibold text-white"
          style={{ backgroundColor: cor }}
        >
          {initials(app.nome)}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm font-medium text-slate-800" title={app.nome}>
            {app.nome}
          </span>
          {app.descricao && (
            <span className="block truncate text-xs text-slate-500" title={app.descricao}>
              {app.descricao}
            </span>
          )}
        </span>
      </label>
      {onRemove && (
        <button
          type="button"
          onClick={() => onRemove(app.id)}
          aria-label={`Remover ${app.nome}`}
          title="Remover da lista"
          className="mr-2 shrink-0 rounded px-2 py-1 text-xs text-slate-400 hover:bg-slate-200 hover:text-slate-700"
        >
          ✕
        </button>
      )}
    </div>
  );
}
