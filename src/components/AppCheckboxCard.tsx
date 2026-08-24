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
}

export function AppCheckboxCard({ app, cor, checked, onToggle }: Props) {
  return (
    <label
      className={`flex cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 transition-colors ${
        checked
          ? "border-slate-300 bg-slate-50"
          : "border-transparent hover:bg-slate-50"
      }`}
    >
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
        <span className="block truncate text-sm font-medium text-slate-800">
          {app.nome}
        </span>
        {app.descricao && (
          <span className="block truncate text-xs text-slate-500">
            {app.descricao}
          </span>
        )}
      </span>
    </label>
  );
}
