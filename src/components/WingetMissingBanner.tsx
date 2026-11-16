import { openUrl } from "@tauri-apps/plugin-opener";

const STORE_LINK = "ms-windows-store://pdp/?productid=9NBLGGH4NNS1";
const WEB_LINK = "https://apps.microsoft.com/detail/9nblggh4nns1";

export function WingetMissingBanner({ detail }: { detail: string }) {
  return (
    <div role="alert" className="shrink-0 border-b border-aviso-borda bg-aviso-fundo px-4 py-3 text-[13px] text-aviso-texto">
      <p className="font-semibold">O winget não foi encontrado neste computador.</p>
      <p className="mt-0.5">
        O winget (App Installer) é necessário para instalar aplicativos. Ele já vem
        pré-instalado no Windows 11 e na maioria das instalações atualizadas do Windows
        10. Instale-o pela Microsoft Store e reabra este aplicativo.
      </p>
      <div className="mt-3 flex flex-wrap gap-2">
        <button
          onClick={() => openUrl(STORE_LINK)}
          className="rounded-controle bg-aviso-solido px-3 py-1.5 text-xs font-medium text-sobre-solido hover:bg-aviso-solido-hover"
        >
          Abrir App Installer na Microsoft Store
        </button>
        <button
          onClick={() => openUrl(WEB_LINK)}
          className="rounded-controle border border-aviso-texto px-3 py-1.5 text-xs font-medium text-aviso-texto hover:bg-aviso-fundo-forte"
        >
          Abrir página web
        </button>
      </div>
      <p className="mt-2 break-all text-xs">
        Detalhe técnico: <span className="font-mono">{detail}</span>
      </p>
    </div>
  );
}
