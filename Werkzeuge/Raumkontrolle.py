"""Gegenrechnung der räumlichen Anschlüsse des synthetischen PLAN-Hauses.

Nur für die mitgelieferten Wandecken. Die Rechenprobe verwendet gerade,
isotrope Wände und eine linear gebettete Platte. Keine Auflagerfläche oder
Stabachse verläuft durch die untersuchten Bereiche. Keine Freigabe.
Aufruf aus Anschlussvergleich.py. Kanten und Elementlisten des Berichts
werden für die Integration nicht verwendet.
"""
from collections import defaultdict

from Hausvergleich import np, pruefe, quellen, raumgewicht, strecke, teile


def satz(f, arm):
    """Alle drei Basisfälle als Spalten, Momente um den Raummittelpunkt."""
    return np.vstack((f, np.cross(arm, f.T).T))


def linienlast(last, mitte, radius):
    """Analytische Stammfunktionen für die Last und ihr Moment.

    Alle Berührungen mit den sechs Ebenen teilen das Intervall [0,1].
    Die Mitte jeder Teilstrecke bestimmt die Zugehörigkeit zur Box.
    """
    l = last["linie"]
    a = np.subtract(l["a"],mitte)
    v = np.subtract(l["b"],l["a"])
    stellen = [0.,1.]
    for x,dx in zip(a,v):
        if abs(dx)>1.e-10:
            stellen.extend(t for t in ((radius-x)/dx,(-radius-x)/dx) if 0.<t<1.)
    stellen.sort()
    h = l["faktor_b"]-1.
    q = np.zeros((3,3))
    q[:,quellen.index(last["fall"])] = np.linalg.norm(v)*np.array(last["v"])
    w = np.zeros((6,3))
    for i,j in zip(stellen,stellen[1:]):
        if np.max(abs(a+v*(.5*(i+j)))) >= radius-1.e-8:
            continue
        z = (j**2-i**2)*.5
        w += satz(q,a)*(j-i+h*z)
        w[3:] += np.cross(v,q.T).T*(z+h*(j**3-i**3)/3.)
    return w


def gebietslast(q, xyz, h, raeume):
    """Lasteinfluss [m² je Knoten] nach einem Schnitt in Flächenkoordinaten."""
    if "gewichtshoehe" in q:
        a, b = q["gewichtshoehe"]
        h = [*h, xyz[:, 2]-a, b-xyz[:, 2]]
    rand = list(np.eye(3))
    for k in h:
        rand = teile(rand, k)
    w = np.zeros(3)
    for i in range(2, len(rand)):
        g = np.array([rand[0], rand[i-1], rand[i]])
        t = g @ xyz
        A = np.linalg.norm(np.cross(t[1]-t[0], t[2]-t[0]))/2.
        if A < 1.e-14:
            continue
        if q.get("raum") and not q["eigengewicht"]:
            n = raumgewicht(t, np.array(raeume[q["raum"]["index"]]["rand"]), A)
        else:
            n = np.full(3, A/3.)
        w += n @ g
    return w


def plattendruck(d, r, mat, basis, idx, lasten):
    """Bestimme unabhängige Lastanteile für die Platten-Knotensterne.

    Belastete Netzkanten aus der geordneten Knotenfolge der Linie,
    die Lastgewichte über Gauß-Integration entlang dieser Folge.
    """
    assert mat["id"].endswith(("8f24","8f25","8f26","8f27","E.03"))
    faktor = basis[2,2]
    assert abs(abs(faktor)-1.)<1.e-9
    tri, p, area = r["tri"][idx], r["P"], r["area"][idx]
    punkt = np.unique(tri)
    kanten = set()
    for t in tri:
        for j in range(3):
            kanten.add((t[j-1], t[j]))
            kanten.add((t[j], t[j-1]))
    feder = mat.get("bettung")
    if feder:
        assert not feder["nur_druck"]
    bettung = -faktor * (feder or {}).get("ks",0.) * r["U"][tri,2] * area[:,None,None]/3.
    polster = np.zeros_like(bettung)
    for q in d["system"].get("auflagerflaechen", []):
        if q["id"] != mat["id"]:
            continue
        assert q["wirkung"] == "ZugUndDruck" and q["winkel_grad"] == 0.
        xy = p[tri,:2]-np.array(q["mitte"])[:2]
        rand = .5*np.array([q["laenge_m"],q["breite_m"]])
        teil = np.flatnonzero(((xy.min(axis=1)<=rand)&(xy.max(axis=1)>=-rand)).all(axis=1))
        fl = 0.
        for h in teil:
            poly = list(np.eye(3))
            for zeile in np.column_stack((rand+xy[h],rand-xy[h])).T:
                poly = teile(poly,zeile)
            for k in range(2,len(poly)):
                e = np.array([poly[0],poly[k-1],poly[k]])
                a,b,c = e @ xy[h]
                w = .5*abs(np.linalg.det([b-a,c-a]))
                fl += w
                mass = w/12.*e.T @ (np.eye(3)+np.ones((3,3))) @ e
                polster[h] -= faktor*q["ks_mn_m3"]*(mass @ r["U"][tri[h],2])
        pruefe(fl, 4.*np.prod(rand), 1.e-8, "Druckfläche")
    f = np.zeros_like(bettung)
    eintrag = defaultdict(lambda: np.zeros(3))
    raeume = d["system"]["raumlasten"]["raeume"]
    raumanteil = {}
    for last in lasten:
        assert not last["lokal"] and not last.get("punkt")
        j = quellen.index(last["fall"])
        q = faktor * (-mat["b"]*mat["wichte"] if last["eigengewicht"] else last["v"][2])
        if not last.get("linie"):
            # Das Eigengewicht der Ergänzungsplatte ist im Lastmanager
            # dokumentiert. Es bezieht sich auf den ganzen Körper und
            # besitzt folgerichtig weder Raumindex noch Raumkontur.
            if last["eigengewicht"] and last.get("raum"):
                assert last["raum"]["index"] is None and not last["raum"]["kontur"]
                pruefe(abs(q)*area.sum(), last["raum"]["gesamt_kn"], 1.e-6, "Gewicht der Platte")
            if (not last.get("raum") or last["eigengewicht"]) and not last.get("gewichtshoehe"):
                f[:,:,j] += q*area[:,None]/3.
                continue
            assert last.get("raum") and not last.get("gewichtshoehe")
            nr = last["raum"]["index"]
            if nr not in raumanteil:
                xr = np.array(raeume[nr]["rand"])
                xy = p[tri,:2]
                nahe = ((xy.min(axis=1)<=xr.max(axis=0)+1.e-8)
                        & (xy.max(axis=1)>=xr.min(axis=0)-1.e-8)).all(axis=1)
                w = np.zeros((len(tri),3))
                for h in np.flatnonzero(nahe):
                    w[h] = raumgewicht(p[tri[h]], xr, area[h])
                raumanteil[nr] = w
            f[:,:,j] += q*raumanteil[nr]
            continue
        lin = last["linie"]
        a, b = np.array(lin["a"]), np.array(lin["b"])
        l = np.linalg.norm(b-a)
        e = (b-a)/l
        u = (p[punkt]-a) @ e
        rest = np.linalg.norm(p[punkt]-(a+np.outer(u,e)), axis=1)
        n = np.flatnonzero((rest < 1.e-8) & (u>=-1.e-8) & (u<=l+1.e-8))
        n = n[np.argsort(u[n])]
        if (len(n)<2 or abs(u[n[0]])>1.e-8 or abs(u[n[-1]]-l)>1.e-8 or
                any(pair not in kanten for pair in zip(punkt[n[:-1]],punkt[n[1:]]))):
            # Der Anteil einer solchen Linie ist bereits in den Restkräften
            # der Knoten enthalten. Kein frei erfundener Sprung auf Nachbarkanten.
            continue
        for i,k in zip(n[:-1],n[1:]):
            for t in (.5-.5/np.sqrt(3.), .5+.5/np.sqrt(3.)):
                wert = q*(1.+(lin["faktor_b"]-1.)*((1.-t)*u[i]+t*u[k])/l)*(u[k]-u[i])*.5
                eintrag[punkt[i],punkt[k]][j] += wert*(1.-t)
                eintrag[punkt[k],punkt[i]][j] += wert*t
    kraefte = {"faceLoadKn": f.sum(axis=(0,1)), "bedKn": bettung.sum(axis=(0,1)),
               "padKn": polster.sum(axis=(0,1)), "edgeLoadKn": sum(eintrag.values(),np.zeros(3))}
    return (f+bettung+polster, eintrag), kraefte


def gerade(p, r, basis, achse, zeichen):
    """Schnittgerade der beiden unendlichen Ebenen, danach Auswertebereich
    durch affine Ungleichungen aus den drei Formfunktionen und Boxgrenzen.
    p ist auf die Mitte der Box bezogen, mit globalen Achsen im Beispiel.
    """
    delta = zeichen*p[:, achse]-r
    if delta.min() >= -1.e-8 or delta.max() < -1.e-8:
        return
    z = basis[2]
    seite = np.eye(3)[achse]*zeichen
    richtung = np.cross(z, seite)
    assert np.linalg.norm(richtung) > 1.e-4
    richtung /= np.linalg.norm(richtung)
    start = np.linalg.solve(np.array([z, seite, richtung]), [p[0] @ z, r, 0.])
    n, m = np.linalg.solve(np.vstack((np.ones(3), basis[:2] @ (p-start).T)),
                           np.array([[1., 0.], [0., basis[0] @ richtung],
                                     [0., basis[1] @ richtung]])).T
    lo, hi = -1.e8, 1.e8
    for a, b in zip(np.r_[n, r-start, r+start], np.r_[m, -richtung, richtung]):
        if abs(b) < 1.e-8:
            if a < -1.e-8:
                return
        elif b > 0.:
            lo = max(lo, -a/b)
        else:
            hi = min(hi, -a/b)
    if lo > hi-1.e-8:
        return
    a = basis[:2] @ seite
    a /= np.linalg.norm(a)
    for gauss in [-1./np.sqrt(3.), 1./np.sqrt(3.)]:
        t = (lo+hi)/2. + gauss*(hi-lo)/2.
        yield n+m*t, (hi-lo)/2., a, start+t*richtung


def kantenspruenge(x, t, innen, radius, basis, roh, rek, fl, kn, anteil, werte, summen):
    """Unabhängige Integration an den Sprungstellen mit je zwei Gaußpunkten.

    Q und Q* sind lokal affin, die Knotengewichtung ist linear. Die
    Anteile der Sternprojektion lassen sich aus den ermittelten Flüssen
    und den bekannten Flächenkräften zurückrechnen.
    """
    f = np.stack((roh, rek), axis=1)
    extern = kn.copy()
    for j in range(3):
        k = (j+1) % 3
        a = x[j]
        u = x[k] - a
        links, hoch = basis[:2] @ u
        v = np.array([hoch, -links])
        assert v @ (basis[:2] @ (x[3-j-k]-a)) < 0.
        grenze = [0.,1.]
        for r, b in zip(a, u):
            if abs(b) > 1.e-11:
                grenze.extend(p for p in ((-radius-r)/b, (radius-r)/b) if 0.<p<1.)
        grenze.sort()
        paar = tuple(sorted((t[j],t[k])))
        for l,h in zip(grenze[:-1],grenze[1:]):
            if h-l < 1.e-12:
                continue
            for dx in [-1.,1.]:
                s = (l+h+dx*(h-l)/np.sqrt(3.))/2.
                gewicht = (1.-s)*float(innen[j])+s*float(innen[k])
                schnitt = float(np.max(np.abs(a+s*u)) < radius-1.e-9)
                fluss = np.einsum("i,kij->kj",v,(1.-s)*f[j]+s*f[k])*(h-l)/2.
                extern[j] -= (1.-s)*fluss[1]
                extern[k] -= s*fluss[1]
                werte[paar] += (gewicht-schnitt)*fluss
    summen[0] -= innen @ kn
    summen[1] += (innen-anteil) @ fl
    summen[2] += (innen-anteil) @ (extern-fl)


def knotennummern(bericht, p):
    """Jedem Knoten im Bericht genau eine eigene physische Position zuordnen."""
    assert bericht.shape==p.shape
    kandidaten=defaultdict(list)
    for i,k in enumerate(np.rint(p*1.e5).astype(np.int64)):
        kandidaten[tuple(k)].append(i)
    nummer=np.empty(len(p),dtype=np.int64)
    for i,k in enumerate(np.rint(bericht*1.e5).astype(np.int64)):
        an=kandidaten[tuple(k)]
        if len(an)!=1:
            an=np.flatnonzero(np.max(np.abs(p-bericht[i]),axis=1)<1.e-8)
        assert len(an)==1, (i,"Knotenlage nicht eindeutig")
        nummer[i]=an[0]
    assert len(np.unique(nummer))==len(p)
    pruefe(p[nummer],bericht,1.e-8,"Knotenlage")
    return nummer


def pruefgebiet(d, daten, r, fac, material, check, element, kanten):
    tests = [t for t in daten["cuts"] if "kasten" in t["plane"]]
    if not tests:
        return
    assert len(tests) == 6 and d["system"]["innenrotation"]
    p, ind, ids, u, rot = (r[q] for q in ["P", "tri", "ids", "U", "D"])
    netz=d if daten["run"]==d["run"] else d["meshStudy"]["refinedTopology"]
    nummer=knotennummern(np.asarray(netz["pointsM"]),p)
    xyz = p[ind]
    freiheitsgrade = np.concatenate((u*.001, rot), axis=1)
    steif = {}
    alle = {}
    einleitung = defaultdict(list)
    for last in d["system"]["lasten"]:
        einleitung[last["id"]].append(last)
    for report in tests:
        daten = report["plane"]
        assert not daten["einschliessen"]
        assert daten["normale"] == [1, 0, 0] and daten["kasten"]["quer"] == [0, 1, 0]
        c = np.array(daten["punkt"])
        radius, ry, rz = daten["kasten"]["halb_m"]
        assert radius == ry == rz and radius < 0.8
        innen = np.max(np.abs(p-c), axis=1) < radius-1.e-8
        assert innen.sum() == report["negativeNodes"]
        # Innere Lasten innerhalb der Box werden gesondert abgegrenzt.
        x = xyz-c
        nah = np.all((x.max(axis=1) >= -radius-1.e-8)
                     & (x.min(axis=1) <= radius+1.e-8), axis=1)
        nahe = nah & ~np.all(innen[ind], axis=1)
        rand = np.flatnonzero(nahe)
        assert len(rand)
        aus = {}
        for id_ in set(ids[rand]):
            mat = material[id_]
            basis = np.array(d["surfaceAxesXYZ"][id_])
            assert id_.endswith(("8f08", "8f09", "8f0a", "8f25"))
            if id_ not in alle:
                alle[id_] = np.flatnonzero(ids == id_)
            assert id_ in kanten
            znormal = basis[2]
            schub, flaechen = kanten[id_]
            werte = defaultdict(lambda:np.zeros((2,3)))
            summen = np.zeros((3,3))
            breit = 0.
            laengen = defaultdict(float)
            direkt, mit_q, bilanz = np.zeros((3, 6, 3))
            mittel = np.zeros((3, 3))
            # Von Ecke A verläuft eine Streckenlast nach +Y. Sowohl den
            # physischen Abschnitt als auch die Knotenanteile berücksichtigen.
            for last in einleitung[id_]:
                assert not last["lokal"] and last["v"][:2] == [0., 0.]
                if last.get("linie"):
                    bilanz -= linienlast(last,c,radius)
                    f = np.zeros(len(p))
                    strecke(f, alle[id_], ind, xyz, last)
                    if np.any(f[innen]):
                        s = np.zeros((3,3))
                        for j in np.flatnonzero(innen & (f!=0.)):
                            s[2, quellen.index(last["fall"])] = f[j]
                            bilanz += satz(s, p[j]-c)

            for i in np.flatnonzero(nahe & (ids==id_)):
                t = ind[i]
                if i not in steif:
                    k, _, form = element(xyz[i], mat, basis, r["area"][i])
                    v = freiheitsgrade[t].reshape(18, 3)
                    steif[i] = (k @ v).reshape(3,6,3), form, v
                g, form, v = steif[i]
                for h, j in enumerate(t):
                    if innen[j]:
                        bilanz -= satz(g[h,:3], x[i,h])
                        bilanz[3:] -= g[h,3:]
                h = np.column_stack((radius-x[i],radius+x[i])).T
                anteil = gebietslast({}, xyz[i], h, []).sum()/r["area"][i]
                roh = np.array([form(n)[6:8] @ v for n in np.eye(3)])
                kn = np.einsum("i,nij->nj",znormal,g[:,:3])
                kantenspruenge(x[i], t, innen[t], radius, basis, roh, schub[i],
                               flaechen.get(i,np.zeros((3,3))), kn, anteil, werte, summen)
                # Geometrisch eingeleitete Last minus diskrete Knotenwerte.
                for last in einleitung[id_]:
                    if last.get("linie"):
                        continue
                    assert not last.get("punkt")
                    q = -mat["b"]*mat["wichte"] if last["eigengewicht"] else last["v"][2]
                    def belastung(ebenen):
                        return gebietslast(last, xyz[i], ebenen, d["system"]["raumlasten"]["raeume"])
                    delta = belastung(h) - belastung([])*innen[t]
                    for w, ort in zip(delta, x[i]):
                        f = np.zeros((3,3))
                        f[2, quellen.index(last["fall"])] = q*w
                        bilanz -= satz(f, ort)

                for j in range(3):
                    for vz in [-1.,1.]:
                        for n, w, richtung, ort in gerade(x[i], radius, basis, j, vz):
                            pruefe(n @ x[i], ort, 1.e-8, "Schnittpunkt")
                            breit += w
                            laengen[("+" if vz>0 else "-")+"XYZ"[j]] += w
                            mittel += w*np.tensordot(n,u[t],axes=(0,0))
                            s = form(n) @ v
                            # N und M als symmetrische Tensoren im Bauteilbezug
                            def traction(g):
                                return basis[:2].T @ np.einsum("i,ijk->jk", richtung, g[[[0,2],[2,1]]])
                            f = traction(s) + np.outer(znormal,richtung @ s[6:8])
                            direkt += w*satz(f,ort)
                            direkt[3:] += w*np.cross(znormal,traction(s[3:]).T).T
                            q = np.tensordot(n, schub[i], axes=(0,0))
                            df = np.outer(znormal, richtung @ (q-s[6:8]))
                            mit_q += w*satz(df,ort)
            assert breit>0.
            aus[id_] = (breit, laengen, bilanz, direkt, mittel/breit, direkt+mit_q, werte, summen)

        for j,g in enumerate(fac):
            a = report["cases"][j]
            b = a["boundaryField"]
            assert a["case"] == d["cases"][j] and b["geometricLoads"]
            assert set(b["members"]) == set(aus)
            # Unabhängige Kontrolle der Komponenten und Schwellen. Die
            # Schalensumme darf keine lokalen Q unterschiedlicher Basis addieren.
            pfade = {(z["member"],z["recovered"]):z for z in b["pathComparison"]}
            assert len(pfade) == len(b["pathComparison"]) == 2*(len(aus)+1)
            resultierende = np.zeros((3,6))
            klasse = d["system"]["schnitte"]["grenzen"]
            relativ = klasse["relativ_prozent"]/100.
            absolut = np.array([klasse["kraft_kn"]]*3+[klasse["moment_knm"]]*3)
            def abgleich(id_, werte, normal=None):
                for nr,feldwert in enumerate(werte[1:]):
                    eintrag = pfade.pop((id_,bool(nr)))
                    bilanz = werte[0]
                    delta = feldwert-bilanz
                    ziel = absolut+relativ*np.maximum(abs(feldwert),abs(bilanz))
                    check("Raum Pfaddifferenz", delta, eintrag["difference"])
                    check("Raum Ziele", ziel, eintrag["limits"])
                    ueber = [k for k,x,g in zip(["Fx","Fy","Fz","Mx","My","Mz"],delta,ziel)
                             if abs(x)>g]
                    if normal is not None:
                        diff = normal @ delta[:3]
                        limit = absolut[0]+relativ*max(abs(normal @ w[:3]) for w in (bilanz,feldwert))
                        check("Raum Ziel Q", limit, eintrag["shearLimitKn"])
                        check("Raum Pfaddifferenz Q", diff, eintrag["shearDifferenceKn"])
                        if abs(diff)>limit:
                            ueber.append("Q")
                    else:
                        assert eintrag["shearLimitKn"] is None and eintrag["shearDifferenceKn"] is None
                    assert ueber == eintrag["exceeded"], (id_, ueber, eintrag)
            for id_, (l,laengen,f,k,m,q,werte,summen) in aus.items():
                ziel = b["members"][id_]
                teile_xyz = np.array([f @ g, k @ g, q @ g])
                resultierende += teile_xyz
                normal = np.array(d["surfaceAxesXYZ"][id_])[2]
                check("Raum Normale", normal, ziel["normal"], 1.e-8)
                if "shearBalance" in ziel:
                    z = ziel["shearBalance"]
                    knoten, flaeche, projektion = summen @ g
                    check("Raum Knotenlast", knoten, z["nodalKn"])
                    check("Raum verteilte Last", flaeche, z["distributedKn"])
                    check("Raum Projektion", projektion, z["projectedKn"])
                    check("Raum Lastgrenze", knoten - normal @ (f @ g)[:3], z["loadCorrectionKn"])
                    check("Raum ohne Stabarme", 0., z["otherKn"])
                    rest = sum(werte.values()) @ g
                    check("Raum Kanten", rest, [z["rawEdgeKn"],z["edgeKn"]])
                    for e in z["largestEdges"]:
                        # Eine selbst halbierte Kante hat in der Regel
                        # andere Knotennummern. Die Berichtslage bleibt
                        # gerichtet, der summierte Sprung ist ungerichtet.
                        paar = nummer[e["nodes"]]
                        h = tuple(sorted(paar))
                        assert h in werte
                        check("Raum Kantenort", p[paar], [e["aM"],e["bM"]],1.e-8)
                        sprung = werte[h] @ g
                        check("Raum Einzelsprung", sprung, [e["rawKn"],e["recoveredKn"]])
                        rest -= sprung
                    check("Raum übrige Kanten", rest, [z["remainingRawKn"],z["remainingKn"]])
                    check("Raum Zerlegung", [z["rawResidualKn"],z["residualKn"]],0.,1.e-6)
                abgleich(id_, teile_xyz, normal)
                check("Raum Längen m", l, ziel["lengthM"],1.e-7)
                assert set(laengen) == set(ziel["sides"])
                for seite,t in laengen.items():
                    check("Raum Seiten m", t, ziel["sides"][seite]["lengthM"],1.e-7)
                check("Raum Bilanz F M",f @ g,ziel["balance"])
                check("Raum Direkt F M",k @ g,ziel["raw"])
                check("Raum Wegmittel mm",m @ g,ziel["meanUMm"],1.e-6)
                name = "Platte" if id_.endswith("8f25") else "Wand"
                check("Raum "+name+" Q* F M",q @ g,ziel["recovered"])
                for werte,spalte in ((f,"balance"),(k,"raw"),(q,"recovered")):
                    check("Raum Q normal",np.dot(ziel["normal"], (werte@g)[:3]),ziel[spalte+"ShearKn"])
            abgleich(None, resultierende)
            assert not pfade
            pruefe(a["geometric"]["residual"],0.,1.e-6,"Schnittbilanz im Raum")
            for h,key in enumerate(["rawResidual","recoveredResidual"],start=1):
                check("Raum Rest F M", resultierende[h]-resultierende[0], b[key])
