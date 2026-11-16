import type { AppEntry, InstallProgressEvent } from "../types";

const STATUS: Record<InstallProgressEvent["status"], [string, string]> = {
  installing: ["Instalando", "text-texto"],
  success: ["Instalado", "text-sucesso-texto"],
  failed: ["Falhou", "text-erro-texto"],
  skipped: ["Já instalado", "text-suave"],
};

const LINK =
  "text-left text-xs font-medium text-suave hover:text-texto disabled:cursor-not-allowed disabled:text-texto-desabilitado";
const NUMERO = "w-6 shrink-0 text-right font-mono text-xs tabular-nums text-suave";

interface Props {
  /** Apps marcados, na ordem de instalação (ordem de inserção do `Set` de seleção). */
  escolhidos: AppEntry[];
  /** Itens da instalação em curso ou concluída; null = editando a fila. */
  progresso: InstallProgressEvent[] | null;
  instalando: boolean;
  podeInstalar: boolean;
  onRemover: (id: string) => void;
  onLimpar: () => void;
  onInstalar: () => void;
  onFecharProgresso: () => void;
  onSalvar: () => void;
  onCarregar: () => void;
  onExportar: () => void;
}

/** Coluna da direita: edita a fila e, durante a instalação, mostra o progresso no lugar dela. */
export function Fila(props: Props) {
  if (props.progresso) return <Progresso {...props} itens={props.progresso} />;
  const { escolhidos } = props;
  const vazia = escolhidos.length === 0;
  return (
    <aside aria-label="Fila de instalação" className="flex h-full flex-col">
      <div className="flex items-baseline justify-between px-4 pb-2 pt-4">
        <h2 className="text-base font-semibold text-texto">Fila</h2>
        {!vazia && (
          <button type="button" onClick={props.onLimpar} className={LINK}>
            Limpar
          </button>
        )}
      </div>
      {vazia ? (
        <p className="px-4 text-[13px] leading-relaxed text-suave">
          Marque apps na lista. Eles são instalados na ordem em que você marca.
        </p>
      ) : (
        <ol className="min-h-0 flex-1 overflow-y-auto px-2">
          {escolhidos.map((app, i) => (
            <li key={app.id} className="group flex items-center gap-2 px-2 py-1.5 hover:bg-sutil">
              <span className={NUMERO}>{i + 1}</span>
              <span className="min-w-0 flex-1 truncate text-[13px] text-texto" title={app.nome}>
                {app.nome}
              </span>
              <button
                type="button"
                onClick={() => props.onRemover(app.id)}
                aria-label={`Tirar ${app.nome} da fila`}
                title="Tirar da fila"
                className="shrink-0 px-1 text-xs text-suave opacity-0 hover:text-texto focus-visible:opacity-100 group-hover:opacity-100"
              >
                ✕
              </button>
            </li>
          ))}
        </ol>
      )}
      <div className="mt-auto border-t border-borda p-4">
        <button
          type="button"
          onClick={props.onInstalar}
          disabled={!props.podeInstalar || vazia}
          className="w-full rounded-controle bg-acento px-3 py-2 font-semibold text-sobre-acento transition-colors hover:bg-acento-hover disabled:cursor-not-allowed disabled:bg-desabilitado disabled:text-texto-desabilitado"
        >
          {vazia ? "Instalar" : `Instalar ${escolhidos.length} app${escolhidos.length === 1 ? "" : "s"}`}
        </button>
        <div className="mt-3 grid grid-cols-2 gap-y-1.5">
          <button type="button" onClick={props.onSalvar} disabled={vazia} className={LINK}>
            Salvar perfil
          </button>
          <button type="button" onClick={props.onCarregar} className={LINK}>
            Carregar perfil
          </button>
          <button type="button" onClick={props.onExportar} disabled={vazia} className={`${LINK} col-span-2`}>
            Exportar para winget import
          </button>
        </div>
      </div>
    </aside>
  );
}

function Progresso({ itens, instalando, onFecharProgresso }: Props & { itens: InstallProgressEvent[] }) {
  const total = itens.length;
  const feitos = itens.filter((i) => i.status !== "installing").length;
  const falhas = itens.filter((i) => i.status === "failed").length;
  const instalados = itens.filter((i) => i.status === "success").length;
  const reiniciar = itens.some((i) => i.reboot_required);
  // O backend instala em sequência: o primeiro "installing" é o atual; os seguintes aguardam.
  const atual = instalando ? itens.findIndex((i) => i.status === "installing") : -1;

  function rotulo(item: InstallProgressEvent, i: number): [string, string] {
    if (item.status !== "installing") return STATUS[item.status];
    if (i === atual) return STATUS.installing;
    // Terminou com o item ainda pendente: o `install_apps` falhou antes de chegar nele.
    if (!instalando) return ["Interrompido", "text-erro-texto"];
    return ["Aguardando", "text-texto-desabilitado"];
  }

  return (
    <aside aria-label="Instalação" className="flex h-full flex-col">
      <div className="px-4 pb-3 pt-4">
        <h2 className="text-base font-semibold text-texto" aria-live="polite">
          {instalando ? `Instalando ${Math.min(feitos + 1, total)} de ${total}` : "Instalação concluída"}
        </h2>
        <div
          className="mt-2 h-1 w-full overflow-hidden bg-sutil"
          role="progressbar"
          aria-label="Progresso da instalação"
          aria-valuemin={0}
          aria-valuemax={total}
          aria-valuenow={feitos}
        >
          <div
            className="h-full bg-acento transition-[width] duration-300"
            style={{ width: `${total ? (feitos / total) * 100 : 0}%` }}
          />
        </div>
        {!instalando && (
          <p className="mt-2 text-[13px] text-suave">
            {instalados} instalado{instalados === 1 ? "" : "s"}
            {falhas > 0 && `, ${falhas} com falha`}
          </p>
        )}
      </div>
      <ol className="min-h-0 flex-1 overflow-y-auto px-2">
        {itens.map((item, i) => {
          const [texto, cor] = rotulo(item, i);
          const corrente = i === atual;
          const aguardando = texto === "Aguardando";
          const linha = item.log ?? item.message;
          return (
            <li
              key={item.id}
              title={item.message}
              className={`border-l-2 px-2 py-1.5 ${corrente ? "border-l-acento-borda bg-acento-fundo" : "border-l-transparent"}`}
            >
              <div className="flex items-center gap-2">
                <span className={NUMERO}>{i + 1}</span>
                <span className={`min-w-0 flex-1 truncate text-[13px] ${aguardando ? "text-suave" : "text-texto"}`}>
                  {item.name}
                </span>
                <span className={`shrink-0 text-xs font-medium ${cor}`}>{texto}</span>
              </div>
              {corrente && linha && (
                <p className="ml-8 mt-0.5 truncate font-mono text-[11px] text-suave" title={linha}>
                  {linha}
                </p>
              )}
              {item.reboot_required && <p className="ml-8 mt-0.5 text-xs text-aviso-texto">Reinicie para concluir</p>}
            </li>
          );
        })}
      </ol>
      {!instalando && (
        <div className="border-t border-borda p-4">
          {reiniciar && (
            <p className="mb-3 text-[13px] text-aviso-texto">
              Alguns apps só terminam de instalar depois de reiniciar o Windows.
            </p>
          )}
          <button
            type="button"
            onClick={onFecharProgresso}
            className="w-full rounded-controle border border-borda-controle bg-painel px-3 py-2 font-medium text-texto hover:bg-elevado"
          >
            Voltar à seleção
          </button>
        </div>
      )}
    </aside>
  );
}
