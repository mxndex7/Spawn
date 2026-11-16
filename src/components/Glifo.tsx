import glifos from "../assets/icones/glifos.json";

// Glifos Lucide de src/assets/icones/lucide, gerados por `npm run catalogo:icones` (nunca editados
// à mão). `no-inline` faz cada um sair como arquivo ('self' na CSP) em vez de ir para o bundle.
const ARQUIVOS = import.meta.glob<string>("../assets/icones/lucide/*.svg", {
  eager: true,
  query: "?no-inline",
  import: "default",
});

const GLIFO_DA_CATEGORIA: Record<string, string> = glifos.categorias;

/** Chave especial para o glifo da busca no winget (pacote). */
export const GLIFO_BUSCA = "__busca__";

/** URL do glifo da categoria; fora do catálogo (busca, "Adicionados da busca") usa o de pacote. */
function urlDoGlifo(categoria: string): string | undefined {
  const nome = GLIFO_DA_CATEGORIA[categoria] ?? glifos.busca;
  return ARQUIVOS[`../assets/icones/lucide/${nome}.svg`];
}

interface Props {
  categoria: string;
  /** Tamanho (classes h-/w-); a cor vem do texto (`currentColor`). */
  className?: string;
}

/**
 * Glifo monocromático na cor do texto. O SVG gerado tem traço branco fixo, então vira máscara
 * (`.glifo` em index.css). O `style` é aplicado pelo React via CSSOM, permitido pela CSP, e o
 * `mask-image` cai em `img-src 'self'`. Decorativo.
 */
export function Glifo({ categoria, className = "h-4 w-4" }: Props) {
  const url = urlDoGlifo(categoria);
  if (!url) return null;
  const mascara = `url("${url}")`;
  return (
    <span
      aria-hidden
      className={`glifo shrink-0 ${className}`}
      style={{ maskImage: mascara, WebkitMaskImage: mascara }}
    />
  );
}
