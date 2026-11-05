import { useState } from "react";
import type { AppInstalado } from "../types";

const PALAVRA = "FORÇAR";

interface Props {
  app: AppInstalado;
  onConfirmar: () => void;
  onCancelar: () => void;
}

/** Confirmação extra para incluir um item protegido: é preciso digitar a palavra. */
export function ConfirmarForcar({ app, onConfirmar, onCancelar }: Props) {
  const [texto, setTexto] = useState("");
  const ok = texto.trim().toUpperCase() === PALAVRA;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 px-4">
      <div role="dialog" aria-modal="true" className="w-full max-w-md rounded-xl bg-white p-5 shadow-xl">
        <h2 className="text-base font-semibold text-red-700">Forçar a desinstalação de um item protegido?</h2>
        <p className="mt-2 text-sm text-slate-700">
          <strong>{app.nome}</strong> está protegido: {app.protegido}.
        </p>
        <p className="mt-2 text-sm text-slate-700">
          Remover este item pode quebrar outros programas ou o próprio Windows. Para liberar a
          seleção, digite <strong>{PALAVRA}</strong>:
        </p>
        <input
          autoFocus
          value={texto}
          onChange={(e) => setTexto(e.target.value)}
          className="mt-3 w-full rounded-md border border-slate-300 px-3 py-1.5 text-sm outline-none focus:border-red-500"
        />
        <div className="mt-4 flex justify-end gap-2">
          <button
            onClick={onCancelar}
            className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm text-slate-700 hover:bg-slate-50"
          >
            Cancelar
          </button>
          <button
            onClick={onConfirmar}
            disabled={!ok}
            className="rounded-md bg-red-700 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-800 disabled:cursor-not-allowed disabled:bg-slate-300"
          >
            Liberar seleção
          </button>
        </div>
      </div>
    </div>
  );
}
