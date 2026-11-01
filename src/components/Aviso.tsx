export interface AvisoInfo {
  tipo: "erro" | "ok";
  texto: string;
}

interface Props {
  aviso: AvisoInfo;
  onClose: () => void;
}

export function Aviso({ aviso, onClose }: Props) {
  const cores =
    aviso.tipo === "erro"
      ? "border-red-300 bg-red-50 text-red-800"
      : "border-green-300 bg-green-50 text-green-800";
  return (
    <div
      role={aviso.tipo === "erro" ? "alert" : "status"}
      className={`mx-auto mt-4 flex max-w-3xl items-start justify-between gap-3 rounded-lg border px-4 py-2 text-sm ${cores}`}
    >
      <span className="min-w-0 whitespace-pre-line break-words">{aviso.texto}</span>
      <button onClick={onClose} className="shrink-0 text-xs font-medium underline">
        Fechar
      </button>
    </div>
  );
}
