import { useEffect, useState } from "react";

// A aplicação inicial (antes do React) fica em public/tema.js, com a mesma chave e valores.
export type PreferenciaTema = "claro" | "escuro" | "sistema";

const CHAVE = "spawn-tema";
const CONSULTA_ESCURO = "(prefers-color-scheme: dark)";

function valida(valor: unknown): valor is PreferenciaTema {
  return valor === "claro" || valor === "escuro" || valor === "sistema";
}

/** Preferência salva; sem storage (ou valor inválido), "sistema". */
function lerPreferencia(): PreferenciaTema {
  try {
    const salvo = window.localStorage.getItem(CHAVE);
    if (valida(salvo)) return salvo;
  } catch {
    // Storage indisponível: segue o sistema.
  }
  return "sistema";
}

function gravarPreferencia(preferencia: PreferenciaTema) {
  try {
    window.localStorage.setItem(CHAVE, preferencia);
  } catch {
    // Sem storage a escolha vale só até fechar o app.
  }
}

function sistemaEscuro(): boolean {
  try {
    return window.matchMedia(CONSULTA_ESCURO).matches;
  } catch {
    return false;
  }
}

function aplicar(escuro: boolean) {
  document.documentElement.classList.toggle("dark", escuro);
}

/** Preferência de tema: aplica a classe `dark` em <html> e acompanha o Windows em "sistema". */
export function useTema(): [PreferenciaTema, (p: PreferenciaTema) => void] {
  const [preferencia, setPreferencia] = useState<PreferenciaTema>(lerPreferencia);

  useEffect(() => {
    if (preferencia !== "sistema") {
      aplicar(preferencia === "escuro");
      return;
    }
    aplicar(sistemaEscuro());
    let consulta: MediaQueryList;
    try {
      consulta = window.matchMedia(CONSULTA_ESCURO);
    } catch {
      return;
    }
    const aoMudar = (e: MediaQueryListEvent) => aplicar(e.matches);
    consulta.addEventListener("change", aoMudar);
    return () => consulta.removeEventListener("change", aoMudar);
  }, [preferencia]);

  function escolher(p: PreferenciaTema) {
    gravarPreferencia(p);
    setPreferencia(p);
  }

  return [preferencia, escolher];
}
