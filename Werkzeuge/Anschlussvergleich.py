"""Unabhängige Kontrolle am synthetischen Raumhaus der Anschlussstudie.

Python 3.10+ und NumPy 1.24+. Aufruf mit dem Ordner der JSON-Rechendaten.
Kein Rust-Aufruf. Die Gleichungen 13–17 nach Lee, Lee und Bathe (2014)
werden mit sechs Bindungspunkten und zwei inneren Rotationen direkt
implementiert. Volle Energieintegration, erst danach statische Kondensation.
Für das Auflager wird das Rechteck im globalen Grundriss integriert.
Die Lastannahmen, Netze, Material- und Lagerparameter sind gemeinsame
Eingaben. Dieses Programm prüft Rechenwege, keine bauliche Eignung.

Mit STRUCT_GEGENRECHNUNG=Haus-Anschluss-Plus nur eine Datei wählen.
Mit STRUCT_FOLGENETZ=1 das feinere Netz nachrechnen. Nur bei örtlicher
Verdichtung ist dessen exportierte, getrennt gekennzeichnete Geometrie
eine gemeinsame Eingabe. Bei der globalen Halbierung wird das feinere
Netz aus der ersten Stufe erzeugt. Die Lasten folgen immer der Geometrie
und dem Lastansatz des eigenen Programms.
"""
import gc
import json
import os

from Hausvergleich import dreieck, loesen, np, ordner, lasten, pruefe, teile, wand
from Folgenetz import faktoren, halbieren, wandwerte
from Schubspur import diagnose
from Raumkontrolle import pruefgebiet, plattendruck
from Wegvergleich import messpaare, sehnen


# Sechs symmetrische Punkte, exakt bis einschließlich Grad vier.
punkte = [(np.roll([a, a, 1.-2.*a], j), w) for a, w in (
    (.445948490915965, .223381589678011),
    (.091576213509771, .109951743655322)) for j in range(3)]


def element(p, mat, achsen, flaeche):
    ex, ey, ez = achsen
    xy = (p - p[0]) @ achsen[:2].T
    jac = xy[1:]
    ableitung = np.linalg.solve(jac, np.array([[-1., 1., 0.], [-1., 0., 1.]]))
    # 18 äußere Freiheitsgrade + zwei unabhängige Blasendrehungen.
    delta = np.eye(20)
    t = delta[:18].reshape(3, 6, 20)
    verschiebung = achsen @ t[:, :3]
    b = np.concatenate((np.array([ey, -ex]) @ t[:, 3:6], delta[None, 18:]))
    normal = np.diff(verschiebung[[0, 1, 0, 2], 2], axis=0)[::2]
    dx = ableitung[0] @ verschiebung[:, 0]
    dy = ableitung[1] @ verschiebung[:, 1]
    dxy = ableitung[0] @ verschiebung[:, 1] + ableitung[1] @ verschiebung[:, 0]

    def gamma(r, s):
        n = np.array([1. - r - s, r, s])
        beta = np.r_[n, 27.*n.prod()] @ b.reshape(4, -1)
        return normal + jac @ beta.reshape(2, 20)

    a, f, c = gamma(1/6, 2/3), gamma(2/3, 1/6), gamma(1/6, 1/6)
    d = .0001
    i, j, k = gamma(1/3+d, 1/3-2*d), gamma(1/3-2*d, 1/3+d), gamma(1/3+d, 1/3+d)
    gr = (2.*f[0] - f[1] + c[0] + c[1]) / 3.
    gs = (2.*a[1] - a[0] + c[0] + c[1]) / 3.
    umlauf = (k[0] - i[0]) - (k[1] - j[1])
    h, E, nu = mat["b"], mat["e_gpa"]*1.e6, mat["nu"]
    D = E/(1.-nu**2)*np.array([[1., nu, 0.], [nu, 1., 0.], [0., 0., (1.-nu)/2.]])
    C = np.zeros((8, 8))
    C[:3, :3] = h*D
    C[3:6, 3:6] = h**3/12.*D
    C[6:, 6:] = 5./6.*E/(2.*(1.+nu))*h*np.eye(2)

    def form(n):
        grad = np.column_stack((ableitung, 27.*(ableitung @ (np.roll(n, 1)*np.roll(n, 2)))))
        bx = grad @ b[:, 0]
        by = grad @ b[:, 1]
        q = np.linalg.solve(jac, [gr+(n[2]-1/3)*umlauf, gs+(1/3-n[1])*umlauf])
        return np.vstack((dx, dy, dxy, bx[0], by[1], bx[1]+by[0], q))

    steif = np.zeros((20, 20))
    for n, w in punkte:
        H = form(n)
        steif += flaeche*w*(H.T @ C @ H)
    bindung = np.vstack((np.eye(18), np.linalg.solve(steif[-2:, -2:], -steif[-2:, :18])))
    pruefe(steif[-2:] @ bindung, 0., 1e-6, "Innere Gleichgewichtszeilen")
    K = bindung.T @ steif @ bindung
    pruefe(K, K.T, 2e-6, "Symmetrie")
    R = C @ form(np.full(3, 1/3)) @ bindung
    return K, R, lambda n: C @ form(n) @ bindung


def lager(d, m, P, tri, ids, K):
    # Teilflächen in baryzentrischen Koordinaten, Integration der Gewichte
    # über eine unabhängige Grad-4-Quadratur.
    for q in d["system"]["auflagerflaechen"]:
        assert q["wirkung"] == "ZugUndDruck"
        c, a = np.array(q["mitte"]), np.radians(q["winkel_grad"])
        rot = np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])
        groesse = np.array([q["laenge_m"], q["breite_m"]])
        flaeche, summe = 0., np.zeros(2)
        for i in np.flatnonzero(ids == q["id"]):
            t = tri[i]
            p = (P[t, :2]-c[:2]) @ rot
            poly = list(np.eye(3))
            for j in range(2):
                poly = teile(teile(poly, .5*groesse[j]+p[:, j]), .5*groesse[j]-p[:, j])
            a0 = np.zeros((3, 3))
            for k in range(2, len(poly)):
                n = np.array([poly[0], poly[k-1], poly[k]])
                x, y, z = n @ p
                a = .5*abs(np.linalg.det([y-x, z-x]))
                flaeche += a
                summe += (x+y+z)*a/3.
                for g, w in punkte:
                    a0 += w*a*np.outer(g @ n, g @ n)
            if np.sum(a0) < 1e-15:
                continue
            k0 = a0*q["ks_mn_m3"]*1000.
            m.append((q["name"], t, k0))
            for h, j in enumerate(t):
                for v, u in enumerate(t):
                    if u >= j:
                        K[j][u][2, 2] += k0[h, v]
        pruefe(flaeche, groesse.prod(), 1e-9, "Lagerfläche")
        pruefe(summe, 0., 1e-9, "Schwerpunkt")

def biegung(p, mat, basis, H):
    """Momente an den drei Kantenmitten aus den internen Gleichgewichtszeilen.

    H hat einen Dreieckindex, dann neun Schnittgrößen und drei Basisfälle.
    Die erste Mitte liegt auf Kante 1–2, gegenüber Knoten 0. Das Verfahren
    integriert die Blasentests direkt in den lokalen Ebenen.
    """
    t, E, nu = mat["b"], mat["e_gpa"]*1.e6, mat["nu"]
    D = E*t**3/(12.*(1.-nu**2))*np.array(
        [[1., nu, 0.], [nu, 1., 0.], [0., 0., (1.-nu)/2.]])
    jac = (p[:, 1:]-p[:, :1]) @ basis[:2].T
    ableitung = np.linalg.inv(jac) @ [[-1., 1., 0.], [-1., 0., 1.]]

    def B(n):
        g = ableitung @ (27.*np.roll(n, 1)*np.roll(n, -1))
        z = np.zeros(len(g))
        return np.stack((g[:, 0], z, z, g[:, 1], g[:, 1], g[:, 0]), axis=-1).reshape(-1, 3, 2)

    K = sum(w*B(n).transpose(0, 2, 1) @ D @ B(n) for n, w in punkte)
    rotation = np.linalg.solve(K, -.5*H[:, 6:8])
    return np.stack([D @ B(n) @ rotation for n in (1.-np.eye(3))/2.], axis=1)


def eckspur(q, dr):
    return q[:, None, 6:8]+q[:, None, 8:9]*np.stack([-dr[:, :, 1], dr[:, :, 0]], axis=2)


def hauptwert(m):
    return .5*np.abs(m[..., 0]+m[..., 1]) + np.hypot(.5*(m[..., 0]-m[..., 1]), m[..., 2])


def folge(d, r, zuordnung=None, grundnetz=False):
    """Nachrechnung der Hüllen, Zustände, realen Messfenster und Auflager.

    Nur die physische Lage bindet die Dreiecke beider Programme aneinander.
    Die Namen oder Reihenfolgen neu erzeugter Knoten dürfen verschieden sein.
    """
    a = d["meshStudy"]
    assert a["run"] == d["run"] and len(d["cases"]) == 27
    angaben = a["reference" if grundnetz else "refined"]
    tab = d if grundnetz else a
    b = tab["sectionBalance"]
    assert b["shearRecovery"]["run"] == (d["run"] if grundnetz else a["comparisonRun"])
    P, tri, H, ids, U, R = (r[k] for k in ("P", "tri", "H", "ids", "U", "R"))
    assert (len(P), len(tri)) == (angaben["nodes"], angaben["shells"])
    assert len(b["shearRecovery"]["cases"]) == len(d["cases"])
    p = P[tri]
    material = {t["id"]: t for t in d["system"]["teile"] if t["rolle"] == "Tragend"}
    assert len(material) == 26 and set(ids) == set(material)
    fac = faktoren(d)
    f = [np.array(fac[k]) for k in d["cases"]]
    abweichung = {}
    def check(key, x, y, tol=4.e-5):
        abweichung[key] = max(abweichung.get(key, 0.), pruefe(x, y, tol, key))

    def huelle(tabelle, spalten, z):
        assert len(spalten) == z.shape[-1]
        for j, k in enumerate(spalten):
            for op, val in (("min", z[..., j].min()), ("max", z[..., j].max())):
                ziel = tabelle[k][op]
                fall = ziel["ort"]["fall"]
                assert ziel["ort"]["name"] == d["cases"][fall]
                ist = min if op == "min" else max
                check("Hülle "+k, val, ziel["wert"], 3.e-6 if k in wege else 5.e-5)
                check("Zugehöriger Fall", ist(alle_faelle[fall][k]), ziel["wert"], 5.e-5)

    wege = ["|u|", "ux", "uy", "uz"]
    feld = ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy", "|M₁,₂|max", "|Q|"]
    plus = d["system"].get("innenrotation", False)
    rand = ["Qx", "Qy", "|Q|"] + (["Mx", "My", "Mxy", "|M₁,₂|max"] if plus else [])
    kanten = {}
    for name in material:
        idx = np.flatnonzero(ids == name)
        e = tab["memberEnvelopes"]["members"][name]
        assert e["elements"] == len(idx)
        obj = e["response"]
        n = np.unique(tri[idx])
        basis = np.array(d["surfaceAxesXYZ"][name])
        ort = p[idx]
        delta = (ort-ort.mean(axis=1, keepdims=True)) @ basis[:2].T
        fl = r["area"][idx]
        h = H[idx]
        if plus:
            m = biegung(ort, material[name], basis, h)
        uv, hv, qv = [], [], []
        for i, g in enumerate(f):
            v = h @ g
            u = U[n] @ g
            q = eckspur(v, delta)
            uv.append(np.column_stack((np.linalg.norm(u, axis=-1), u)))
            hv.append(np.column_stack((v[:, :8], hauptwert(v[:, 3:6]), np.linalg.norm(v[:, 6:8], axis=1))))
            norm = np.linalg.norm(q, axis=-1)
            werte = [q, norm[..., None]]
            if plus:
                mom = m @ g + v[:, None, 3:6]
                werte.extend([mom, hauptwert(mom)[..., None]])
            qv.append(np.concatenate(werte, axis=-1).reshape(-1, len(rand)))
            fall = b["shearRecovery"]["cases"][i]
            assert fall["case"] == d["cases"][i]
            vgl = fall["members"][name]
            assert len(idx) == vgl["faces"]
            check("Bauteilfläche", fl.sum(), vgl["areaM2"], 1.e-7)
            check("Q Spitze kN/m", norm.max(), vgl["rawPeak"]["valueKnM"])
            q2 = (np.sum(v[:, 6:8]**2, axis=1)
                  + v[:, 8]**2 * np.sum(delta**2, axis=(1, 2))/12.)
            check("Q Effektivwert kN/m", np.sqrt((fl @ q2)/fl.sum()), vgl["rawRmsKnM"])
            for key in ("maxVertexResidualKn", "maxTraceResidualKn", "maxCellResidualKn",
                        "maxFemResidualKn", "forceResidualKn"):
                check("Q* Rest kN", vgl[key], 0., 1.e-6)
        for k, keys, values in (("verschiebung", wege, uv), ("schale", feld, hv), ("schalenrand", rand, qv)):
            alle_faelle = [dict(zip(keys, vv.T)) for vv in values]
            for familie in obj["familien"].values():
                huelle(familie[k], keys, np.vstack([values[i] for i in familie["faelle"]]))
        aktiv = [last for last in d["system"]["lasten"] if last["id"] == name]
        assert all(l["v"][:2] == [0,0] and not l["lokal"] for l in aktiv)
        anteile, kraefte = (), None
        if abs(basis[2,2])>1.e-8:
            anteile, kraefte = plattendruck(d, r, material[name], basis, idx, aktiv)
        qstern = diagnose(r, idx, basis, b["shearRecovery"], f, name, check, pruefe, anteile, kraefte)
        if name.endswith(("8f08","8f09","8f0a","8f25")):
            kanten[name] = dict(zip(idx,qstern)), (dict(zip(idx,anteile[0])) if anteile else {})
        for linie in b["lines"]:
            if linie["line"]["id"] == name:
                linienkontrolle(linie, ort, basis, h, m if plus else None, U[tri[idx]], f, check, qstern)
    pruefgebiet(d, b, r, f, material, check, element, kanten)
    messpaare(d, b, r, f, check)
    if zuordnung is None:
        zuordnung = {}
        # Ausschließlich im synthetischen Haus liegen die beiden Lager bei
        # y < bzw. > 5 und z = -0,22 außerhalb der Bodenbettung.
        for q in b.get("pads", []):
            l = q["pad"]
            x, y, z = l["mitte"]
            ausw = (np.isclose(P[:, 2], z) & ((P[:, 1] < 5.) == (y < 5.)))
            zuordnung[l["name"]] = np.where(ausw[:, None], R, 0.)
    assert len(zuordnung) == len(b.get("pads", []))
    for q in b.get("pads", []):
        l = q["pad"]
        x, y, _ = (P-l["mitte"]).T
        rz = zuordnung[l["name"]]
        for i, g in enumerate(f):
            kraft = rz @ g
            check("Auflager Fz Mx My", [kraft.sum(), y @ kraft, -x @ kraft],
                  q["cases"][i]["atCentre"][2:5])
    return abweichung


def linienkontrolle(l, p, basis, H, m, U, fac, check, qstern):
    """Erneuter Geradenschnitt ohne die in STRUCT ermittelten Teile.

    Jedes Fenster wird anhand eigener baryzentrischer Ungleichungen
    geschnitten. Zwei Gaußpunkte integrieren Momente samt Versatz und
    die Verschiebung exakt für den angesetzten Polynomgrad.
    """
    s = l["line"]
    a = np.array(s["a"])
    t = np.subtract(s["b"], a)
    L = np.linalg.norm(t)
    t /= L
    z = basis[2]
    n = np.cross(z, t)
    achsen = np.array([n, -t, z])
    check("Schnittachsen", achsen, l["axes"], 1.e-10)
    ab = basis[:2] @ n
    seite = (p-a) @ n
    x = np.array([0.] + s.get("stationen_m", []) + [L])
    kraft = np.zeros((len(x)-1, 6, 3))
    weg = np.zeros((len(x)-1, 3, 3))
    solid = np.zeros(len(x)-1)
    wirkung = np.zeros((len(x), 3))
    fenster = np.zeros((len(x)-1, 3))
    virtuell = np.zeros((len(x), 3))
    spur = np.zeros_like(virtuell)
    schnitte = []
    cand = (seite.min(axis=1) < 1.e-8) & (seite.max(axis=1) > -1.e-8)
    for i in np.flatnonzero(cand):
        y = seite[i]
        if (s["positive_seite"] and y.max() < 1.e-8) or (not s["positive_seite"] and y.min() > -1.e-8):
            continue
        xy = (p[i]-a) @ np.array([t, n]).T
        inv = np.linalg.inv(np.column_stack([np.ones(3), xy]))
        if s["anschluss"]:
            assert s["positive_seite"] and y.min() > -1.e-8
            A = .5*abs(np.linalg.det(xy[1:]-xy[0]))
            for v in np.flatnonzero(abs(y) < 1.e-8):
                if -1.e-8 <= xy[v,0] <= L + 1.e-8:
                    w = np.array([np.interp(xy[v, 0], x, r) for r in np.eye(len(x))])
                    test = -A*(basis[:2] @ np.array([t, n]).T @ inv[1:, v])
                    wirkung += w[:, None]*(test @ H[i, 6:8])
        b0, b1 = inv[:2]
        lo, hi = 0., L
        for c, d in zip(b0, b1):
            if d > 1.e-10:
                lo = max(lo, -c/d)
            elif d < -1.e-10:
                hi = min(hi, -c/d)
            elif c < -1.e-8:
                hi = -1.
        if lo >= hi-1.e-8:
            continue
        enden = [np.tensordot(b0+x0*b1, U[i], axes=(0,0)) for x0 in (lo,hi)]
        schnitte.append((lo,hi,*enden))
        for j, (u, v) in enumerate(zip(x, x[1:])):
            u0, v0 = max(lo, u), min(hi, v)
            if u0 >= v0-1.e-9:
                continue
            w = (v0-u0)/2.
            solid[j] += v0-u0
            for ort in (u0+w-w/np.sqrt(3.), u0+w+w/np.sqrt(3.)):
                r = b0 + ort*b1
                assert r.min() > -1.e-7
                k = H[i, :8].copy()
                dx, dy = basis[:2] @ (a+ort*t-p[i].mean(axis=0))
                k[6:8] += np.outer([-dy, dx], H[i, 8])
                if m is not None:
                    k[3:6] += np.tensordot(4.*np.roll(r,1)*np.roll(r,-1), m[i], axes=(0, 0))
                def traktion(feld):
                    return basis[:2].T @ (ab @ feld[[[0, 2], [2, 1]]].reshape(2, 6)).reshape(2, 3)
                f = traktion(k[:3]) + np.outer(z, ab @ k[6:8])
                if qstern is not None:
                    qx = w*(ab @ np.tensordot(r, qstern[i], axes=(0, 0)))
                    fenster[j] += qx
                    virtuell[j] += qx*(v-ort)/(v-u)
                    virtuell[j+1] += qx*(ort-u)/(v-u)
                    if s["anschluss"]:
                        for k0, h0 in enumerate(np.eye(len(x))):
                            spur[k0] += qx*(r @ np.interp(xy[:, 0], x, h0))
                arm = (ort-(u+v)/2.)*t
                mm = np.cross(z, traktion(k[3:6]).T).T + np.cross(arm, f.T).T
                kraft[j] += w*np.vstack((achsen @ f, achsen @ mm))
                weg[j] += w*np.tensordot(r, U[i], axes=(0, 0))
    check("Schnittlänge m", solid.sum(), l["solidM"], 1.e-6)
    sehnen(l, schnitte, z, fac, check)
    for idx, g in enumerate(fac):
        zelle = l["cases"][idx]["shearCheck"]
        assert len(zelle["windows"]) == len(x)-1
        check("Zusammensetzen", zelle["closure"], 0., 1.e-6)
        for j, q in enumerate(zelle["windows"]):
            check("Materiallänge m", solid[j], q["solidM"], 1.e-6)
            check("Fenster kN kNm", kraft[j] @ g, q["rawLocal"])
            if qstern is not None:
                check("Fenster Q* kN", fenster[j] @ g, q["recoveredShearKn"])
            if solid[j] > 1e-8:
                check("Fenster Weg mm", (weg[j] @ g)/solid[j], q["uMeanMm"], 3.e-6)
            else:
                assert q["uMeanMm"] is None
        if s["anschluss"]:
            assert len(zelle["weightedJoint"]) == len(x)
            for j, q in enumerate(zelle["weightedJoint"]):
                check("Anschlussquerkraft kN", wirkung[j] @ g, q["positive"][2])
                check("Stationsgleichgewicht", q["residual"], 0., 1.e-6)
                if qstern is not None:
                    check("Station Q* kN", virtuell[j] @ g, q["recoveredWeightedKn"])
                    if "transfer" in q:
                        z0 = q["transfer"]
                        check("Stationsgewicht kN", spur[j] @ g, z0["nodalTraceKn"])
                        check("Weitere Kanten und Projektion kN", (wirkung[j]-spur[j]) @ g,
                              z0["branchKn"]+z0["projectedKn"])



def rechnung(d, teilungen=0, nur_vorhersage=False):
    assert d["syntheticAssumptions"] and not d["designApproved"] and not d["release"]
    assert d["system"]["schubkontrolle"] and len(d["cases"]) == 27
    if not (teilungen or nur_vorhersage):
        assert d["sectionBalance"]["shearRecovery"]["run"] == d["run"]
    plus = d["system"].get("innenrotation", False)
    P = np.asarray(d["pointsM"])
    tri = np.asarray([t[0] for t in d["faces"]])
    ids = np.asarray([t[2] for t in d["faces"]])
    if teilungen and d["system"].get("verdichtung"):
        assert teilungen == 1
        m = d["meshStudy"]
        g = m["refinedTopology"]
        assert g["schema"] == "kionov.mesh-topology/1" and g["run"] == m["comparisonRun"]
        assert not g["bars"] and len(g["shells"]) == m["refined"]["shells"]
        P = np.asarray(g["pointsM"])
        tri = np.asarray([t[1] for t in g["shells"]])
        ids = np.asarray([g["members"][t[0]] for t in g["shells"]])
        assert tri.shape[1] == 3 and tri.min() >= 0 and tri.max() < len(P)
        print("Lokale Verdichtung · Geometrie aus refinedTopology, eigene Lastintegration und Lösung.")
    else:
        for _ in range(teilungen):
            P, tri, _ = halbieren(P, tri)
            ids = np.repeat(ids, 4)
        if teilungen:
            print("Kontrollnetz durch eigene Halbierung aller Grundelemente.")
    mat = {t["id"]: t for t in d["system"]["teile"] if t["rolle"] == "Tragend"}
    assert len(mat) == 26 and set(mat) == set(ids)
    xyz = P[tri]
    A = .5*np.linalg.norm(np.cross(xyz[:, 1]-xyz[:, 0], xyz[:, 2]-xyz[:, 0]), axis=1)
    pruefe(A.sum(), 720.692772156, 1.e-6, "Nettoflächen")
    # Lagerknoten prüfen wir unten, getrennt von der Lastberechnung.
    F, ks, fix = lasten({**d, "pointsM": []}, mat, P, tri, xyz, ids, A)
    print("Netz", len(P), len(tri), "Lasten", F[:, 2].sum(axis=0), flush=True)
    K = [dict() for _ in P]
    direkt = np.empty((len(xyz), 9, 18))
    k0 = np.empty((len(xyz), 18, 18))
    ufer = {}
    if plus and not (teilungen or nur_vorhersage):
        for i, linie in enumerate(d["sectionBalance"]["lines"]):
            for f, l, r in linie["parts"]:
                ufer.setdefault(f, []).append((i, (l+r)*.5))
    mittel = {}
    for i, (t, p, id_, a) in enumerate(zip(tri, xyz, ids, A)):
        basis = np.array(d["surfaceAxesXYZ"][id_])
        pruefe(basis @ basis.T, np.eye(3), 1e-10, "Orthonormale Basis")
        pruefe(np.cross(p[1]-p[0], p[2]-p[0]), basis[2]*(2.*a), 1e-8, "Normale")
        if plus:
            k0[i], direkt[i, :8], feld = element(p, mat[id_], basis, a)
            richtung = (p[0]-p.mean(axis=0)) @ basis[:2].T
            direkt[i, 8] = (np.array([-richtung[1], richtung[0]]) @
                (feld(np.array([1., 0., 0.]))[6:] - direkt[i, 6:8])) / (richtung @ richtung)
            if i in ufer:
                for j, s in ufer[i]:
                    linie = d["sectionBalance"]["lines"][j]
                    ort = np.array(linie["line"]["a"]) - s*np.array(linie["axes"][1])
                    n = np.linalg.solve(
                        np.vstack((np.ones(3), basis[:2] @ (p-ort).T)), [1., 0., 0.])
                    assert np.min(n) > -1.e-6
                    mittel[(j, i)] = feld(n)
        else:
            k0[i], h = dreieck(p, mat[id_], basis, a)
            direkt[i] = h
        for k, r in enumerate(t):
            for j, s in enumerate(t):
                if s >= r:
                    block = k0[i, 6*k:6*k+6, 6*j:6*j+6]
                    if s in K[r]:
                        K[r][s] += block
                    else:
                        K[r][s] = block.copy()
    federn = []
    if d["system"].get("auflagerflaechen"):
        lager(d, federn, P, tri, ids, K)
    alle = set(np.flatnonzero((ks > 0.) | fix.any(axis=1)))
    for _, t, _ in federn:
        alle.update(t)
    if not (teilungen or nur_vorhersage):
        assert sorted(alle) == d["supportNodes"]
    print("Gleichungen aufgebaut. Löse Knotenblöcke.", flush=True)
    U, n = loesen(K, F, ks, fix)
    if not (teilungen or nur_vorhersage):
        assert n == d["equations"]
    del K
    print("Gleichungen", n, "Drei Basisfälle gemeinsam gelöst.", flush=True)
    elastisch = np.zeros_like(F)
    elastisch[:, 2] = -ks[:, None]*U[:, 2]
    zuordnung = {p["name"]: np.zeros((len(P), 3)) for p in d["system"].get("auflagerflaechen", [])}
    for name, t, k in federn:
        zuordnung[name][t] -= k @ U[t, 2]
    for v in zuordnung.values():
        elastisch[:, 2] += v
    v = U[tri].reshape(-1, 18, 3)
    Fint = k0 @ v
    del k0
    rest = -F-elastisch
    for j in range(3):
        np.add.at(rest, tri[:, j], Fint[:, j*6:j*6+6])
    pruefe(rest[~fix], 0., 1.e-6, "Freie Gleichungen")
    R = np.where(fix[:, :, None], rest, 0.) + elastisch
    bilanz = (R + F).transpose(2, 0, 1)
    pruefe(bilanz[:, :, :3].sum(axis=1), 0., 1.e-5, "ΣF")
    pruefe((np.cross(P, bilanz[:, :, :3])+bilanz[:, :, 3:]).sum(axis=1), 0., 1.e-5, "ΣM")
    H = direkt @ v
    del direkt
    ergebnis = dict(P=P,tri=tri,ids=ids,area=A,U=1000.*U[:, :3],D=U[:, 3:],
                    H=H,R=R[:, 2],ks=ks,n=n,last=F[:, 2].sum(axis=0))
    pruefe(d["surfaceAxesXYZ"][wand], [[1.,0.,0.],[0.,0.,1.],[0.,-1.,0.]], 1e-8, "Wandachsen")
    fac = faktoren(d)
    print("Wand STR 008 · Maximum / 0,144 m² / Fuß", wandwerte(ergebnis, H @ fac["ULS_STR-008"]), flush=True)
    print("Tiefster Punkt GZG 019 [mm]", (ergebnis["U"][:, 2] @ fac["SLS_CHAR-019"]).min(), flush=True)
    if nur_vorhersage:
        return ergebnis
    if teilungen:
        assert teilungen == 1
        return folge(d, ergebnis, zuordnung)
    h = {}
    for key in mittel:
        h[key] = mittel[key] @ v[key[1]]
    del mittel
    maxdiff = {}
    def kontrolliere(key, u, v, tol):
        maxdiff[key] = max(maxdiff.get(key, 0.), pruefe(u, v, tol, key))

    for i, name in enumerate(d["cases"]):
        fac = faktoren(d)[name]
        f = d["results"][i]
        kontrolliere("Translation mm", 1000.*U[:, :3] @ fac, f["u"], 3.e-6)
        kontrolliere("Drehung rad", U[:, 3:] @ fac, f["drehung"], 3.e-9)
        kontrolliere("Reaktion kN bzw. kNm", R[d["supportNodes"]] @ fac, f["lager"], 3.e-5)
        kontrolliere("N,Q kN/m und M kNm/m", H[:, :8] @ fac, f["mitte"], 3.e-5)
        for q in d["sectionBalance"].get("pads", []):
            pad = q["pad"]
            x, y, _ = (P - pad["mitte"]).T
            rz = zuordnung[pad["name"]] @ fac
            kontrolliere("Fz Mx My je Lager", [rz.sum(), y @ rz, -x @ rz], q["cases"][i]["atCentre"][2:5], 3.e-5)
        for j, linie in enumerate(d["sectionBalance"]["lines"]):
            case = linie["cases"][i]
            assert case["case"] == name
            assert len(case.get("midpoints", [])) == (len(linie["parts"]) if plus else 0)
            for u in case.get("midpoints", []):
                kontrolliere("Schnitt-Mittelpunkte N M Q", h[(j, u["face"])] @ fac, u["surface"], 3.e-5)
            pruefe(case["shearCheck"]["closure"], 0., 1.e-6, "Zusammensetzen der Abschnitte")
        for a in d["sectionBalance"]["shearRecovery"]["cases"][i]["members"].values():
            for e in ("maxVertexResidualKn", "maxTraceResidualKn", "maxCellResidualKn", "maxFemResidualKn", "forceResidualKn"):
                kontrolliere("Schubkontrolle interne Reste kN", a[e], 0., 1.e-6)
    maxdiff.update(folge(d, ergebnis, zuordnung, grundnetz=True))
    return maxdiff


if __name__ == "__main__":
    namen = ("Haus-Anschluss-Standard", "Haus-Anschluss-Plus", "Haus-Anschluss-Folge",
             "Haus-Punkt-Folge", "Haus-Wandfuss", "Haus-Anschlussraum",
             "Haus-Raumgrenze", "Haus-Raumfolge")
    if os.environ.get("STRUCT_GEGENRECHNUNG") not in (*namen,None):
        raise SystemExit("Keine passende Hausprobe. Bitte den Namen des Rechenfalls ohne Dateiendung wählen.")
    for name in namen:
        if os.environ.get("STRUCT_GEGENRECHNUNG", name) != name:
            continue
        print(name, flush=True)
        with (ordner / (name+"-Rechendaten.json")).open("rb") as f:
            d = json.load(f)
        if os.environ.get("STRUCT_FOLGENETZ") == "1":
            # Bei globaler Halbierung wird das Kontrollnetz aus den Ecken
            # und Kanten des Grundnetzes eigenständig erzeugt. Bei örtlicher
            # Verfeinerung ist die Netzgeometrie eine gemeinsame Eingabe.
            del d["results"], d["memberEnvelopes"], d["sectionBalance"]
            gc.collect()
            print(d["meshStudy"]["comparisonRun"], json.dumps(rechnung(d, 1), ensure_ascii=False), flush=True)
        else:
            print(d["run"], json.dumps(rechnung(d), ensure_ascii=False), flush=True)
        del d
        gc.collect()
