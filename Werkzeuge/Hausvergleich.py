"""Eigenständige Gegenrechnung der beigefügten synthetischen PLAN-Hausprojekte.

Aufruf mit Python ab 3.10 und NumPy ab 1.24. Für die Dateien mit den beiden
ursprünglichen Netzen, die gemeinsame Halbierung und das 0,50-m-Grundnetz.
Nur lokale Dateien. Keine Installation oder Verbindung zu anderen Rechnern.
Ein Kontrollprogramm für diese Geometrie, Lastarten und Materialmodelle.
Keine unabhängige Prüfung der Modellannahmen oder nationalen Bemessung.
"""
import gc
import heapq
import json
import math
import os
from pathlib import Path
import sys

# Die vielen kleinen Gleichungssysteme nutzen einen Rechenkern.
for k in ("MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"):
    os.environ[k] = "1"
import numpy as np

if not __debug__:
    raise RuntimeError("Die Gegenrechnung braucht aktive Vergleiche. Python ohne -O starten.")
sys.stdout.reconfigure(encoding="utf-8")
if len(sys.argv) > 2:
    raise SystemExit("Aufruf mit einem optionalen Argument für den Ordner der Rechendaten")
ordner = Path(sys.argv[1]) if len(sys.argv)==2 else Path(__file__).resolve().parent.parent / "Beispiele"
if __name__ == "__main__" and not (ordner / "Haus-Halbierung-Rechendaten.json").is_file():
    raise SystemExit("Bitte den Ordner der Rechendaten für das synthetische Haus angeben.")
quellen = ["G", "Q", "QN"]
messfall = "ULS_STR-008"
wand = "k18f178d876133c980000278c0000000000008f09"

def pruefe(a, b, tol, name):
    """Absolute Prüfgrenze für den reinen Rechenvergleich in der jeweiligen Einheit."""
    wert = float(np.max(np.abs(np.asarray(a) - np.asarray(b))))
    if not wert <= tol:
        raise ArithmeticError(f"{name} · {wert:.8g} über Rechenschwelle {tol:g}")
    return wert

def teile(poly, h):
    """Halbebene in Flächenkoordinaten. Auch geteilte Teilflächen behalten die Orientierung."""
    if len(poly) < 3:
        return []
    p = []
    a = poly[-1]
    d = a @ h
    for b in poly:
        e = b @ h
        if (d < 0.) != (e < 0.):
            p.append(a + (b-a) * (d/(d-e)))
        if e >= 0.:
            p.append(b)
        a, d = b, e
    return p

def erstemomente(poly, area):
    """Vorzeichenbehaftete Zerlegung im Einheitsdreieck, danach physikalische Orientierung."""
    result = np.zeros(3)
    for k in range(2, len(poly)):
        a, b, c = poly[0], poly[k-1], poly[k]
        f = (b[1]-a[1])*(c[2]-a[2]) - (c[1]-a[1])*(b[2]-a[2])
        result += f * (a+b+c)
    return math.copysign(area/3., result.sum()) * result

def raumgewicht(P, bereich, area):
    """Direkter Schnitt der Raumkontur mit den drei Begrenzungen eines Plattendreiecks."""
    a, b, c = P[:, :2]
    inv = np.linalg.inv(np.array([b-a, c-a]))
    p = []
    for u, v in (bereich-a) @ inv:
        p.append(np.array([1.-u-v, u, v]))
    for h in np.eye(3):
        p = teile(p, h)
    return erstemomente(p, area)

def strecke(F, level, idx, xyz, last):
    """Zwei Gauss-Punkte pro Teilstrecke, eindeutige Besitzseite an inneren Kanten."""
    li = last["linie"]
    a, b = np.array([li["a"], li["b"]])
    L = np.linalg.norm(b-a)
    q = float(last["v"][2])
    f = float(li["faktor_b"])
    zerlegung = []
    bb = np.minimum(a, b) - 1e-8
    aa = np.maximum(a, b) + 1e-8
    j = xyz[level]
    ok = np.all((j.max(axis=1) >= bb) & (j.min(axis=1) <= aa), axis=1)
    for k in level[ok]:
        r, s, t = xyz[k]
        u = np.array([s-r, t-r])
        uv = np.linalg.solve(u @ u.T, u @ (np.array([a,b])-r).T)
        pruefe(uv.T @ u + r, [a,b], 1e-7, "Gerade und Dreieck")
        n0, n1 = np.vstack([1.-uv.sum(axis=0), uv]).T
        links, rechts = 0., 1.
        for x, y in zip(n0, n1):
            if max(x, y) < -1e-9:
                rechts = -1.
                break
            if min(x, y) >= -1e-10:
                continue
            if x < y:
                links = max(links, x/(x-y))
            else:
                rechts = min(rechts, x/(x-y))
        if rechts - links > 1e-10:
            zerlegung.append((links, rechts, k, n0, n1))
    alt = 0.
    for links, rechts, k, n0, n1 in sorted(zerlegung, key=lambda x:(x[0],x[1],x[2])):
        if rechts <= alt + 1e-10:
            continue
        assert links < alt + 1e-7
        mitte = (rechts + alt) / 2.
        halbe = (rechts - alt) / 2.
        for param in (mitte-halbe/math.sqrt(3.), mitte+halbe/math.sqrt(3.)):
            F[idx[k]] += q*L*halbe*(1.+param*(f-1.))*(n0*(1.-param)+n1*param)
        alt = rechts
    pruefe(alt, 1., 1e-7, "Vollständigkeit der Streckenlast")

def lasten(d, teileliste, P, idx, xyz, ids, area):
    """Drei physikalische Basislastfälle. Es wird kein FE-Lastvektor aus STRUCT eingelesen."""
    s = d["system"]
    je_id = {k:np.flatnonzero(ids == k) for k in teileliste}
    rhs = np.zeros((len(P),6,3))
    feder = np.zeros(len(P))
    fix = np.zeros((len(P),6), dtype=bool)
    gewichtet = set()
    for id_, teil in teileliste.items():
        bet = teil.get("bettung")
        if bet:
            assert not bet["nur_druck"] and np.allclose(xyz[je_id[id_],:,2], -3.1)
            for k in je_id[id_]:
                feder[idx[k]] += bet["ks"]*1000.*area[k]/3.
    for v in s["lager"]:
        assert max(map(abs,v["feder"])) == 0.
        welches = np.flatnonzero(np.max(np.abs(P-np.array(v["ort"])),axis=1)<1e-7)
        assert len(welches)==1
        fix[welches] = v["fix"]
    if len(P)==len(d["pointsM"]):
        assert sorted(np.flatnonzero((feder>0.) | fix.any(axis=1))) == sorted(d["supportNodes"])
    linien, raeume = 0, s["raumlasten"]["raeume"]
    for l in s["lasten"]:
        assert not l["lokal"] and not l["punkt"] and l["v"][:2]==[0,0]
        id_ = l["id"]
        teil = teileliste[id_]
        level = je_id[id_]
        F = rhs[:,2,quellen.index(l["fall"])]
        if l["eigengewicht"]:
            assert id_ not in gewichtet
            gewichtet.add(id_)
            q = -teil["wichte"]*teil["b"]
            for k in level:
                n = np.full(3, area[k]/3.)
                if "gewichtshoehe" in l:
                    z = xyz[k,:,2]
                    tief, hoch = l["gewichtshoehe"]
                    poly = teile(teile(list(np.eye(3)),z-tief),hoch-z)
                    n = erstemomente(poly, area[k])
                F[idx[k]] += q*n
        elif l.get("linie"):
            strecke(F, level, idx, xyz, l)
            linien += 1
        elif l.get("raum"):
            r = raeume[l["raum"]["index"]]
            assert r["traeger"] == [id_]
            feld = np.array(r["rand"])
            last = {"G":-1.535, "Q":-2., "QN":-3.}[l["fall"]]
            assert last == l["v"][2] and np.ptp(xyz[level,:,2])<1e-8
            teilflaeche = 0.
            for k in level:
                n = raumgewicht(xyz[k], feld, area[k])
                F[idx[k]] += last*n
                teilflaeche += n.sum()
            pruefe(-last*teilflaeche, l["raum"]["gesamt_kn"], 2e-6, r["nummer"])
        elif id_.endswith("8f24") and l["fall"]=="G" and l["v"][2]==-1.5:
            for k in level:
                F[idx[k]] += -1.5*area[k]/3.
        else:
            raise ValueError(f"Unbekannte Lastart {id_}")
    assert len(raeume)==16 and len(gewichtet)==26 and linien==88
    return rhs,feder,fix

def dreieck(p, teil, axes, A):
    """Direkter Ansatz der drei Kantenintegrale mit intrinsischen Koordinaten.

    Schubanteil (a-c*y, b+c*x) um den Schwerpunkt. Das Integral über eine
    Kante ergibt eine Gleichung für a,b,c. Der quadratische Ansatz der
    Energie wird über das polare Flächenmoment des Dreiecks integriert.
    """
    t, u, n = axes
    x = (p-p.mean(axis=0)) @ axes[:2].T
    phi = np.column_stack([np.ones(3),x])
    grad = np.linalg.inv(phi)[1:]
    steuer = np.zeros((3,18))
    rand = np.empty((3,3))
    eben = np.zeros((6,18))
    for k in range(3):
        j = (k+1)%3
        dx,dy = x[j]-x[k]
        rand[k] = (dx,dy,x[k,0]*dy-x[k,1]*dx)
        steuer[k, 6*k:6*k+3] = -n
        steuer[k, 6*j:6*j+3] = n
        for r in (k,j):
            steuer[k,6*r+3:6*r+6] = .5*(u*dx-t*dy)
        a,b = grad[:,k]
        eben[:3,6*k:6*k+3] = (a*t, b*u, b*t+a*u)
        eben[3:,6*k+3:6*k+6] = (a*u,-b*t,b*u-a*t)
    shear = np.linalg.solve(rand,steuer)
    EY = teil["e_gpa"]*1.e6
    v = teil["nu"]
    h = teil["b"]
    D = EY/(1.-v*v)*np.array([[1.,v,0.],[v,1.,0.],[0.,0.,(1.-v)*.5]])
    B = np.vstack([eben,shear[:2]])
    res = np.empty_like(B)
    res[:3] = h * D @ eben[:3]
    res[3:6] = (h**3 / 12.) * D @ eben[3:]
    C = (5./6.)*EY*h/(2.*(1.+v))
    res[6:] = C * shear[:2]
    var = np.sum(x*x)/12.
    Ke = A*(B.T @ res + C*var*np.outer(shear[2],shear[2]))
    pruefe(Ke, Ke.T, 2e-6, "Symmetrie")
    return Ke,np.vstack([res,C*shear[2]])

def matrix(P, idx, xyz, area, material, ids, axes):
    """Volle 6×6-Blöcke für die Knoten. Nur die obere Hälfte der Kopplungen speichern."""
    K = [dict() for _ in P]
    M = np.empty((len(xyz),9,18))
    lokal = np.empty((len(xyz),18,18))
    for f, (t,p,key,A) in enumerate(zip(idx,xyz,ids,area)):
        dreibein = np.array(axes[key])
        pruefe(dreibein @ dreibein.T, np.eye(3), 1e-10, "Bezugsachsen")
        pruefe(np.cross(p[1]-p[0],p[2]-p[0])/(2.*A), dreibein[2], 1e-8, "Normale")
        ki, M[f] = dreieck(p,material[key],dreibein,A)
        lokal[f] = ki
        for k,r in enumerate(t):
            for j,s in enumerate(t):
                if s < r:
                    continue
                q = ki[6*k:6*k+6, 6*j:6*j+6]
                if s in K[r]:
                    K[r][s] += q
                else:
                    K[r][s] = q.copy()
    return K, M, lokal

def loesen(K, F, feder, fix):
    """Elimination ganzer Knotenblöcke über Schur-Komplemente.

    Kein Aufruf der STRUCT-Bibliotheken. Ein gemeinsamer Abstieg, drei
    rechte Seiten. Es gibt keine künstliche Steifigkeit an Drillfreiheiten.
    """
    n = len(K)
    kanten = [set() for _ in K]
    Q = F.copy()
    for i, row in enumerate(K):
        row[i][2,2] += feder[i]
        freiheitsgrade = np.diag(row[i])
        leer = freiheitsgrade == 0.
        assert np.all(freiheitsgrade >= 0.) and np.all(Q[i,leer] == 0.)
        fix[i] |= leer
        for j in row:
            if j != i:
                kanten[i].add(j)
                kanten[j].add(i)
    for i, row in enumerate(K):
        for j, kij in row.items():
            kij[fix[i],:] = 0.
            kij[:,fix[j]] = 0.
        # Die festgehaltene Zeile enthält nur die Gleichung u_i = 0.
        row[i][fix[i],fix[i]] = 1.
        Q[i,fix[i]] = 0.
    offen = [(len(k),i) for i,k in enumerate(kanten)]
    heapq.heapify(offen)
    rueck = []
    rest = set(range(n))
    while rest:
        deg, i = heapq.heappop(offen)
        if i not in rest or deg != len(kanten[i]):
            continue
        rest.remove(i)
        nn = sorted(kanten[i])
        diag = K[i].pop(i)
        assert np.linalg.eigvalsh(diag).min() > 0.
        inv = np.linalg.inv(diag)
        ge = inv @ Q[i]
        if not nn:
            assert not rest
            rueck.append((i,nn,ge,None))
            break
        zeile = np.hstack([K[i].pop(j) if j>i else K[j].pop(i).T for j in nn])
        folge = inv @ zeile
        rueck.append((i,nn,ge,folge))
        Q[nn] -= (zeile.T @ ge).reshape(-1,6,3)
        gesamt = (zeile.T @ folge).reshape(len(nn),6,len(nn),6)
        for h,j in enumerate(nn):
            k = kanten[j]
            k.discard(i)
            old = len(k)
            k.update(nn)
            k.discard(j)
            if len(k) != old+1:
                heapq.heappush(offen,(len(k),j))
            row = K[j]
            for w in range(h,len(nn)):
                k2 = nn[w]
                block = gesamt[h,:,w,:]
                if k2 in row:
                    row[k2] -= block
                else:
                    row[k2] = -block
    U = np.zeros_like(Q)
    for i,nn,ge,folge in reversed(rueck):
        U[i] = ge if not nn else ge - folge @ U[nn].reshape(-1,3)
    return U, int((~fix).sum())



def energien(P, idx, ids, area, material, rhs, feder, U, F, w):
    """Energie aus den Schnittgrößen mit der äußeren Arbeit vergleichen.

    In dieser linearen Probe wird die Last kontinuierlich von 0 bis zum
    vollen Wert aufgebracht. Keine Lagerwege, keine Initialdehnung.
    """
    t = np.array([material[key]['b'] for key in ids])
    E = np.array([material[key]['e_gpa']*1.e6 for key in ids])
    v = np.array([material[key]['nu'] for key in ids])
    x = P[idx]
    polar = np.sum((x-x.mean(axis=1,keepdims=True))**2,axis=(1,2))/12.
    wechsel = np.einsum('ijk,ijl->kl',rhs,U)
    pruefe(wechsel,wechsel.T,1e-7,"Reziprozität G, Q und QN")
    def eben(A,B,C):
        return A*A+B*B-2.*v*A*B+2.*(1.+v)*C*C
    maxrest = 0.
    H = area*.5/(E*t)
    for namefall, f in w.items():
        Nx,Ny,Nxy,Mx,My,Mxy,Qx,Qy,c = (F @ f).T
        membran = H @ eben(Nx,Ny,Nxy)
        biegung = (H*12./(t*t)) @ eben(Mx,My,Mxy)
        schub = (H*2.*(1.+v)*6./5.) @ (Qx**2+Qy**2+polar*c**2)
        boden = .5 * feder @ ((U[:,2,:] @ f)**2)
        gesamt = membran+biegung+schub+boden
        arbeit = .5 * (f @ wechsel @ f)
        maxrest = max(maxrest,pruefe(gesamt,arbeit,1e-7,"Arbeit / Energie"))
        if namefall in (messfall,"SLS_CHAR-019"):
            print(namefall,"Energien [kNm] Membran, Biegung, Querschub, Bettung, Summe, äußere Arbeit",
                  [round(float(z),9) for z in [membran,biegung,schub,boden,gesamt,arbeit]])
    print("Größte Differenz Energie und Arbeit [kNm]",maxrest)

def halbnetz(d, material, P0, idx0, ids, U0, F0, gewichte):
    """Jede Kante selbst halbieren. Die Reihenfolge der Knoten ist frei.

    Aus den beiden getrennten Lösungen die Verschiebungsunterschiede sowie
    die Norm der Schubdifferenz durch Quadratur nochmals ermitteln.
    """
    alt = d['meshStudy']
    punkte = list(P0)
    kanten = {}
    neu = []
    def mitte(a,b):
        e = tuple(sorted([a,b]))
        if e not in kanten:
            kanten[e] = len(punkte)
            punkte.append((P0[a]+P0[b])/2.)
        return kanten[e]
    for a,b,c in idx0:
        u,v,w = mitte(a,b),mitte(b,c),mitte(c,a)
        neu.extend([[a,u,w],[b,v,u],[c,w,v],[u,v,w]])
    idx = np.array(neu)
    P = np.array(punkte)
    assert len(P)==alt['refined']['nodes'] and len(idx)==alt['refined']['shells']==18976
    ids2 = np.repeat(ids,4)
    xyz = P[idx]
    area = np.linalg.norm(np.cross(xyz[:,1]-xyz[:,0],xyz[:,2]-xyz[:,0]),axis=1)*.5
    print("Gleichmäßige Halbierung mit eigener Knotennummerierung",len(P),"Knoten",len(idx),"Dreiecke",flush=True)
    rhs,feder,fix = lasten(d,material,P,idx,xyz,ids2,area)
    support = np.flatnonzero((feder>0.) | fix.any(axis=1))
    assert len(support)==alt['refined']['supports']
    K, M, lokal = matrix(P,idx,xyz,area,material,ids2,d["surfaceAxesXYZ"])
    U,anz = loesen(K,rhs,feder,fix)
    print("Freie Freiheitsgrade",anz,flush=True)
    Ue = U[idx].reshape(-1,18,3)
    r = np.zeros_like(rhs)
    Fi = (lokal @ Ue).reshape(-1,3,6,3)
    for k in range(3):
        np.add.at(r,idx[:,k],Fi[:,k])
    Ri = r - rhs
    starr = Ri.copy()
    starr[:,2] += feder[:,None]*U[:,2]
    starr[fix] = 0.
    pruefe(starr,0.,1e-6,"Freie Gleichungen im Kontrollnetz")
    print("Rest Freiheiten [kN und kNm]",np.max(np.abs(starr)))
    F = M @ Ue
    del K, M, lokal, Fi, Ue
    energien(P,idx,ids2,area,material,rhs,feder,U,F,gewichte)
    # Vergleich unabhängig von der Knotennummerierung im Kontrollnetz.
    Ualt = np.empty_like(U)
    Ualt[:len(U0)] = U0
    for (a,b),j in kanten.items():
        Ualt[j] = .5*(U0[a]+U0[b])
    achsen = np.array([d['surfaceAxesXYZ'][key][:2]for key in ids2])
    XYZ0 = np.repeat(P0[idx0].mean(axis=1),4,axis=0)
    xyz0 = xyz.mean(axis=1)
    def quer(vektoren, delta):
        z = np.einsum("fkn,fjn->fjk",achsen,delta)
        t = np.stack([-z[:,:,1],z[:,:,0]],axis=-1)
        return vektoren[:,None,6:8] + t*vektoren[:,None,8:9]
    def rms(w):
        return np.sqrt(np.mean(np.sum(w**2,axis=2).reshape(-1,12),axis=1))
    extrem = {}
    teile = {key:np.flatnonzero(ids2==key) for key in material}
    knoten = {k:np.unique(idx[tri]) for k,tri in teile.items()}
    tab = {k:v for k,v in alt['memberEnvelopes']['members'].items()}
    assert set(teile)==set(tab)
    fehler = np.zeros(5)
    fehler_lager = 0.
    ort = (xyz+np.roll(xyz,1,axis=1))*.5
    for n, fall in enumerate(d['cases']):
        w = gewichte[fall]
        # Neue Knotennummern sind hier frei. Lege auch die Gruppen der
        # Auflager erneut aus dem System an, ohne die Zuordnungen zu lesen.
        rq = Ri @ w
        lager = alt["supportBalance"]
        fallwerte = lager["cases"][n]
        assert fallwerte["case"] == fall
        r = {}
        for j,g in enumerate(lager["groups"]):
            org = np.array(g["originM"])
            v = np.zeros(6)
            if g["kind"]=="point":
                defn = d["system"]["lager"][g["pointIndex"]]
                eps = np.linalg.norm(P-defn["ort"],axis=1)
                i = np.argmin(eps)
                assert eps[i]<1e-8
                pruefe(P[i],org,1e-8,"Ort Punktlager")
                v[:] = rq[i]*np.array(defn["fix"])
                if P[i,0]>15.:
                    r[int(P[i,1])] = v[2]
            else:
                assert g["kind"]=="bedding"
                z = -feder*(U[:,2] @ w)
                v[2] = z.sum()
                v[3] = z @ (P[:,1]-org[1])
                v[4] = -z @ (P[:,0]-org[0])
            fehler_lager = max(fehler_lager,pruefe(v,fallwerte["reactions"][j][1],1e-5,"Gruppe "+g["name"]))
        # Die beiden Stützpunkte am Anbau sind als einzige Lager oberhalb
        # der ersten Ebene. G und Q haben auf beiden Netzen dieselbe Lage.
        assert sorted(r)==[2,8]
        c = fallwerte["cuts"][0]
        pruefe(c["originM"],[6.,4.,-1.6],1e-8,"Bezug unten")
        summe = r[2]+r[8]
        m = -2*r[2]+4*r[8]
        fehler_lager = max(fehler_lager,pruefe(c["supports"][1],[0.,0.,summe,m,-10.*summe,0.],1e-5,"Anbau"))
        if fall=="ULS_STR-018":
            print(fall,"Anbau Rz an y=2 und y=8 [kN]",r[2],r[8],"Mx um (6,4,-1.6) [kNm]",m)
        u = 1000.* (U[:,:3] @ w)
        a = F @ w
        b = np.repeat(F0 @ w,4,axis=0)
        ra = quer(a,ort-xyz0[:,None,:])
        rb = quer(b,ort-XYZ0[:,None,:])
        du = np.linalg.norm(1000.*((U[:,:3]-Ualt[:,:3])@w),axis=1)
        dif = du[idx].reshape(-1,12).max(axis=1)
        p = alt["cases"][n]
        assert p["case"] == fall
        ref = np.asarray(p["faceComparison"])
        fehler[:4] = np.maximum(fehler[:4], [pruefe(z,ref[:,j],1e-5 if j<3 else 1e-6,"Feldabstand") for j,z in enumerate([rms(rb),rms(ra),rms(rb-ra),dif])])
        if fall==messfall:
            Q = np.linalg.norm(a[:,6:8],axis=1)
            k = np.argmax(Q*(ids2==wand))
            print(fall,"|Q| Wand [kN/m]",Q[k],"XYZ",xyz[k].mean(axis=0))
        if fall=="SLS_CHAR-019":
            print(fall,"uz min [mm]",u[:,2].min())
        principal = np.abs((a[:,3]+a[:,4])*.5)+np.hypot((a[:,3]-a[:,4])*.5,a[:,5])
        p = {"schale":dict(zip(["Nx","Ny","Nxy","Mx","My","Mxy","Qx","Qy","|M₁,₂|max","|Q|"],[*a[:,:8].T,principal,np.hypot(a[:,6],a[:,7])])),
             "verschiebung":dict(zip(["ux","uy","uz","|u|"],[*u.T,np.linalg.norm(u,axis=1)]))}
        for key in teile:
            gruppen = tab[key]["response"]["familien"]
            familie, = [g for g,v in gruppen.items() if n in v["faelle"]]
            for typ,q in p.items():
                nutze = teile[key] if typ=="schale" else knoten[key]
                for komponente, v in q.items():
                    x = v[nutze]
                    adresse = (key, familie, typ, komponente)
                    lo,hi = extrem.get(adresse, (np.inf, -np.inf))
                    extrem[adresse] = (min(lo,x.min()), max(hi,x.max()))
    for (key,fam,typ,k),v in extrem.items():
        ref = tab[key]["response"]["familien"][fam][typ][k]
        a = [ref[g]['wert'] for g in ['min','max']]
        fehler[4] = max(fehler[4],pruefe(a,v,1e-5,typ+" "+k))
    print("Größte Differenz der Lagerkräfte und -momente [kN, kNm]",fehler_lager)
    print("Hüllwerte",2*len(extrem),"der 26 Bauteile aus allen 27 Fällen")
    print("Max. Differenzen zur Anwendung · RMS alt, RMS neu, RMS des Unterschieds [kN/m], max. Wegdifferenz [mm], Extrema in ihren Einheiten")
    print(fehler,flush=True)

def vergleich(d, name):
    """Erst nach der Lösung werden die Vergleichswerte aus STRUCT verwendet."""
    assert d['syntheticAssumptions'] and not d['release'] and d['system']['norm']['probe']
    assert d['system']['bestaetigt']==d['run'] and not d['bars'] and not d['rigidLinks']
    s = d["system"]
    material = {t["id"]: t for t in s["teile"] if t["rolle"]=="Tragend"}
    assert len(material)==26 and wand in material and len(s['lasten'])==147
    P = np.array(d["pointsM"])
    idx = np.array([f[0] for f in d['faces']])
    ids = np.array([f[2] for f in d['faces']])
    for tri,h,key in d["faces"]:
        assert len(tri)==3 and h == material[key]["b"]
    xyz = P[idx]
    area = np.linalg.norm(np.cross(xyz[:,1]-xyz[:,0],xyz[:,2]-xyz[:,0]),axis=1)*.5
    print(name,d["run"],len(P),"Knoten",len(idx),"Dreiecke",flush=True)
    rhs,feder,fix = lasten(d,material,P,idx,xyz,ids,area)
    print("G, Q, QN [kN]",rhs[:,2,:].sum(axis=0),flush=True)
    K, M, lokal = matrix(P,idx,xyz,area,material,ids,d["surfaceAxesXYZ"])
    U,anz = loesen(K,rhs,feder,fix)
    print("Freie Freiheitsgrade",anz,flush=True)
    assert anz == d["equations"], (anz,d["equations"])
    Ue = U[idx].reshape(-1,18,3)
    r = np.zeros_like(rhs)
    Fi = (lokal @ Ue).reshape(-1,3,6,3)
    for k in range(3):
        np.add.at(r,idx[:,k],Fi[:,k])
    Ri = r - rhs
    starr = Ri.copy()
    starr[:,2] += feder[:,None]*U[:,2]
    starr[fix] = 0.
    pruefe(starr,0.,1e-6,"Freie Gleichungen")
    print("Rest Freiheiten [kN und kNm]",np.max(np.abs(starr)))
    F = M @ Ue
    gewicht = {v['case']:[v['factors'].get(k,0.) for k in quellen] for v in d['designBasis']['combinations']}
    gewicht.update(zip(quellen,np.eye(3)))
    assert set(gewicht)==set(d['cases']) and len(gewicht)==len(d['results'])==27
    energien(P,idx,ids,area,material,rhs,feder,U,F,gewicht)
    werte = np.zeros(7)
    for namefall,sol in zip(d['cases'],d['results']):
        w = gewicht[namefall]
        u = U @ w
        a = F[:,:8] @ w
        b = np.array(sol["mitte"])
        soll = [pruefe(u[:,:3]*1000.,sol["u"],1e-6,"Verschiebung"),
                pruefe(u[:,3:],sol["drehung"],1e-9,"Rotation"),
                pruefe(a[:,:3],b[:,:3],1e-5,"N"),
                pruefe(a[:,3:6],b[:,3:6],1e-5,"M"),
                pruefe(a[:,6:],b[:,6:],1e-5,"Q"),
                pruefe(Ri[d['supportNodes']] @ w,sol["lager"],1e-5,"Reaktionen"),
                pruefe((np.einsum("tijk,tj->tik",Fi[:,:,:3,:],np.array([d['surfaceAxesXYZ'][key][2] for key in ids])) @ w),sol['schalen'],1e-5,"Querkräfte an den drei Ecken")]
        werte = np.maximum(werte,soll)
        if namefall == messfall:
            Q = np.linalg.norm(a[:,6:8],axis=1)
            k = np.argmax(Q*(ids==wand))
            print(namefall,"|Q| Wand [kN/m]",Q[k],"Element",k,"XYZ",xyz[k].mean(axis=0))
        if namefall == "SLS_CHAR-019":
            print(namefall,"uz min [mm]",1000.*u[:,2].min())
    print("Größte absolute Differenz aller 27 Fälle, aller Schalen und Knoten")
    for titel,delta in zip(["u [mm]","Drehung [rad]","N [kN/m]","M [kNm/m]","Q [kN/m]","Lager [kN bzw. kNm]","Eckkräfte [kN]"],werte):
        print(f"  {titel:22s}{delta:.6g}")
    print(flush=True)
    if name=="Haus-Halbierung":
        del lokal, K, M, Fi
        halbnetz(d, material, P, idx, ids, U, F, gewicht)

if __name__=="__main__":
    print("Unabhängige numerische Gegenrechnung auf demselben FE-Netz · NumPy",np.__version__)
    for name in ["Haus-Lastmanager","Haus-Kontrollschnitte","Haus-Folgestufe","Haus-Halbierung"]:
        vergleich(json.loads((ordner/(name+"-Rechendaten.json")).read_bytes()), name)
        gc.collect()
    print("Alle diskreten Rechnungen verglichen. Modellannahmen und Anschlussbemessung bleiben zu prüfen.")
