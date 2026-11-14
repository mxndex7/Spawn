import { useState } from "react";
import type { AppInstalado, ModoDesinstalacao } from "../types";

interface Props {
  apps: AppInstalado[];
  forcados: Set<string>;
  onDesinstalar: (criarPonto: boolean, modo: ModoDesinstalacao) => void;
  onSimular: (criarPonto: boolean, modo: ModoDesinstalacao) => void;
  onCancelar: () => void;
}

/** Revisão antes de desinstalar: lista completa, aviso e opção do ponto de restauração. */
export function ConfirmarDesinstalacao({ apps, forcados, onDesinstalar, onSimular, onCancelar }: Props) {
  const [criarPonto, setCriarPonto] = useState(true);
  const [modo, setModo] = useState<ModoDesinstalacao>("janela");
  // Sem confirmação no BCU, protegido forçado só pela janela.
  const temForcado = apps.some((a) => forcados.has(a.id));
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-sobreposicao px-4">
      <div role="dialog" aria-modal="true" className="w-full max-w-lg rounded-xl bg-painel p-5 shadow-xl">
        <h2 className="text-base font-semibold text-texto">
          Desinstalar {apps.length} app{apps.length === 1 ? "" : "s"}?
        </h2>
        <ul className="mt-3 max-h-56 space-y-1 overflow-y-auto rounded-md border border-borda p-2 text-sm">
          {apps.map((a) => (
            <li key={a.id} className="flex items-center justify-between gap-2">
              <span className="min-w-0 truncate text-texto" title={a.caminho_registro}>
                {a.nome}
                {a.versao && <span className="text-suave"> {a.versao}</span>}
              </span>
              {forcados.has(a.id) && (
                <span className="shrink-0 rounded border border-erro-borda bg-erro-fundo px-1.5 py-0.5 text-xs font-medium text-erro-texto">
                  protegido (forçado)
                </span>
              )}
            </li>
          ))}
        </ul>
        <div className="mt-3 rounded-md border border-aviso-borda bg-aviso-fundo px-3 py-2 text-xs text-aviso-texto">
          A desinstalação é <strong>irreversível</strong>; só o ponto de restauração permite voltar
          atrás. Antes de qualquer coisa, o Spawn confere a seleção com uma simulação do BCU.
        </div>
        <fieldset className="mt-3 space-y-2 text-sm text-texto">
          <label className="flex items-start gap-2">
            <input
              type="radio"
              name="modo"
              checked={modo === "janela"}
              onChange={() => setModo("janela")}
              className="mt-0.5 h-4 w-4 accent-acento"
            />
            <span>
              <span className="font-medium">Pela janela do BCU (recomendado)</span>
              <span className="block text-xs text-suave">
                O BCU abre mostrando só estes apps: você os marca, confirma e revisa os restos antes de
                removê-los.
              </span>
            </span>
          </label>
          <label className={`flex items-start gap-2 ${temForcado ? "opacity-50" : ""}`}>
            <input
              type="radio"
              name="modo"
              checked={modo === "direto"}
              disabled={temForcado}
              onChange={() => setModo("direto")}
              className="mt-0.5 h-4 w-4 accent-acento"
            />
            <span>
              <span className="font-medium">Direto, sem janela do BCU</span>
              <span className="block text-xs text-suave">
                {temForcado
                  ? "Indisponível com itens protegidos forçados: use a janela do BCU."
                  : "Desinstala sem pedir confirmação no BCU, usando o desinstalador silencioso quando existir. Restos (pastas e chaves) não são limpos. Instaladores com interface podem aparecer e ser conduzidos pelo BCU."}
              </span>
            </span>
          </label>
        </fieldset>
        <label className="mt-3 flex items-center gap-2 text-sm text-texto">
          <input
            type="checkbox"
            checked={criarPonto}
            onChange={(e) => setCriarPonto(e.target.checked)}
            className="h-4 w-4 accent-acento"
          />
          Criar ponto de restauração antes
        </label>
        <div className="mt-4 flex flex-wrap justify-end gap-2">
          <button
            onClick={onCancelar}
            className="rounded-md border border-borda-controle bg-painel px-3 py-1.5 text-sm text-texto hover:bg-elevado"
          >
            Cancelar
          </button>
          <button
            onClick={() => onSimular(criarPonto, modo)}
            title="Mostra os comandos exatos e roda só a simulação do BCU; nada é alterado"
            className="rounded-md border border-borda-controle bg-painel px-3 py-1.5 text-sm text-texto hover:bg-elevado"
          >
            Simular (dry-run)
          </button>
          <button
            onClick={() => onDesinstalar(criarPonto, modo)}
            className="rounded-md bg-perigo px-3 py-1.5 text-sm font-medium text-sobre-solido hover:bg-perigo-hover"
          >
            Desinstalar
          </button>
        </div>
      </div>
    </div>
  );
}
