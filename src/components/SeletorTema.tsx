import { useRef, type KeyboardEvent } from "react";
import { useTema, type PreferenciaTema } from "../tema";

const OPCOES: [PreferenciaTema, string, string][] = [
  ["claro", "Claro", "Tema claro"],
  ["escuro", "Escuro", "Tema escuro"],
  ["sistema", "Sistema", "Seguir o tema do Windows"],
];

/** Claro / Escuro / Sistema, como grupo de rádio (setas movem e escolhem, Tab entra/sai). */
export function SeletorTema() {
  const [preferencia, escolher] = useTema();
  const botoes = useRef<(HTMLButtonElement | null)[]>([]);

  function aoTeclar(e: KeyboardEvent<HTMLDivElement>) {
    const atual = OPCOES.findIndex(([id]) => id === preferencia);
    let proximo: number;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") proximo = (atual + 1) % OPCOES.length;
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") proximo = (atual - 1 + OPCOES.length) % OPCOES.length;
    else if (e.key === "Home") proximo = 0;
    else if (e.key === "End") proximo = OPCOES.length - 1;
    else return;
    e.preventDefault();
    escolher(OPCOES[proximo][0]);
    botoes.current[proximo]?.focus();
  }

  return (
    <div
      role="radiogroup"
      aria-label="Tema da interface"
      onKeyDown={aoTeclar}
      className="flex gap-1 rounded-lg bg-sutil p-1"
    >
      {OPCOES.map(([id, rotulo, dica], i) => {
        const ativo = preferencia === id;
        return (
          <button
            key={id}
            ref={(el) => {
              botoes.current[i] = el;
            }}
            type="button"
            role="radio"
            aria-checked={ativo}
            // Só a opção ativa entra na ordem do Tab (padrão de radiogroup).
            tabIndex={ativo ? 0 : -1}
            title={dica}
            onClick={() => escolher(id)}
            className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
              ativo ? "bg-painel text-texto shadow-sm" : "text-suave hover:text-texto"
            }`}
          >
            {rotulo}
          </button>
        );
      })}
    </div>
  );
}
