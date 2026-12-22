"""Unabhängige Kontrolle der rekonstruierten Querkraft an sämtlichen Hausschalen.

Die Rechenprobe trägt an der Wand nur vertikale Lasten, also keine
verteilte Last in Wandnormalenrichtung. Die globalen Knotenkräfte sind
dagegen unbekannt und kommen aus der unabhängigen Gebäuderechnung.
Für die Platten übergibt Raumkontrolle die Flächenanteile mitsamt
Bettung und zusätzlich die Sprünge aus kantenkonformen Linienlasten.
Aufruf durch Anschlussvergleich.py.
"""
from collections import Counter, defaultdict

import numpy as np


def feld(r, idx, basis, pruefe, flaeche=None, linie=None):
    """Löse die Nebenbedingungen an jedem Knoten gemeinsam mittels SVD.

    Die Unbekannten sind voneinander unabhängige Kantenintegrale, jeweils
    zwei pro Ecke. Das System enthält alle linearen Arbeitsbedingungen und
    alle Kantenpaare. Eine abhängige Zeile darf erhalten bleiben.
    """
    auswahl = r["tri"][idx]
    p = r["P"][auswahl]
    xy = (p-p.mean(axis=1, keepdims=True)) @ basis[:2].T
    q = r["H"][idx, 6:8]
    roh = q[:, None] + np.stack((-xy[..., 1], xy[..., 0]), axis=-1)[..., None]*r["H"][idx, None, 8:9]
    rand = np.roll(xy, -1, axis=1)-xy
    lang = np.linalg.norm(rand, axis=-1)
    normal = np.stack((rand[..., 1], -rand[..., 0]), axis=-1)/lang[..., None]
    assert (np.sum(normal*xy, axis=-1) > 0.).all()
    # Berechne die inneren Vertikalkräfte im lokalen Schalenbezug
    # über Flächengradienten und die mittlere Querkraft.
    g = np.linalg.inv(np.concatenate((np.ones((len(idx), 3, 1)), xy), axis=2))[:, 1:]
    kn = r["area"][idx, None, None]*(g.transpose(0, 2, 1) @ q)
    if flaeche is not None:
        assert flaeche.shape == kn.shape
        kn -= flaeche
    sprung = linie or {}
    gesamt = Counter()
    relevant = set(auswahl.flat)
    for t in r["tri"]:
        for i in range(3):
            a, b = t[i-1], t[i]
            if a in relevant and b in relevant:
                gesamt[min(a,b), max(a,b)] += 1
    sterne = defaultdict(list)
    for i, t in enumerate(auswahl):
        for j, a in enumerate(t):
            sterne[a].append((i, j))
    result = np.empty((len(idx), 3, 2, 3))
    for a, stern in sterne.items():
        edges = defaultdict(list)
        count = len(stern)
        naht = {}
        y = np.zeros((2*count, 3))
        v = np.empty(2*count)
        for k, (i, j) in enumerate(stern):
            for h, schritt in enumerate((1, -1)):
                e = (j-h) % 3
                jj = (j+schritt) % 3
                b = auswahl[i, jj]
                pos = 2*k+h
                edges[b].append(pos)
                y[pos] = lang[i, e]/6.*(normal[i, e] @ (2.*roh[i, j]+roh[i, jj]))
                v[pos] = np.sqrt(lang[i, e])
                if gesamt[min(a,b),max(a,b)] != 2:
                    naht[b] = lang[i,e]
        for b, js in edges.items():
            if len(js) == 1:
                naht[b] = v[js[0]]**2
            assert len(js) <= 2
        # Dieses Haus hat keine Linienlager. Eine freie Rückkante
        # erhält an einer vorhandenen Naht keinen Anteil des Knotens.
        tragend = {b: l for b, l in naht.items() if gesamt[min(a,b),max(a,b)] > 1}
        if tragend:
            naht = tragend
        C = np.zeros((count+len(edges), len(y)))
        rhs = np.zeros((len(C), 3))
        for k,(i,j) in enumerate(stern):
            C[k, 2*k:2*k+2] = 1.
            rhs[k] = kn[i,j]
        summe = rhs.sum(axis=0)
        for b in edges:
            summe -= sprung.get((a,b), 0.)
        if not naht:
            fl = r["area"][idx[[i for i,j in stern]]]
            rhs[:count] -= np.outer(fl/fl.sum(), summe)
        for z, (b, js) in enumerate(edges.items()):
            C[count+z, js] = 1.
            rhs[count+z] = sprung.get((a,b), 0.)
            if b in naht:
                rhs[count+z] += summe * naht[b]/sum(naht.values())
        # min ||(spur - roh) / sqrt(Länge)||² unter C @ spur = rhs
        z = np.linalg.lstsq(C*v, rhs-C @ y, rcond=1e-12)[0]
        spur = y + v[:,None]*z
        pruefe(C @ spur, rhs, 1e-7, "Randarbeit und gemeinsame Kanten")
        for k, (i,j) in enumerate(stern):
            result[i, j, 0] = spur[2*k]
            result[i, (j-1)%3, 1] = spur[2*k+1]
    # Sechs Gleichungen je Element für ax + by + c in zwei Richtungen.
    # Integriere die Formfunktionen direkt, ohne die Kantenmassenmatrix
    # erst an den Ecken zurückzurechnen.
    fin = np.concatenate((np.ones((len(idx), 3, 1)), xy), axis=2)
    ziel = np.empty((len(idx), 6, 6))
    for j in range(3):
        for h in range(2):
            phi = ((2-h)*fin[:, j] + (1+h)*fin[:, (j+1)%3])*(lang[:, j:j+1]/6.)
            ziel[:, 2*j+h] = (normal[:, j, :, None]*phi[:, None, :]).reshape(-1, 6)
    coeff = np.linalg.solve(ziel, result.reshape(-1, 6, 3)).reshape(-1, 2, 3, 3)
    return np.einsum("nik,njkl->nijl", fin, coeff), roh


def diagnose(r, idx, basis, befund, fac, name, check, pruefe, anteile=(), kraefte=None):
    q, roh = feld(r, idx, basis, pruefe, *anteile)
    area = r["area"][idx]

    def statistik(t):
        # Exaktes ∫|q|² mit der vollständigen Dreiecksmassenmatrix.
        f = (np.sum(t**2, axis=(1, 2)) + np.sum(t.sum(axis=1)**2, axis=1))/12.
        return np.sqrt(area @ f / area.sum()), np.linalg.norm(t, axis=2).max()

    for k, g in enumerate(fac):
        v = befund["cases"][k]["members"][name]
        for typ in ("faceLoadKn", "bedKn", "edgeLoadKn", "padKn"):
            check("Schubfeld "+typ, v[typ], kraefte[typ] @ g if kraefte is not None else 0., 1.e-6)
        for typ, z in (("recovered", q @ g), ("discrepancy", (q-roh) @ g)):
            rms, peak = statistik(z)
            check("Schubfeld " + typ + " RMS kN/m", rms, v[typ+"RmsKnM"])
            check("Schubfeld " + typ + " Maximum kN/m", peak, v[typ+"Peak"]["valueKnM"])
    return q
