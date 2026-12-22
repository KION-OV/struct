"""Unabhängige Ritz-Gegenrechnung für NIST CF2 vor der Brandeinwirkung.

Nur NumPy. Keine STRUCT-Netze, -Koordinaten, -Steifigkeiten, -Lastverteilung
oder -Ergebnisse. Die Prüfstelle wird erst nach der Lösung ausgewertet.
Kinematik und Grenzen siehe docs/Gebaeudevergleich.md.
"""
import os
os.environ["OPENBLAS_NUM_THREADS"] = "1"
os.environ["OMP_NUM_THREADS"] = "1"
import argparse
import hashlib
import json
from functools import lru_cache
from pathlib import Path
import numpy as np
from numpy.polynomial.legendre import leggauss

FT = 0.3048
INCH = FT / 12
H = 3.25 * INCH
E = 2.0e8  # kN/m²
G = E / 2.6
OFFSET = (15.88 / 2 + 3.0) * INCH + H / 2
# Tabellierte Fläche und I(stark), daneben Maße für den Torsionsansatz.
# inch², inch^4, h, tw, b, tf, inch. Nucor-Yamato S. 27, 29, 31 und 33.
TYP = {"Lang": (9.12, 375, 15.88, 0.275, 5.525, 0.440),
       "Kurz": (6.49, 199, 13.74, 0.230, 5.000, 0.335),
       "Rand": (7.68, 301, 15.69, 0.250, 5.500, 0.345),
       "Quer": (10.3, 510, 17.70, 0.300, 6.000, 0.425)}
# Hermite links außen, linke Ableitung, rechts außen, rechte Ableitung.
HERM = np.array([[1., 0, -3, 2], [0., 1, -2, 1],
                 [0., 0, 3, -2], [0., 0, -1, 1]])
LAGR = np.array([[1., -3, 2], [0., 4, -4], [0., -1, 2]])
AB, WT = (v / 2 for v in leggauss(4))
RULE = list(zip(AB + .5, WT))


def ansatz(x, h):
    # Wert, erste und zweite Ableitung in m.
    w = (np.array([1, h, 1, h])[:, None] * HERM) @ np.array(
        [[1., 0., 0.], [x, 1., 0.], [x*x, 2*x, 2.], [x**3, 3*x*x, 6*x]])
    u = LAGR @ np.array([[1., 0.], [x, 1.], [x*x, 2*x]])
    return (w / [1., h, h*h]).T, (u / [1., h]).T


def basis(r, s, dx, dy):
    # Reihenfolge 16 Hermite- und je 9 Membranfreiheitsgrade.
    x, u = ansatz(r, dx)
    y, v = ansatz(s, dy)
    a = np.zeros((10, 34))
    for k, (i, j) in enumerate([(0, 0), (1, 0), (0, 1), (2, 0), (0, 2), (1, 1)]):
        a[k, :16] = np.outer(x[i], y[j]).ravel()
    for k in (0, 1):
        a[6 + 2*k, 16+9*k:25+9*k] = np.outer(u[1], v[0]).ravel()
        a[7 + 2*k, 16+9*k:25+9*k] = np.outer(u[0], v[1]).ravel()
    return a


@lru_cache(maxsize=256)
def feld(dx, dy, ec, rippen):
    nu = 0.2
    d = ec / (1 - nu**2) * np.array([[1., nu, 0], [nu, 1., 0], [0., 0, .5*(1.-nu)]])
    ke = np.zeros((34, 34))
    for r, wr in RULE:
        for s, ws in RULE:
            _, _, _, xx, yy, xy, ux, uy, vx, vy = basis(r, s, dx, dy)
            b = np.array([xx, yy, 2*xy])
            a = np.array([ux, vy, uy+vx])
            ke += (a.T @ d @ a * H + b.T @ d @ b * H**3/12) * wr * ws * dx * dy
    for richtung, ort, profil in rippen:
        area, inertia, h, tw, b, tf = TYP[profil]
        j = (2*b*tf**3 + (h-2*tf)*tw**3) / 3 * INCH**4
        for t, w in RULE:
            r, s = (t, ort) if richtung == "x" else (ort, t)
            _, _, _, xx, yy, xy, ux, _, _, vy = basis(r, s, dx, dy)
            k, u, dl = (xx, ux, dx) if richtung == "x" else (yy, vy, dy)
            eps = u + OFFSET*k
            ke += (E*area*INCH**2 * np.outer(eps, eps)
                   + E*inertia*INCH**4 * np.outer(k, k)
                   + G*j * np.outer(xy, xy)) * dl * w
    return ke


def folge(punkte, teilung):
    a = [punkte[0]]
    for ende, anzahl in zip(punkte[1:], teilung):
        a.extend(np.linspace(a[-1], ende, anzahl + 1)[1:])
    return np.array(a) * FT


def loesen(daten, stufe):
    # Jede x-Linie fasst die Hermite-Parameter und u,v an Eck- und
    # Zwischenpunkten. Die inneren u,v-Linien werden streifenweise kondensiert.
    x = folge([-14, 0, 30, 44], [3*stufe, 6*stufe, 3*stufe])
    y = folge([0, 10, 20, 27, 34], [2*stufe]*4)
    nx, ny = len(x), len(y)
    m = 2*ny-1
    n = 4*ny+2*m
    a = [np.zeros((n, n)) for _ in x]
    b = []
    rhs = np.zeros((nx, n, len(daten["stufen"])))
    mxy = np.zeros((3, len(daten["stufen"])))
    for i, dx in enumerate(np.diff(x)):
        k = np.zeros((2*n+2*m, 2*n+2*m))
        for j, dy in enumerate(np.diff(y)):
            rippen = []
            if j % (2*stufe) == 0:
                rippen.append(("x", 0., "Lang" if 3*stufe <= i < 9*stufe else "Kurz"))
            if j == ny - 2:
                rippen.append(("x", 1., "Lang" if 3*stufe <= i < 9*stufe else "Kurz"))
            if i in (0, 3*stufe, 9*stufe):
                rippen.append(("y", 0., "Rand" if i == 0 else "Quer"))
            if i == nx - 2:
                rippen.append(("y", 1., "Rand"))
            ec = 25.3e6 if 3*stufe <= i < 9*stufe and j < 4*stufe else 24.9e6
            idx = [ix*n + 4*(j+iy) + 2*rx+ry
                   for ix in range(2) for rx in range(2)
                   for iy in range(2) for ry in range(2)]
            idx += [of + h*m + (2*j+iy) for h in range(2)
                    for of in (4*ny, 2*n, n+4*ny) for iy in range(3)]
            k[np.ix_(idx, idx)] += feld(round(dx, 10), round(dy, 10), ec, tuple(rippen))
        r = 2*n
        k = k[:r, :r] - k[:r, r:] @ np.linalg.solve(k[r:, r:], k[r:, :r])
        a[i] += k[:n, :n]
        a[i+1] += k[n:, n:]
        b.append(k[:n, n:])
    auf = [(i, j) for i in [0, 3*stufe, 9*stufe, nx-1] for j in [0, 4*stufe, ny-1]]
    # Stützen mit axialem und seitlichem Kragwiderstand. Unbelasteter
    # oberer Rahmen in dieser Gegenrechnung aus dem Ansatz ausgeblendet.
    kz = E * 31.2 * INCH**2 / (12*FT)
    for i, j in auf:
        a[i][4*j, 4*j] += kz
        for l, inertia in enumerate([933, 301]):
            v = np.zeros(n)
            v[4*j + 2-l] = OFFSET
            v[4*ny + l*m + 2*j] = 1.
            a[i] += np.outer(v, v) * 3*E*inertia*INCH**4/(12*FT)**3

    def punkt(px, py):
        i = min(np.searchsorted(x, px, side="right")-1, nx-2)
        j = min(np.searchsorted(y, py, side="right")-1, ny-2)
        if i < 0 or j < 0 or px > x[-1] or py > y[-1]:
            raise ValueError("Punkt außerhalb der Platte")
        dx, dy = x[i+1]-x[i], y[j+1]-y[j]
        r, s = (px-x[i])/dx, (py-y[j])/dy
        w = basis(r, s, dx, dy)[0, :16].reshape(2, 2, 2, 2).transpose(0, 2, 1, 3)
        return i, slice(4*j, 4*j+8), w.reshape(2, 8)

    # Sechs Einzelkräfte pro Presse, über virtuelle Arbeit eingebracht.
    for l, fall in enumerate(daten["stufen"]):
        for druck, sx, sy in zip(fall["kraefte_kn"], [1, 1, -1, -1], [1, -1, 1, -1]):
            for dx in [3, 8, 13]:
                for dy in [2.5, 7.5]:
                    px, py = FT*(15+sx*dx), FT*(10+sy*dy)
                    i, indices, w = punkt(px, py)
                    rhs[i:i+2, indices, l] -= w * druck / 6
                    mxy[:, l] -= np.array([1, py, -px]) * druck / 6
    # Blockweise symmetrische Elimination, alle Laststufen in einer Faktorisierung.
    d = [v.copy() for v in a]
    q = rhs.copy()
    g = []
    for i, k in enumerate(b):
        p = np.linalg.solve(d[i], np.column_stack((k, q[i])))
        g.append(p[:, :n])
        q[i] = p[:, n:]
        d[i+1] -= k.T @ g[-1]
        q[i+1] -= k.T @ q[i]
    q[-1] = np.linalg.solve(d[-1], q[-1])
    for i in reversed(range(nx-1)):
        q[i] -= g[i] @ q[i+1]
    rest = np.stack([k @ u for k, u in zip(a, q)]) - rhs
    for i, k in enumerate(b):
        rest[i] += k @ q[i+1]
        rest[i+1] += k.T @ q[i]
    lager = []
    for i, j in auf:
        r = -kz*q[i, 4*j]
        lager.append([float(x[i]), float(y[j]), *r.tolist()])
        mxy += np.outer([1, y[j], -x[i]], r)
        for l, inertia in enumerate([933, 301]):
            h = q[i, 4*ny+l*m+2*j]+OFFSET*q[i, 4*j+2-l]
            mxy[2-l] += (-1)**l * 3*E*inertia*INCH**4/(12*FT)**3 * h * OFFSET
    energie = np.sum(rhs*q, axis=(0, 1))/2
    if np.max(abs(rest)) > 1e-6 or np.max(abs(mxy)) > 1e-4 or np.any(energie <= 0):
        raise ValueError((np.max(abs(rest)), mxy, energie))
    werte = {}
    for sensor, pos in daten["messorte_m"].items():
        if sensor in ("VD4", "VD11"):
            continue
        i, indices, w = punkt(*pos)
        werte[sensor] = (1000 * (q[i:i+2, indices] * w[:, :, None]).sum(axis=(0, 1))).tolist()
    return {"raster": [nx-1, ny-1], "freiheitsgrade": nx*n + (nx-1)*2*m,
            "rest": np.max(abs(rest)), "bilanz_kn_knm": mxy.tolist(),
            "energie_knm": energie.tolist(), "auflager": lager, "werte_mm": werte}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("ziel", type=Path, help="Neue JSON-Datei")
    args = p.parse_args()
    quelle = Path(__file__).resolve().parents[1] / "beispiele" / "NFRL-Daten.json"
    daten = json.loads(quelle.read_bytes())
    ergebnis = {"quelle": hashlib.sha256(quelle.read_bytes()).hexdigest(),
                "verfahren": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                "faelle": [v["fall"] for v in daten["stufen"]],
                "kontrolle": loesen(daten, 2), "fein": loesen(daten, 4)}
    with args.ziel.open("x", encoding="utf-8") as aus:
        json.dump(ergebnis, aus, indent=2, allow_nan=False)
        aus.write("\n")
    print("Ritz · unabhängige Plattenrechnung", args.ziel)
