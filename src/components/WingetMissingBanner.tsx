import { openUrl } from "@tauri-apps/plugin-opener";

const STORE_LINK = "ms-windows-store://pdp/?productid=9NBLGGH4NNS1";
const WEB_LINK = "https://apps.microsoft.com/detail/9nblggh4nns1";

export function WingetMissingBanner({ detail }: { detail: string }) {
  return (
    <div className="mx-auto mt-6 max-w-3xl rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900">
      <p className="font-semibold">O winget não foi encontrado neste computador.</p>
      <p className="mt-1 text-amber-800">
        O winget (App Installer) é necessário para instalar aplicativos. Ele já vem
        pré-instalado no Windows 11 e na maioria das instalações atualizadas do Windows
        10. Instale-o pela Microsoft Store e reabra este aplicativo.
      </p>
      <div className="mt-3 flex flex-wrap gap-2">
        <button
          onClick={() => openUrl(STORE_LINK)}
          className="rounded-md bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-700"
        >
          Abrir App Installer na Microsoft Store
        </button>
        <button
          onClick={() => openUrl(WEB_LINK)}
          className="rounded-md border border-amber-400 px-3 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-100"
        >
          Abrir página web
        </button>
      </div>
      <p className="mt-2 break-all text-xs text-amber-700">Detalhe técnico: {detail}</p>
    </div>
  );
}
