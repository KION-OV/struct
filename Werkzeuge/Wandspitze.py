"""Die ursprünglichen 35,16 % aus den Einzelkräften der Wandschale prüfen.

Aufruf mit dem Ordner der vier separaten Testausgaben von schub_am_wandfuss.
Der geprüfte synthetische Ausgangsstand verwendet ein isotropes Dreieck
ohne innere Rotation. Komponenten sind in X und Z der Wand angegeben.
"""
from pathlib import Path
import math
import json
import sys


def minus(a, b):
    return [s-t for s, t in zip(a, b)]


def kreuz(u, v):
    return u[0]*v[1]-u[1]*v[0]


def stueck(p):
    # Die unveränderte Bezugsfläche in Wandkoordinaten, relativ zu Ecke A.
    tri = ((0., 0.), (.4, .72), (0., .72))
    for k, a in enumerate(tri):
        ab = minus(tri[(k+1) % 3], a)
        u = []
        for l, b in enumerate(p):
            c = p[l-1]
            db, dc = (kreuz(ab, minus(t, a)) for t in (b, c))
            if (db < 0) != (dc < 0):
                u.append([(x*dc-y*db)/(dc-db) for x, y in zip(b, c)])
            if db >= 0:
                u.append(b)
        p = u
    for i in range(1, len(p)-1):
        q = (p[0], p[i], p[i+1])
        yield abs(kreuz(minus(q[1], q[0]), minus(q[2], q[0])))/2, [sum(x)/3 for x in zip(*q)]


def pruefen(d):
    if (d["id"] != "k18f178d876133c980000278c0000000000008f09" or not d["synthetic"]
            or d["designApproved"] or d["case"] != "ULS_STR-008"
            or d["source"]["digest"] != "1c52462c6f1ba93843f4df4ae0498a545a7cfeda36e88b3b963b4cca832dc74c"
            or abs(d["actions"][2]+8109.39880286) > 1.e-6):
        raise ValueError("Keine Daten der synthetischen Ausgangsrechnung.")
    S = 5 * 33.e6 * .36 / (12 * 1.2)  # E in kN/m², h in m und ν aus dem Ausgangsstand
    einzel = {}
    gesamt, qa, qb, spitze = 0., [0., 0.], [0., 0.], None
    for t in d["wall"]:
        ids, g = t["nodes"], t["normalForces"]
        p = [(d["nodes"][i][0]-8, d["nodes"][i][2]+3.1) for i in ids]
        det = kreuz(minus(p[1], p[0]), minus(p[2], p[0]))
        if det <= 0 or abs(sum(g)) > 1.e-7:
            raise ValueError("Orientierung oder Elementgleichgewicht.")
        # Arbeit an den zwei linearen virtuellen Verschiebungsfeldern X und Z.
        q = [2*sum(u*v for u, v in zip(g, x))/det for x in zip(*p)]
        if math.dist(q, t["result"][-2:]) > 1.e-5:
            raise ValueError("Elementkräfte und Querkraftvektor widersprechen sich.")
        e = [minus(p[k-1], p[k-2]) for k in range(3)]
        grad = [(-z/det, x/det) for x, z in e]
        w = -.5*S*sum(dx*d["rotationRad"][i][0]+dz*d["rotationRad"][i][2]
                       for (dx, dz), i in zip(grad, ids))
        mitte = [sum(x)/3 for x in zip(*p)]
        for a, xi in stueck(p):
            dx, dz = minus(xi, mitte)
            for k, korrektur in enumerate((-w*dz, w*dx)):
                qa[k] += a*q[k]
                qb[k] += a*(q[k]+korrektur)
            gesamt += a
        for k, ((x, z), i) in enumerate(zip(p, ids)):
            if abs(z) < 1.e-8:
                einzel[i] = einzel.get(i, 0.)+g[k]
        if spitze is None or math.hypot(*q) > spitze["spitze"]:
            k = min(range(3), key=lambda i: math.hypot(*p[i]))
            l = math.hypot(*e[k])
            normal = kreuz(e[k], q)/l
            parallel = sum(x*y for x, y in zip(e[k], q))/l
            if math.hypot(*p[k]) > 1.e-8 or abs(normal*l/2-g[k]) > 1.e-7:
                continue
            spitze = dict(element=t["index"], spitze=math.hypot(*q), x=mitte[0]+8, z=mitte[1]-3.1,
                          abstand=math.hypot(*mitte), kante=l, kraft=g[k], normal=normal,
                          parallel=abs(parallel), punkt=ids[k])
    if (abs(gesamt-.144) > 1.e-9 or len(einzel) != len(d["base"])
            or any(abs(d["base"][str(i)]-x) > 1.e-7 for i, x in einzel.items())
            or abs(spitze["spitze"] - max(math.hypot(*t["result"][-2:]) for t in d["wall"])) > 1.e-6):
        raise ValueError("Fläche, Wandrand oder Ort der Spitze ungültig.")
    return dict(h=d["h"], **spitze, ecke=einzel[spitze["punkt"]], fuss=sum(einzel.values()),
                teilflaeche_konstant=math.hypot(*qa)/gesamt, teilflaeche_affin=math.hypot(*qb)/gesamt,
                uz=d["uzSlsChar019Mm"])


if __name__ == "__main__":
    reihe = []
    for h in (.75, .60, .50, .42):
        w = pruefen(json.loads((Path(sys.argv[1]) / f"Haus-{h:.2f}.json").read_bytes()))
        if w["h"] != h:
            raise ValueError("Falsche Netzweite.")
        print(json.dumps(w, ensure_ascii=False))
        reihe.append(w)
    for k in ("spitze", "kraft", "kante", "ecke", "fuss", "teilflaeche_affin", "uz"):
        print(k, round((reihe[1][k]/reihe[0][k]-1)*100, 4), "%")
