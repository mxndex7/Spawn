import type { InstallProgressEvent } from "../types";

const STATUS_LABEL: Record<InstallProgressEvent["status"], string> = {
  installing: "Instalando...",
  success: "Instalado",
  failed: "Falhou",
  skipped: "Já instalado",
};

const STATUS_ICON: Record<InstallProgressEvent["status"], string> = {
  installing: "◌",
  success: "✓",
  failed: "✕",
  skipped: "–",
};

const STATUS_CLASS: Record<InstallProgressEvent["status"], string> = {
  installing: "text-info-texto",
  success: "text-sucesso-texto",
  failed: "text-erro-texto",
  skipped: "text-suave",
};

interface Props {
  items: InstallProgressEvent[];
  total: number;
  finished: boolean;
  onClose: () => void;
}

export function InstallProgressPanel({ items, total, finished, onClose }: Props) {
  const done = items.filter((i) => i.status !== "installing").length;
  const failedCount = items.filter((i) => i.status === "failed").length;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-sobreposicao px-4">
      <div className="w-full max-w-md rounded-xl bg-painel p-5 shadow-xl">
        <h2 className="text-base font-semibold text-texto">
          {finished ? "Instalação concluída" : "Instalando aplicativos..."}
        </h2>
        <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-sutil">
          <div
            className="h-full bg-acento transition-all"
            style={{ width: `${total ? (done / total) * 100 : 0}%` }}
          />
        </div>
        <p className="mt-1 text-xs text-suave">
          {done} de {total} concluído{total === 1 ? "" : "s"}
          {failedCount > 0 && ` · ${failedCount} com falha`}
        </p>

        <ul className="mt-4 max-h-64 space-y-1 overflow-y-auto">
          {items.map((item) => (
            <li
              title={item.message}
              key={item.id}
              className="flex items-start justify-between gap-2 rounded-md px-2 py-1.5 text-sm"
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate text-texto">{item.name}</span>
                {item.status === "installing" && (item.log ?? item.message) && (
                  <span className="block truncate text-xs text-suave">
                    {item.log ?? item.message}
                  </span>
                )}
                {item.reboot_required && (
                  <span className="block truncate text-xs text-aviso-texto">
                    Reinicialização necessária para concluir
                  </span>
                )}
              </span>
              <span className={`flex shrink-0 items-center gap-1 text-xs font-medium ${STATUS_CLASS[item.status]}`}>
                {STATUS_ICON[item.status]} {STATUS_LABEL[item.status]}
              </span>
            </li>
          ))}
        </ul>

        {finished && (
          <button
            onClick={onClose}
            className="mt-4 w-full rounded-md bg-acento px-3 py-2 text-sm font-medium text-sobre-solido hover:bg-acento-hover"
          >
            Fechar
          </button>
        )}
      </div>
    </div>
  );
}
