import type {
  EtapaDesinstalacao,
  ModoDesinstalacao,
  PreparoDesinstalacao,
  ResultadoDesinstalacao,
} from "../types";

/** Em que ponto o fluxo está (estado só do frontend). */
export type FaseDesinstalacao =
  | { fase: "preparando" }
  | { fase: "simulado"; preparo: PreparoDesinstalacao }
  | { fase: "runtime_ausente"; mensagem: string; log: string }
  | { fase: "executando"; modo: ModoDesinstalacao }
  | { fase: "ponto_nao_criado"; motivo: string; modo: ModoDesinstalacao }
  | { fase: "concluido"; resultados: ResultadoDesinstalacao[]; log: string }
  | { fase: "erro"; erro: string };

const ROTULO_ETAPA: Record<EtapaDesinstalacao["etapa"], string> = {
  validacao: "Conferir seleção",
  runtime: ".NET 8 Desktop Runtime",
  bcu: "BCU",
  pre_checagem: "Simulação do BCU",
  ponto: "Ponto de restauração",
  bcu_aberto: "Janela do BCU",
  execucao: "Desinstalação direta pelo BCU",
  verificacao: "Conferência no registro",
};

const ICONE: Record<EtapaDesinstalacao["estado"], [string, string]> = {
  andamento: ["◌", "text-info-texto"],
  ok: ["✓", "text-sucesso-texto"],
  falha: ["✕", "text-erro-texto"],
  pulado: ["–", "text-suave"],
};

const TITULO: Record<FaseDesinstalacao["fase"], string> = {
  preparando: "Preparando a desinstalação...",
  simulado: "Simulação concluída (nada foi alterado)",
  runtime_ausente: "Falta o .NET 8 Desktop Runtime",
  executando: "Desinstalando pelo BCU...",
  ponto_nao_criado: "O ponto de restauração não foi criado",
  concluido: "Desinstalação conferida",
  erro: "A desinstalação foi interrompida",
};

const BOTAO = "rounded-controle border border-borda-controle bg-painel px-3 py-1.5 text-[13px] font-medium text-texto hover:bg-elevado";
// Texto sobre o âmbar é sempre `sobre-acento` (tinta), nunca branco.
const BOTAO_PRIMARIO =
  "rounded-controle bg-acento px-3 py-1.5 text-[13px] font-semibold text-sobre-acento hover:bg-acento-hover";

interface Props {
  estado: FaseDesinstalacao;
  etapas: EtapaDesinstalacao[];
  /** Resultados de "Verificar agora" enquanto a janela do BCU está aberta. */
  parciais: ResultadoDesinstalacao[];
  /** Última linha do BCU no modo direto (`uninstall-log`). */
  ultimaLinha: string | null;
  onFechar: () => void;
  onContinuarSemPonto: () => void;
  onVerificar: () => void;
  onInstalarRuntime: () => void;
}

export function PainelDesinstalacao({
  estado,
  etapas,
  parciais,
  ultimaLinha,
  onFechar,
  onContinuarSemPonto,
  onVerificar,
  onInstalarRuntime,
}: Props) {
  const ocupado = estado.fase === "preparando" || estado.fase === "executando";
  const pontoCriado = etapas.some((e) => e.etapa === "ponto" && e.estado === "ok");
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-sobreposicao px-4">
      <div role="dialog" aria-modal="true" className="max-h-[90vh] w-full max-w-xl overflow-y-auto rounded-painel border border-borda bg-painel p-5 shadow-md">
        <h2 className="text-base font-semibold text-texto" aria-live="polite">
          {TITULO[estado.fase]}
        </h2>

        <ul className="mt-3 space-y-1">
          {etapas.map((e) => (
            <li key={e.etapa} className="flex items-start gap-2 text-[13px]">
              <span className={`w-4 shrink-0 text-center ${ICONE[e.estado][1]}`}>{ICONE[e.estado][0]}</span>
              <span className="min-w-0">
                <span className="font-medium text-texto">{ROTULO_ETAPA[e.etapa]}</span>
                <span className="block break-words text-xs text-suave">{e.mensagem}</span>
              </span>
            </li>
          ))}
        </ul>

        {estado.fase === "executando" && estado.modo === "direto" && (
          <div className="mt-3 rounded-controle bg-info-fundo px-3 py-2 text-xs text-info-texto">
            <p>
              O BCU está desinstalando sem janela. Se aparecer a janela de algum desinstalador, deixe o
              BCU conduzi-la. Ao terminar, o Spawn relê o registro para conferir o que saiu.
            </p>
            {ultimaLinha && <p className="mt-1 truncate font-mono text-suave">{ultimaLinha}</p>}
          </div>
        )}
        {estado.fase === "executando" && estado.modo === "janela" && (
          <div className="mt-3 rounded-controle bg-info-fundo px-3 py-2 text-xs text-info-texto">
            <p className="font-medium">Na janela do BCU:</p>
            <ol className="mt-1 list-decimal space-y-0.5 pl-4">
              <li>Marque os apps da lista (o BCU só filtra, não marca).</li>
              <li>Clique em desinstalar e confirme.</li>
              <li>
                {pontoCriado
                  ? "Se o BCU oferecer criar um ponto de restauração, recuse: o Spawn já criou um."
                  : "Se o BCU oferecer criar um ponto de restauração, aceite: o Spawn não criou nenhum."}
              </li>
              <li>Revise os restos e remova só o que for claramente dos apps.</li>
            </ol>
            <p className="mt-1">
              Ao fechar a janela, o Spawn relê o registro para conferir o que saiu. Se ela fechar
              antes da hora, use "Verificar agora".
            </p>
          </div>
        )}
        {estado.fase === "executando" && parciais.length > 0 && <ListaDeResultados resultados={parciais} />}

        {estado.fase === "simulado" && <DetalhesDaSimulacao preparo={estado.preparo} />}

        {estado.fase === "runtime_ausente" && (
          <p className="mt-3 text-[13px] text-texto">
            {estado.mensagem} Ele pode ser instalado pelo winget na aba Instalar (o item já vem
            marcado). Depois, volte aqui e tente de novo.
          </p>
        )}

        {estado.fase === "ponto_nao_criado" && (
          <div className="mt-3 rounded-controle border border-aviso-borda bg-aviso-fundo px-3 py-2 text-[13px] text-aviso-texto">
            <p>{estado.motivo}</p>
            <p className="mt-1">
              Sem ponto de restauração, não haverá como desfazer pelo Windows. Continuar mesmo assim?
            </p>
          </div>
        )}

        {estado.fase === "concluido" && (
          <>
            <ListaDeResultados resultados={estado.resultados} />
            <p className="mt-2 break-all text-xs text-suave">
              Log: <span className="font-mono">{estado.log}</span>
            </p>
          </>
        )}

        {estado.fase === "erro" && (
          <p className="mt-3 whitespace-pre-line break-words rounded-controle border border-erro-borda bg-erro-fundo px-3 py-2 text-[13px] text-erro-texto">
            {estado.erro}
          </p>
        )}

        <div className="mt-4 flex flex-wrap justify-end gap-2">
          {estado.fase === "ponto_nao_criado" && (
            <button onClick={onContinuarSemPonto} className={BOTAO}>
              Continuar sem ponto
            </button>
          )}
          {(estado.fase === "executando" || estado.fase === "concluido") && (
            <button onClick={onVerificar} className={BOTAO}>
              {estado.fase === "executando" ? "Verificar agora" : "Verificar novamente"}
            </button>
          )}
          {estado.fase === "runtime_ausente" && (
            <button onClick={onInstalarRuntime} className={BOTAO_PRIMARIO}>
              Ir para a instalação do .NET 8
            </button>
          )}
          {!ocupado && (
            <button onClick={onFechar} className={BOTAO_PRIMARIO}>
              {estado.fase === "ponto_nao_criado" ? "Cancelar" : "Fechar"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

function ListaDeResultados({ resultados }: { resultados: ResultadoDesinstalacao[] }) {
  return (
    <ul className="mt-3 divide-y divide-divisor rounded-controle border border-borda text-[13px]">
      {resultados.map((r) => (
        <li key={r.id} className="flex justify-between gap-2 px-2.5 py-1.5">
          <span className="min-w-0 truncate text-texto">{r.nome}</span>
          <span className={`shrink-0 text-xs font-medium ${r.removido ? "text-sucesso-texto" : "text-erro-texto"}`}>
            {r.removido ? "✓ Removido" : "✕ Ainda instalado"}
          </span>
        </li>
      ))}
    </ul>
  );
}

function DetalhesDaSimulacao({ preparo }: { preparo: PreparoDesinstalacao }) {
  return (
    <div className="mt-3 space-y-2 text-[13px] text-texto">
      <p className="font-medium">
        {preparo.modo === "direto"
          ? "Modo direto: o BCU desinstala sem janela e sem limpar restos."
          : "Modo janela: o BCU abre filtrado, e a desinstalação e os restos ficam com você."}
      </p>
      <p>
        {preparo.pre_checagem ??
          "A simulação do BCU não rodou porque o BCU ainda não foi baixado nesta máquina."}
      </p>
      {preparo.download_pendente && (
        <p className="break-words text-xs text-suave">Na desinstalação real: {preparo.download_pendente}</p>
      )}
      <ul className="rounded-controle border border-borda p-2 text-xs">
        {preparo.apps.map((a) => (
          <li key={a.id} className="truncate">
            {a.nome}
            {a.nome_no_bcu && a.nome_no_bcu !== a.nome && (
              <span className="text-suave"> (no BCU: {a.nome_no_bcu})</span>
            )}
            {a.forcado && <span className="text-erro-texto"> · protegido, forçado</span>}
          </li>
        ))}
      </ul>
      <p className="font-medium">Comandos que seriam executados, na ordem:</p>
      <ol className="list-decimal space-y-1 pl-5">
        {preparo.comandos.map((c, i) => (
          <li key={i} className="break-all font-mono text-xs text-suave">
            {c}
          </li>
        ))}
      </ol>
      <p className="break-all text-xs text-suave">
        Lista do BCU: <span className="font-mono">{preparo.bcul}</span>
      </p>
      <p className="break-all text-xs text-suave">
        Log: <span className="font-mono">{preparo.log}</span>
      </p>
    </div>
  );
}
