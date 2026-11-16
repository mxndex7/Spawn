import type { AppEntry } from "../types";
import { IconeApp } from "./IconeApp";

interface Props {
  app: AppEntry;
  /** Nome da categoria (escolhe o glifo dos apps sem ícone de marca). */
  categoria: string;
  /** Posição na fila (1 em diante) ou 0 se o app não está marcado. */
  posicao: number;
  onToggle: (id: string) => void;
  /** Se informado, mostra o botão para tirar o app da lista (apps adicionados pela busca). */
  onRemove?: (id: string) => void;
}

/** Linha densa do catálogo: caixa, ícone, nome/descrição, winget_id (xl+) e posição na fila. */
export function LinhaApp({ app, categoria, posicao, onToggle, onRemove }: Props) {
  const marcado = posicao > 0;
  return (
    <div
      className={`flex items-center border-l-2 ${
        marcado ? "border-l-acento-borda bg-acento-fundo" : "border-l-transparent hover:bg-elevado"
      }`}
    >
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-2 pl-4 pr-3">
        <input type="checkbox" className="caixa" checked={marcado} onChange={() => onToggle(app.id)} />
        <IconeApp icone={app.icone} categoria={categoria} />
        <span className="min-w-0 flex-1">
          <span className="block truncate font-medium text-texto" title={app.nome}>
            {app.nome}
          </span>
          {app.descricao && (
            <span className="block truncate text-[13px] text-suave" title={app.descricao}>
              {app.descricao}
            </span>
          )}
        </span>
        <span
          className="hidden max-w-56 shrink-0 truncate font-mono text-xs text-suave xl:block"
          title={app.winget_id}
        >
          {app.winget_id}
        </span>
        <span className="w-7 shrink-0 text-right font-mono text-xs font-medium tabular-nums text-acento-texto">
          {marcado ? posicao : ""}
        </span>
      </label>
      {onRemove && (
        <button
          type="button"
          onClick={() => onRemove(app.id)}
          aria-label={`Tirar ${app.nome} da lista`}
          title="Tirar da lista"
          className="mr-2 shrink-0 rounded-controle px-2 py-1 text-xs text-suave hover:bg-sutil hover:text-texto"
        >
          ✕
        </button>
      )}
    </div>
  );
}
