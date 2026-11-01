export function NotElevatedBanner() {
  return (
    <div className="mx-auto mt-6 max-w-3xl rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900">
      <p className="font-semibold">O app não está rodando como administrador.</p>
      <p className="mt-1 text-amber-800">
        Sem elevação, cada instalador pode pedir confirmação do UAC individualmente ou
        falhar. Feche o app e abra-o novamente com "Executar como administrador". Em
        desenvolvimento (<code>npm run tauri dev</code>), use um terminal elevado.
      </p>
    </div>
  );
}
