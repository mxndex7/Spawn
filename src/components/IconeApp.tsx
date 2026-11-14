import glifos from "../assets/icones/glifos.json";

// SVGs de src/assets/icones, gerados por `npm run catalogo:icones` (nunca editados à mão).
// `no-inline` faz cada um sair como arquivo ('self' na CSP) em vez de ir para dentro do bundle.
const ARQUIVOS = import.meta.glob<string>("../assets/icones/**/*.svg", {
  eager: true,
  query: "?no-inline",
  import: "default",
});

const GLIFO_DA_CATEGORIA: Record<string, string> = glifos.categorias;

function arquivo(pasta: string, nome: string): string | undefined {
  return ARQUIVOS[`../assets/icones/${pasta}/${nome}.svg`];
}

// Anel de 1 px translúcido na cor do texto: escuro no tema claro, claro no escuro. É o que
// separa do fundo um ícone branco (tema claro) ou preto (tema escuro, ex.: GitHub e Cursor).
const QUADRADO = "h-8 w-8 shrink-0 rounded-md outline outline-1 -outline-offset-1 outline-texto/25";

interface Props {
  /** `si:<slug>` ou `logos:<nome>` do catálogo; ausente = sem ícone de marca. */
  icone?: string;
  /** Nome da categoria: escolhe o glifo quando não há ícone de marca. */
  categoria: string;
  /** Cor da categoria (fundo do glifo). */
  cor: string;
}

/** Ícone de 32 px do app: o da marca ou, na falta, o glifo da categoria. Decorativo. */
export function IconeApp({ icone, categoria, cor }: Props) {
  const [fonte, nome] = icone?.split(":") ?? [];
  const marca = fonte && nome ? arquivo(fonte, nome) : undefined;
  if (marca) {
    return <img src={marca} alt="" aria-hidden className={QUADRADO} />;
  }
  // Fora das categorias do catálogo (apps adicionados pela busca do winget): glifo de pacote.
  const glifo = arquivo("lucide", GLIFO_DA_CATEGORIA[categoria] ?? glifos.busca);
  return (
    <span aria-hidden className={`flex items-center justify-center ${QUADRADO}`} style={{ backgroundColor: cor }}>
      {glifo && <img src={glifo} alt="" className="h-[18px] w-[18px]" />}
    </span>
  );
}
