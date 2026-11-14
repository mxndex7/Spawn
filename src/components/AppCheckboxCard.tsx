import type { AppEntry } from "../types";
import { IconeApp } from "./IconeApp";

interface Props {
  app: AppEntry;
  /** Nome da categoria (escolhe o glifo dos apps sem ícone de marca). */
  categoria: string;
  cor: string;
  checked: boolean;
  onToggle: (id: string) => void;
  /** Se informado, mostra um botão para tirar o app da lista (apps adicionados pela busca). */
  onRemove?: (id: string) => void;
}

export function AppCheckboxCard({ app, categoria, cor, checked, onToggle, onRemove }: Props) {
  return (
    <div
      className={`flex items-center rounded-lg border transition-colors ${
        checked
          ? "border-borda bg-elevado"
          : "border-transparent hover:bg-elevado"
      }`}
    >
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 px-3 py-2.5">
        <input
          type="checkbox"
          checked={checked}
          onChange={() => onToggle(app.id)}
          className="h-4 w-4 shrink-0 rounded border-borda-controle accent-acento"
        />
        <IconeApp icone={app.icone} categoria={categoria} cor={cor} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm font-medium text-texto" title={app.nome}>
            {app.nome}
          </span>
          {app.descricao && (
            <span className="block truncate text-xs text-suave" title={app.descricao}>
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
          className="mr-2 shrink-0 rounded px-2 py-1 text-xs text-suave hover:bg-sutil hover:text-texto"
        >
          ✕
        </button>
      )}
    </div>
  );
}
