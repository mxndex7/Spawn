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
      ? "border-erro-borda bg-erro-fundo text-erro-texto"
      : "border-sucesso-borda bg-sucesso-fundo text-sucesso-texto";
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
