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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-sobreposicao px-4">
      <div role="dialog" aria-modal="true" className="w-full max-w-md rounded-xl bg-painel p-5 shadow-xl">
        <h2 className="text-base font-semibold text-erro-texto">Forçar a desinstalação de um item protegido?</h2>
        <p className="mt-2 text-sm text-texto">
          <strong>{app.nome}</strong> está protegido: {app.protegido}.
        </p>
        <p className="mt-2 text-sm text-texto">
          Remover este item pode quebrar outros programas ou o próprio Windows. Para liberar a
          seleção, digite <strong>{PALAVRA}</strong>:
        </p>
        <input
          autoFocus
          value={texto}
          onChange={(e) => setTexto(e.target.value)}
          className="mt-3 w-full rounded-md border border-borda-controle px-3 py-1.5 text-sm outline-none focus:border-erro-texto"
        />
        <div className="mt-4 flex justify-end gap-2">
          <button
            onClick={onCancelar}
            className="rounded-md border border-borda-controle bg-painel px-3 py-1.5 text-sm text-texto hover:bg-elevado"
          >
            Cancelar
          </button>
          <button
            onClick={onConfirmar}
            disabled={!ok}
            className="rounded-md bg-perigo px-3 py-1.5 text-sm font-medium text-sobre-solido hover:bg-perigo-hover disabled:cursor-not-allowed disabled:bg-desabilitado disabled:text-texto-desabilitado"
          >
            Liberar seleção
          </button>
        </div>
      </div>
    </div>
  );
}
