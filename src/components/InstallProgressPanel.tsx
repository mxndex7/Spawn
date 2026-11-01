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
  installing: "text-blue-600",
  success: "text-green-600",
  failed: "text-red-600",
  skipped: "text-slate-400",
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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 px-4">
      <div className="w-full max-w-md rounded-xl bg-white p-5 shadow-xl">
        <h2 className="text-base font-semibold text-slate-800">
          {finished ? "Instalação concluída" : "Instalando aplicativos..."}
        </h2>
        <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-slate-100">
          <div
            className="h-full bg-slate-900 transition-all"
            style={{ width: `${total ? (done / total) * 100 : 0}%` }}
          />
        </div>
        <p className="mt-1 text-xs text-slate-500">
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
                <span className="block truncate text-slate-700">{item.name}</span>
                {item.status === "installing" && (item.log ?? item.message) && (
                  <span className="block truncate text-xs text-slate-500">
                    {item.log ?? item.message}
                  </span>
                )}
                {item.reboot_required && (
                  <span className="block truncate text-xs text-amber-600">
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
            className="mt-4 w-full rounded-md bg-slate-900 px-3 py-2 text-sm font-medium text-white hover:bg-slate-800"
          >
            Fechar
          </button>
        )}
      </div>
    </div>
  );
}
