export function NotElevatedBanner() {
  return (
    <div role="status" className="shrink-0 border-b border-aviso-borda bg-aviso-fundo px-4 py-2 text-[13px] text-aviso-texto">
      <p className="font-semibold">O app não está rodando como administrador.</p>
      <p className="mt-0.5">
        Sem elevação, cada instalador pode pedir confirmação do UAC individualmente ou
        falhar. Feche o app e abra-o novamente com "Executar como administrador". Em
        desenvolvimento (<code className="font-mono text-xs">npm run tauri dev</code>), use um terminal elevado.
      </p>
    </div>
  );
}
