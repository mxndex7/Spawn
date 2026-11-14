// Aplica o tema antes do primeiro desenho da página, para não piscar o tema errado.
// Arquivo externo (e não <script> inline) porque a CSP de release não tem 'unsafe-inline'.
// A mesma regra está em src/tema.ts; mantenha os dois iguais (chave e valores).
(function () {
  var preferencia = "sistema";
  try {
    var salvo = window.localStorage.getItem("spawn-tema");
    if (salvo === "claro" || salvo === "escuro" || salvo === "sistema") preferencia = salvo;
  } catch (e) {
    // Sem storage: segue o sistema.
  }
  var escuro = preferencia === "escuro";
  if (preferencia === "sistema") {
    try {
      escuro = window.matchMedia("(prefers-color-scheme: dark)").matches;
    } catch (e) {
      escuro = false;
    }
  }
  document.documentElement.classList.toggle("dark", escuro);
})();
