"""Gera os SVGs finais da marca Spawn (conceito A, "spawn()").

Construção: símbolo e wordmark feitos só com primitivas (retângulos, setores de anel/elipse,
paralelogramos) em paths com regra nonzero: contornos em sentido horário, furos em anti-horário.
Sem fontes, imagens, filtros ou clip-paths.
Uso: python build_brand.py  (escreve os SVGs ao lado deste arquivo)
"""
import math
import os
import sys

OUT = os.path.dirname(os.path.abspath(__file__))

AMBAR = "#F2B705"     # símbolo (quadrado nos dois temas; anel no escuro, no ícone e no favicon)
TINTA = "#0E1014"     # wordmark e anel no tema claro
OFFWHITE = "#F2F3F5"  # wordmark no tema escuro


def num(v):
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


class Pen:
    """Acumula subpaths; aplica escala e deslocamento direto nas coordenadas (sem transform)."""

    def __init__(self, s=1.0, ox=0.0, oy=0.0):
        self.s, self.ox, self.oy, self.d = s, ox, oy, []

    def p(self, x, y):
        return f"{num(self.ox + x * self.s)} {num(self.oy + y * self.s)}"

    def r(self, v):
        return num(v * self.s)

    def poly(self, pts):  # pontos em sentido horário (tela)
        self.d.append("M" + " L".join(self.p(x, y) for x, y in pts) + " Z")

    def rect(self, x, y, w, h):
        self.poly([(x, y), (x + w, y), (x + w, y + h), (x, y + h)])

    def ellipse(self, cx, cy, rx, ry, cw=True):
        sw = 1 if cw else 0
        a = f"A{self.r(rx)} {self.r(ry)} 0 0 {sw}"
        self.d.append(f"M{self.p(cx - rx, cy)} {a} {self.p(cx + rx, cy)} {a} {self.p(cx - rx, cy)} Z")

    def ring(self, cx, cy, R, t):
        self.ellipse(cx, cy, R, R, True)
        self.ellipse(cx, cy, R - t, R - t, False)

    def sector(self, cx, cy, rx, ry, t, a1, a2):
        """Setor de anel elíptico de a1 a a2 graus (ângulo paramétrico de tela, crescente = horário)."""
        ix, iy = rx - t, ry - t

        def pt(ex, ey, a):
            return cx + ex * math.cos(math.radians(a)), cy + ey * math.sin(math.radians(a))

        lg = 1 if (a2 - a1) > 180 else 0
        x1, y1 = pt(rx, ry, a1)
        x2, y2 = pt(rx, ry, a2)
        x3, y3 = pt(ix, iy, a2)
        x4, y4 = pt(ix, iy, a1)
        self.d.append(
            f"M{self.p(x1, y1)} A{self.r(rx)} {self.r(ry)} 0 {lg} 1 {self.p(x2, y2)} "
            f"L{self.p(x3, y3)} A{self.r(ix)} {self.r(iy)} 0 {lg} 0 {self.p(x4, y4)} Z"
        )

    def split_ring(self, cx, cy, R, t, g):
        """Anel cortado por duas fendas verticais de largura g (topo e base): dois parênteses."""
        r, hx = R - t, g / 2
        yo, yi = math.sqrt(R * R - hx * hx), math.sqrt(r * r - hx * hx)
        a = f"A{self.r(R)} {self.r(R)} 0 0 1"
        b = f"A{self.r(r)} {self.r(r)} 0 0 0"
        xl, xr = cx - hx, cx + hx
        # metade esquerda: base -> esquerda -> topo; metade direita: topo -> direita -> base
        self.d.append(f"M{self.p(xl, cy + yo)} {a} {self.p(xl, cy - yo)} L{self.p(xl, cy - yi)} {b} {self.p(xl, cy + yi)} Z")
        self.d.append(f"M{self.p(xr, cy - yo)} {a} {self.p(xr, cy + yo)} L{self.p(xr, cy + yi)} {b} {self.p(xr, cy - yi)} Z")

    def data(self):
        return " ".join(self.d)


# ---------- símbolo (canvas 256, unidade de grade 16 = 1 px em 16 px) ----------
RING_R, RING_T, GAP, SQ = 112, 32, 32, 64


def symbol(ring, square):
    """Anel aberto em dois parênteses + quadrado sólido central. Bordas na grade de 16.
    Anel e quadrado em canetas separadas: no tema claro o anel é tinta e o quadrado âmbar."""
    ring.split_ring(128, 128, RING_R, RING_T, GAP)
    square.rect(128 - SQ / 2, 128 - SQ / 2, SQ, SQ)


# ---------- wordmark "spawn" (unidades próprias) ----------
XH, ST, DESC = 104, 24, 44  # altura-x, haste, descendente
ANG = 15                    # pernas do w, graus a partir da vertical
OV = 2                      # overshoot das formas redondas
S_RX = 38                   # meia-largura do s (elíptico, mais largo que um s circular)
KERN = {"sp": 16, "pa": 14, "aw": 8, "wn": 10}


def wordmark(pen, x, base):
    T = base - XH
    # s: dois setores elípticos empilhados que compartilham a espinha
    ry = (XH + 2 * OV + ST) / 4
    pen.sector(x + S_RX, T - OV + ry, S_RX, ry, ST, 90, 342)
    pen.sector(x + S_RX, base + OV - ry, S_RX, ry, ST, 270, 522)
    x += 2 * S_RX + KERN["sp"]
    # p: bojo circular + haste com descendente
    R = XH / 2 + OV
    pen.ring(x + R, T + XH / 2, R, ST)
    pen.rect(x, T, ST, XH + DESC)
    x += 2 * R + KERN["pa"]
    # a: bojo circular + haste à direita
    pen.ring(x + R, T + XH / 2, R, ST)
    pen.rect(x + 2 * R - ST, T, ST, XH)
    x += 2 * R + KERN["aw"]
    # w: quatro pernas a 15°, vértices planos
    tx = ST / math.cos(math.radians(ANG))
    dx = XH * math.tan(math.radians(ANG))
    c = [x + tx / 2 + i * dx for i in range(5)]
    for top, bot in ((c[0], c[1]), (c[2], c[1]), (c[2], c[3]), (c[4], c[3])):
        pen.poly([(top - tx / 2, T), (top + tx / 2, T), (bot + tx / 2, base), (bot - tx / 2, base)])
    x += 4 * dx + tx + KERN["wn"]
    # n: haste + arco + haste
    n = 100
    pen.rect(x, T, ST, XH)
    pen.sector(x + n / 2, T + n / 2, n / 2, n / 2, ST, 180, 360)
    pen.rect(x + n - ST, T + n / 2, ST, XH - n / 2)
    return x + n


# ---------- lockup horizontal (altura 256) ----------
SYM_SCALE = 0.75             # símbolo de 192 no lockup (desenho de 168)
WM_SCALE = 84 / XH           # altura-x de 84 = metade do desenho do símbolo
LOCK_GAP = 28                # da borda do canvas do símbolo ao s


def lockup_paths():
    pad = (128 - RING_R) * SYM_SCALE  # respiro lateral igual ao do símbolo
    ring = Pen(SYM_SCALE, 0, 128 - 128 * SYM_SCALE)
    square = Pen(SYM_SCALE, 0, 128 - 128 * SYM_SCALE)
    symbol(ring, square)
    wx = 256 * SYM_SCALE + LOCK_GAP
    base = 128 + 84 / 2  # altura-x centrada no centro do símbolo
    wm = Pen(WM_SCALE, wx, base - XH * WM_SCALE)
    end = wordmark(wm, 0, XH)
    width = math.ceil(wx + end * WM_SCALE + pad)
    return ring.data(), square.data(), wm.data(), width


def svg(w, h, title, body):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {num(w)} {num(h)}" '
        f'width="{num(w)}" height="{num(h)}" role="img" aria-labelledby="title">'
        f'<title id="title">{title}</title>{body}</svg>\n'
    )


def write(name, content):
    with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(content)


def symbol_paths(ring_d, ring_cor, square_d, square_cor):
    return (f'<g id="symbol"><path id="ring" fill="{ring_cor}" d="{ring_d}"/>'
            f'<path id="square" fill="{square_cor}" d="{square_d}"/></g>')


def build():
    ring, square = Pen(), Pen()
    symbol(ring, square)
    write("spawn-symbol.svg", svg(256, 256, "Spawn", symbol_paths(ring.data(), AMBAR, square.data(), AMBAR)))
    r_d, q_d, w_d, width = lockup_paths()
    # (tema, cor do anel, cor do wordmark); o quadrado é âmbar nos dois temas
    for nome, anel, cor in (("light", TINTA, TINTA), ("dark", AMBAR, OFFWHITE)):
        body = symbol_paths(r_d, anel, q_d, AMBAR) + f'<path id="wordmark" fill="{cor}" d="{w_d}"/>'
        write(f"spawn-logo-{nome}.svg", svg(width, 256, "Spawn", body))
    return width


if __name__ == "__main__":
    w = build()
    print(f"ok: spawn-symbol.svg, spawn-logo-light.svg, spawn-logo-dark.svg (lockup {w}x256)")
    sys.exit(0)
