import { Glifo } from "./Glifo";

// Ícones de marca de src/assets/icones/{si,logos}, gerados por `npm run catalogo:icones` (nunca
// editados à mão). `no-inline` faz cada um sair como arquivo ('self' na CSP).
const ARQUIVOS = import.meta.glob<string>("../assets/icones/{si,logos}/*.svg", {
  eager: true,
  query: "?no-inline",
  import: "default",
});

// Anel de 1 px translúcido na cor do texto: separa do fundo um ícone branco (tema claro) ou
// preto (tema escuro, ex.: GitHub e Cursor).
const QUADRADO = "h-6 w-6 shrink-0 rounded-[4px] outline outline-1 -outline-offset-1 outline-texto/15";

interface Props {
  /** `si:<slug>` ou `logos:<nome>` do catálogo; ausente = sem ícone de marca. */
  icone?: string;
  /** Nome da categoria: escolhe o glifo quando não há ícone de marca. */
  categoria: string;
}

/** Ícone de 24 px do app: o da marca ou, na falta, o glifo da categoria num quadrado neutro. Decorativo. */
export function IconeApp({ icone, categoria }: Props) {
  const [fonte, nome] = icone?.split(":") ?? [];
  const marca = fonte && nome ? ARQUIVOS[`../assets/icones/${fonte}/${nome}.svg`] : undefined;
  if (marca) return <img src={marca} alt="" aria-hidden className={QUADRADO} />;
  return (
    <span aria-hidden className={`flex items-center justify-center bg-sutil text-suave ${QUADRADO}`}>
      <Glifo categoria={categoria} className="h-3.5 w-3.5" />
    </span>
  );
}
