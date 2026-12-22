"""Dritte Netzstufe am synthetischen Haus mit dem unabhängigen Prüfprogramm.

Diese Berechnung wurde ursprünglich für den Stand mit maximal 20.000
Elementen erstellt. Die x64-Anwendung kann die dritte Stufe inzwischen
auch selbst lösen, bei unverändertem Modell und ausreichendem Speicher.
Nur für das in Hausvergleich.py beschriebene Beispiel mit Punktlagern.
Voraussetzungen wie dort, zusätzlich Lagervergleich.py, 64-Bit-Python
und freier Arbeitsspeicher (mindestens 3 GiB vorsehen). Keine Installation
weiterer Bibliotheken. Ausgaben auf der Konsole, keine Eingabeänderung.
"""
import gc
import json
from Hausvergleich import ordner, np, lasten, matrix, loesen, pruefe, quellen, energien, wand
from Lagervergleich import netze, reaktionen, rand

def einlesen():
    d = json.loads((ordner / "Haus-Halbierung-Rechendaten.json").read_bytes())
    assert d["syntheticAssumptions"] and not d["designApproved"] and not d["release"]
    assert d["run"]=="sha256:9e56bf20e8449bec9ea0d41dd21919caad0ddc58d2e96102b274de095d5afff4"
    a = d["meshStudy"]
    assert a["run"]==d["run"] and len(d["faces"])==4744 and len(d["cases"])==27
    assert a["refined"]["shells"]==18976 and a["refined"]["nodes"]==9690
    assert a["ziel"]["limits"]["weg_mm"]==.1 and a["ziel"]["limits"]["relativ_prozent"]==5.
    assert a["ziel"]["limits"]["kraft_kn"]==a["ziel"]["limits"]["moment_knm"]==2.
    assert a["ziel"]["limits"]["kraft_kn_m"]==5.
    # Nur die Eingaben, die früher geprüften äußeren Lasten der Freischnitte
    # und die Vergleichswerte behalten. Keine Elementmatrix aus STRUCT.
    v = {k:d[k] for k in ("pointsM","faces","system","designBasis","surfaceAxesXYZ","cases")}
    v["bilanz"] = a["supportBalance"]["cases"]
    v["vorher"] = a["memberEnvelopes"]["members"]
    v["u0"] = np.asarray([d["results"][d["cases"].index(f)]["u"] for f in quellen]).transpose(1,2,0)
    # Die Ausgangsstufe kommt aus dem vorher einzeln nachgerechneten
    # Bericht. Das Schubfeld aus den FE-Freiheiten der Kellerwand bilden.
    from Hausvergleich import dreieck
    r = d["results"][d["cases"].index("ULS_STR-008")]
    P,T,ids = next(netze(d))
    x = P[T]
    a = np.linalg.norm(np.cross(x[:,1]-x[:,0],x[:,2]-x[:,0]),axis=1)*.5
    bewegung = np.column_stack((.001*np.array(r["u"]),r["drehung"]))
    teil = next(t for t in d["system"]["teile"] if t["id"]==wand)
    h = np.zeros((len(T),9))
    for k in np.flatnonzero(ids==wand):
        _,m = dreieck(x[k],teil,np.array(d["surfaceAxesXYZ"][wand]),a[k])
        h[k] = m @ bewegung[T[k]].ravel()
        pruefe(h[k,:8], r["mitte"][k], 1e-5, "Grundnetz 8f09")
    v["h0"],v["a0"]=h,a
    return v

def halbieren(P, T):
    """Kanten einmal teilen. Ort der neuen Knoten aus den Eltern bestimmen."""
    paar = np.stack([T, np.roll(T,-1,axis=1)],axis=-1).reshape(-1,2)
    k,inv = np.unique(np.sort(paar,axis=1),axis=0,return_inverse=True)
    a,b,c = T.T
    i,j,h = inv.reshape(-1,3).T+len(P)
    neu = np.column_stack((a,i,h, i,b,j, h,j,c, i,j,h)).reshape(-1,3)
    return np.vstack((P, P[k].mean(axis=1))), neu, k

def rechnen(d, P, tri, ids):
    material = {t["id"]: t for t in d["system"]["teile"] if t["rolle"]=="Tragend"}
    assert len(material)==26 and set(ids)==set(material)
    xyz = P[tri]
    area = np.linalg.norm(np.cross(xyz[:,1]-xyz[:,0],xyz[:,2]-xyz[:,0]),axis=1)*.5
    pruefe(area.sum(),720.692772156,1e-6,"Nettoflächen")
    print("Netz mit",len(P),"Knoten und",len(tri),"Dreiecken. Integriere Einwirkungen.",flush=True)
    f, ks, fix = lasten(d,material,P,tri,xyz,ids,area)
    print("Äußere Lasten Z [kN]", f[:,2].sum(axis=0),flush=True)
    print("Stelle die Steifigkeitsmatrix auf.",flush=True)
    K,M,lokal = matrix(P,tri,xyz,area,material,ids,d["surfaceAxesXYZ"])
    print("Eliminiere freie Bewegungen. Die drei Basisfälle verwenden dieselbe Matrix.",flush=True)
    U,n = loesen(K,f,ks,fix)
    print("Freie Freiheitsgrade",n,flush=True)
    del K
    R = reaktionen(f,ks,fix,U,lokal,tri)
    del lokal
    H = M @ U[tri].reshape(-1,18,3)
    del M
    energien(P,tri,ids,area,material,f,ks,U,H,faktoren(d))
    # Das Gleichgewicht hier nur aus den tatsächlich zurückgehaltenen
    # Freiheitsgraden und der Bettung bilden, ohne freie Restkräfte.
    st = np.where(fix[:,:,None],R,0.)
    st[:,2] -= ks[:,None]*U[:,2]
    summe = (st+f).transpose(2,0,1)
    pruefe(summe[:,:,:3].sum(axis=1),0.,1e-5,"Gleichgewicht F")
    pruefe((np.cross(P,summe[:,:,:3])+summe[:,:,3:]).sum(axis=1),0.,1e-5,"Gleichgewicht M")
    result = np.stack((f[:,2].sum(axis=0), P[:,1] @ f[:,2], -P[:,0] @ f[:,2]))
    gc.collect()
    return dict(P=P,tri=tri,ids=ids,area=area,U=1000.*U[:,:3],H=H,R=st[:,2],ks=ks,n=n,last=result)

def faktoren(d):
    w = {v["case"]:[v["factors"].get(k,0.) for k in quellen] for v in d["designBasis"]["combinations"]}
    w.update(zip(quellen,np.eye(3)))
    assert set(w)==set(d["cases"])
    return w

def schnitte(d, modell, stufe):
    rz = [a.item() for a in rand(modell["P"],False)]
    a = modell["R"][rz]
    fac = faktoren(d)
    f = {}
    for q in d["bilanz"]:
        fall = q["case"]
        r1,r2 = a @ fac[fall]
        f[fall] = []
        for j,c in enumerate(q["cuts"]):
            assert c["geometric"]
            pruefe(c["originM"], [6.,4.,[-1.60,1.50,4.70][j]],1e-7,"Ursprung")
            pruefe(c["external"][0],c["external"][1],2e-6,"Netzunabhängige Lastgrenze")
            # Nur die vertikalen Punktlager am Anbau liegen über Schnitt 1.
            lager = np.array([0.,0.,r1+r2,4.*r2-2.*r1,-10.*(r1+r2),0.]) if j==0 else np.zeros(6)
            v = np.add(c["external"][0],lager)
            if stufe==2:
                pruefe(v,c["internal"][1],1e-5,"Geschossmoment und -kraft Netz 2")
            f[fall].append(v)
        if fall in ("ULS_STR-008","ULS_STR-018"):
            print(fall,"Rz [kN] an y=2, y=8",r1,r2,"unterster Schnitt Fz, Mx, My",f[fall][0][2:5])
    return f

def plattendrehung(r, fall, fac):
    """Ausgleichsebene nur für den vertikalen Anteil der Bodenbewegung.

    Die Wichtung erfolgt über die Einflussfläche, da ks hier konstant ist.
    w = w0 + rx (y - 4) - ry (x - 6), rx und ry in Milliradiant.
    """
    t = r["ks"]>0.
    x,y,z = r["P"][t].T
    pruefe(z,-3.1,1e-8,"Bettungsebene")
    g = np.sqrt(r["ks"][t])
    A = np.column_stack((np.ones_like(x),y-4.,6.-x))
    w = r["U"][t,2] @ fac[fall]
    fit,_,rang,_ = np.linalg.lstsq(A*g[:,None],w*g,rcond=None)
    assert rang==3
    return fit

def probe(d, r, fall, fac, stufe):
    F = r["H"] @ fac[fall]
    U = r["U"] @ fac[fall]
    w = r["ids"]==wand
    Q = np.linalg.norm(F[:,6:8],axis=1)
    x = r["P"][r["tri"]].mean(axis=1)
    q = np.argmax(Q*w)
    k = np.argmax(Q)
    u = np.argmin(U[:,2])
    if stufe==2:
        if fall=="ULS_STR-008":
            pruefe(Q[q],d["vorher"][wand]["response"]["familien"]["ULS_STR"]["schale"]["|Q|"]["max"]["wert"],1e-4,"Querkraft Netz 2")
        if fall=="SLS_CHAR-019":
            test = min(t["response"]["familien"]["SLS_CHAR"]["verschiebung"]["uz"]["min"]["wert"] for t in d["vorher"].values())
            pruefe(U[u,2],test,1e-6,"Absenkung Netz 2")
    if fall=="ULS_STR-008":
        print(fall,"Schwerpunktspitze an 8f09 [kN/m]",Q[q],"XYZ",x[q])
        print(fall,"Maximum im Haus",r["ids"][k][-4:],Q[k],"XYZ",x[k])
    if fall=="SLS_CHAR-019":
        print(fall,"Tiefster Punkt",U[u,2],"mm, XYZ",r["P"][u])
        print("Ausgleichsebene an der Bettung w0 [mm], rx und ry [mrad]",plattendrehung(r,fall,fac))

def vergleiche(d, a, b, kanten):
    """Jeder Ort des feineren Netzes hat einen eindeutigen Vergleichswert."""
    s2 = schnitte(d,a,2)
    s3 = schnitte(d,b,3)
    pruefe(a['last'],b['last'],1e-5,"Gleiche Kräfte und Momente in den Basisfällen")
    fac = faktoren(d)
    for i,r in enumerate([a,b], 2):
        print("Netz",i)
        for fall in ("ULS_STR-008","SLS_CHAR-019"):
            probe(d,r,fall,fac,i)
    u_alt = np.concatenate((a["U"],a["U"][kanten].mean(axis=1)))
    assert np.array_equal(np.repeat(a["ids"],4),b["ids"])
    pruefe(np.concatenate((a["P"],a["P"][kanten].mean(axis=1))),b["P"],1e-9,"Verschachtelung")
    pruefe(a["area"]*.25,b["area"][::4],1e-11,"Fläche nach Teilung")
    # Die Extremstellen linearer Komponenten sowie des Betrags des
    # Differenzvektors liegen an Ecken des gemeinsamen FE-Rasters.
    ids = set(b["ids"])
    e = {k:np.flatnonzero(b["ids"]==k) for k in sorted(ids)}
    knoten = {k:np.unique(b["tri"][ee]) for k,ee in e.items()}
    ort = b["P"][b["tri"]]
    punkt = (ort+np.roll(ort,1,axis=1))*.5
    basis = np.asarray([d["surfaceAxesXYZ"][k][:2]for k in b["ids"]])
    def quer(ursprung):
        v = np.einsum("fkn,fjn->fjk",basis,punkt-ursprung[:,None,:])
        return np.stack([-v[:,:,1],v[:,:,0]],axis=-1)
    q2 = quer(np.repeat(a["P"][a["tri"]].mean(axis=1),4,axis=0))
    q3 = quer(ort.mean(axis=1))
    def rms(f,k):
        return np.sqrt(b["area"][k] @ np.mean(np.sum(f[k]**2,axis=2),axis=1)/b["area"][k].sum())
    gzt = [0,0]
    qoffen = set()
    wege = {}
    gross = [0.,None,None]
    for fall in d["cases"]:
        v = fac[fall]
        if fall.startswith("ULS_STR"):
            links = np.asarray(s2[fall])
            rechts = np.asarray(s3[fall])
            delta = np.abs(links-rechts)
            dif = delta-(2.+.05*np.maximum(np.abs(links),np.abs(rechts)))
            gzt[0]+=np.count_nonzero(dif[:,:3]>0.)
            gzt[1]+=np.count_nonzero(dif[:,3:]>0.)
            print(fall,"Differenz Mx unten",rechts[0,3]-links[0,3],"kNm, Ziel",delta[0,3]-dif[0,3])
            # Dreipunktregel an Kantenmitten integriert das Quadrat des
            # affinen Schubfeldes über jedes Kinddreieck exakt.
            q = np.repeat(a["H"] @ v,4,axis=0)
            r = b["H"] @ v
            ha = q[:,None,6:8] + q2*q[:,None,8:9]
            hb = r[:,None,6:8] + q3*r[:,None,8:9]
            ab = ha-hb
            for key,teil in e.items():
                m2,m3,ds = rms(ha,teil),rms(hb,teil),rms(ab,teil)
                if ds>5.+.05*max(m2,m3):
                    qoffen.add(key)
                if fall=="ULS_STR-008" and key==wand:
                    print("8f09 über die Wand, RMS Netz 2, Netz 3, Differenz [kN/m]",m2,m3,ds)
        if fall.startswith("SLS_CHAR"):
            ua,ub = u_alt @ v, b["U"] @ v
            du = ub-ua
            norm = np.linalg.norm(du,axis=1)
            p = np.argmax(norm)
            if norm[p]>gross[0]:
                gross = [norm[p],fall,b["P"][p]]
            limit = .1+.05*np.maximum(np.abs(ua),np.abs(ub))
            diff = np.abs(du)-limit
            for key,t in knoten.items():
                i,j = np.unravel_index(diff[t].argmax(),(len(t),3))
                k = t[i]
                if diff[k,j]>0. and (key not in wege or wege[key][0]<diff[k,j]):
                    wege[key]=(float(diff[k,j]),fall,"xyz"[j],float(du[k,j]),b["P"][k])
    print("GZT über Ziel in 90 Vergleichen je Größe. Kraft, Moment:",*gzt)
    print("GZT Flächen mit mindestens einer Schubfeldüberschreitung",len(qoffen),"von",len(e))
    print("Größte Wegänderung [mm] an derselben Stelle im GZG",*gross)
    print("Flächen mit mindestens einer Überschreitung der Wegkomponenten im GZG",len(wege),"von",len(e))
    for k in wege:
        print(k[-4:],"über Ziel [mm], Fall, Richtung, Differenz [mm], XYZ [m]",*wege[k])
    # Kinematische Zerlegung, nur ergänzend zur absoluten Verformung.
    fall="SLS_CHAR-019"
    v = fac[fall]
    rx = plattendrehung(b,fall,fac)[1]-plattendrehung(a,fall,fac)[1]
    dach = next(t for k,t in knoten.items() if k.endswith("8f24"))
    y = (b["U"][dach,1]-u_alt[dach,1])@v
    print(fall,"Dach Δuy min/Mittel der Knoten/max [mm]",y.min(),y.mean(),y.max())
    print("Reine Drehung um X der Bettungsebene ergäbe am Dach Δuy [mm]",-rx*(6.18+3.1))
    print("Die Differenz der Ausgleichsebenen erklärt keine lokale Kausalität.")
    print("Zusatzstufe im Prüfprogramm. Keine Bemessungsfreigabe.")

def wandwerte(r, h):
    """Erster Messbereich aus dem ursprünglichen 0,75-m-Netz, in global X/Z.

    Die affine Schubspannung wird in Resultierenden je Meter ausgewertet.
    Die Knotenkräfte sind Beiträge der Wand vor Abzug der äußeren Lasten.
    """
    from Hausvergleich import raumgewicht
    pos = np.flatnonzero(r["ids"]==wand)
    ort = r["P"][r["tri"][pos]]
    p = ort[:,:,(0,2)]
    feld = h[pos]
    mittel = p.mean(axis=1)
    peak = np.linalg.norm(feld[:,6:8],axis=1)
    bezug = np.array([[8.,-3.1],[8.4,-2.38],[8.,-2.38]])
    delta = p-mittel[:,None,:]
    rand = feld[:,None,6:8] + feld[:,None,8:9]*np.stack([-delta[:,:,1],delta[:,:,0]],axis=-1)
    # Anteil am Fuß über die virtuelle Arbeit eines Einheitswegs
    # in Wandnormalenrichtung auf der vollständigen unteren Kante.
    f = 0.
    q = np.zeros(2)
    a = 0.
    for i,tri in enumerate(p):
        fl = r["area"][pos[i]]
        gr = np.linalg.inv(np.column_stack([np.ones(3),tri-tri.mean(axis=0)]))[1:]
        unten = np.abs(tri[:,1]+3.1)<1e-8
        f += fl*(gr @ unten) @ feld[i,6:8]
        if tri[:,1].min() < -2.38 and tri[:,0].min() < 8.40:
            gew = raumgewicht(tri,bezug,fl)
            q += gew @ rand[i]
            a += gew.sum()
    pruefe(a,.144,1e-9,"Identische Bezugsfläche")
    return [float(peak.max()),float(np.linalg.norm(q)/a),float(f)]

def ueberblick(d, a, b):
    """Drei Zahlenreihen aus identischen Einwirkungen und identischer Lagerung."""
    fac = faktoren(d)
    f = "ULS_STR-008"
    uj = "SLS_CHAR-019"
    g = "ULS_STR-018"
    pruefe(d["surfaceAxesXYZ"][wand],[[1.,0.,0.],[0.,0.,1.],[0.,-1.,0.]],1.e-9,"Wandachsen")
    e = next(q["cuts"][0] for q in d["bilanz"] if q["case"]==g)
    assert e["geometric"]
    # Im Ausgangsnetz die aktiven Federflächen aus der Bodenplatte neu bilden.
    p,tri,ids = next(netze(d))
    bpl = next(t for t in d["system"]["teile"] if t.get("bettung"))
    assert bpl["id"].endswith("8f25")
    t = tri[ids==bpl["id"]]
    aa = p[t[:,1]]-p[t[:,0]]
    bb = p[t[:,2]]-p[t[:,0]]
    ks = np.zeros(len(p))
    np.add.at(ks,t,np.linalg.norm(np.cross(aa,bb),axis=1)[:,None]*bpl["bettung"]["ks"]*1000./6.)
    basis = dict(P=p,tri=tri,ids=ids,ks=ks,U=d["u0"])
    w = fac[uj]
    lv = []
    for i,r in enumerate([basis,a,b]):
        ort = r["P"]
        z = r["U"] @ w
        ebene = plattendrehung(r,uj,fac)
        dach = r["tri"][np.char.endswith(r["ids"],"8f24")]
        x = ort[dach]
        area = np.linalg.norm(np.cross(x[:,1]-x[:,0],x[:,2]-x[:,0]),axis=1)*.5
        u_y = area @ z[dach,1].mean(axis=1)/area.sum()
        # Derselbe Gebäudehöhenbezug über der Bettungsmitte.
        starr = -ebene[1]*(6.18+3.1)
        if i==0:
            s = e["supports"][0]
            r2 = (4.*s[2]-s[3])/6.
            r8 = s[2]-r2
            q = wandwerte(r|{"area":d["a0"]},d["h0"])
            pruefe(q,[746.394499,453.349,310.60835],.001,"Wandwerte Netz 1")
        else:
            r2,r8 = [float((r["R"][k]@fac[g]).item()) for k in rand(ort,False)]
            q = wandwerte(r,r["H"] @ fac[f])
        m = e["external"][0][3]-2.*r2+4.*r8
        if not i==2:
            pruefe(m,e["internal"][i][3],1.e-5,"Bilanz")
        lv.append(dict(nodes=len(ort),triangles=len(r["tri"]),maxQ=q[0],meanQ=q[1],foot=q[2],
                       Rz2=r2,Rz8=r8,Mx=m,uz=z[:,2].min(),avgRoofY=u_y,rx=ebene[1],dyRotation=starr))
    print("Drei Netze 1, 2 und 3. Zunahmen und Abnahmen jeweils mit Vorzeichen.")
    print("ULS_STR-008 |Q| Spitze und |Q mittel| [kN/m], F Fuß [kN]")
    print("ULS_STR-018 Rz Anbau bei y=2 und y=8 [kN], Mx Schnitt 1 [kNm]")
    print("SLS_CHAR-019 min uz, mittleres uy Dach [mm], Bettung rx [mrad], Drehanteil am Dach [mm]")
    for k in lv[0]:
        print(k, *(f"{v[k]:.9f}" for v in lv))
    return lv

def an_ort(r, ort):
    """Unabhängige Flächenkoordinaten auf den waagrechten Platten des Beispiels."""
    t = r["tri"][r["ids"]==ort["id"]]
    e = r["P"][t]
    p = np.asarray(ort["punkt"])
    pruefe(e[:,:,2],p[2],1.e-8,"Messhöhe")
    t = t[((e.min(axis=1)-1.e-9 <= p) & (e.max(axis=1)+1.e-9 >= p)).all(axis=1)]
    werte = []
    for z in t:
        A = np.column_stack((r["P"][z,:2],np.ones(3)))
        u = np.linalg.solve(A, r["U"][z].reshape(3,9))
        # Die affine Funktion jeder der drei Verschiebungen auf dem
        # Element separat bestimmen. Alle Treffer müssen denselben Weg liefern.
        w = np.linalg.solve(A.T, np.r_[p[:2],1.])
        if w.min() >= -1.e-8:
            werte.append((np.r_[p[:2],1.] @ u).reshape(3,3))
    assert werte,ort
    pruefe(werte,werte[0],1.e-7,"Mehrere Dreiecke am Messpunkt")
    return werte[0]

def gewichteter_fit(r, id):
    """Alle sechs Komponenten als gewichteter linearer Ausgleich per SVD."""
    t = r["tri"][r["ids"]==id]
    x = r["P"][t]
    A = .5*np.linalg.norm(np.cross(x[:,1]-x[:,0],x[:,2]-x[:,0]),axis=1)
    w = np.bincount(t.ravel(),np.repeat(A/3.,3),minlength=len(r["P"]))
    ok = w>0.
    p = r["P"][ok]
    w = w[ok]/A.sum()
    mitte = w @ p
    v = p-mitte
    rot = np.cross(np.eye(3)[None,:,:],v[:,None,:]).transpose(0,2,1)
    X = np.concatenate((np.broadcast_to(np.eye(3),rot.shape),rot),axis=2).reshape(-1,6)
    y = r["U"][ok].reshape(-1,3)
    g = np.sqrt(np.repeat(w,3))[:,None]
    fit,_,rank,_ = np.linalg.lstsq(g*X,g*y,rcond=None)
    assert rank==6
    rest = (y-X@fit).reshape(-1,3,3)
    return dict(centreM=mitte, areaM2=A.sum(),nodeCount=len(v),faceCount=len(A)),fit,rest,w,p

def wege(d, a, b):
    """Wegnachrechnung ausschließlich für die acht gestellten Messaufträge."""
    datei = ordner/"Haus-Geschosswege-Rechendaten.json"
    u = json.loads(datei.read_bytes())
    z = u["meshStudy"]
    assert u["syntheticAssumptions"] and not u["designApproved"] and not u["release"]
    assert u["run"]==z["run"]==u["system"]["bestaetigt"]==u["sectionBalance"]["run"]
    assert z["sectionBalance"]["run"]==z["comparisonRun"]!=u["run"]
    for k in ("pointsM","faces","cases","designBasis","surfaceAxesXYZ"):
        if k=="designBasis":
            assert u[k]["run"]==u["run"] and u[k]["combinations"]==d[k]["combinations"]
        else:
            assert u[k]==d[k],k
    for k,t in d["system"].items():
        if k=="schnitte":
            assert {name:value for name,value in u["system"][k].items() if name!="wege"}==t
        elif k not in ("name","bestaetigt"):
            assert u["system"][k]==t,k
    paare = u["system"]["schnitte"]["wege"]
    assert len(paare)==8 and len(d["cases"])==27
    zeilen = [obj["sectionBalance"]["movementPairs"] for obj in (u,z)]
    assert all([e["pair"] for e in w]==paare and all(not e["designApproved"] for e in w) for w in zeilen)
    del u,z
    p,t,ids = next(netze(d))
    modelle = [dict(P=p,tri=t,ids=ids,U=d["u0"]),a,b]
    fac = faktoren(d)
    ueber = {r["case"]:r["kind"] for r in d["designBasis"]["combinations"]}
    mwert = 0.
    count = 0
    def check(v,wert):
        nonlocal mwert
        mwert = max(mwert,pruefe(v,wert,1.e-6,"Wegvergleich"))
    ergebnisse = []
    for stufe,r in enumerate(modelle):
        id = paare[0]["bezugsplatte"]
        assert id.endswith("8f25")
        geo,fit,rest,w,p = gewichteter_fit(r,id)
        zeile = []
        for j,q in enumerate(paare):
            assert q["bezugsplatte"]==id and q["richtung"] in ("Horizontal","Z")
            ua,ub = (an_ort(r,q[k]) for k in ("a","b"))
            D = np.subtract(q["b"]["punkt"],q["a"]["punkt"])
            L = np.linalg.norm(D)
            lot = np.linalg.norm(D[:2])<1.e-8
            if stufe < 2:
                tst = zeilen[stufe][j]
                check(tst["lengthM"],L)
                check(tst["axis"],D/L)
                assert tst["vertical"]==lot and tst["reference"]["memberId"]==id
                for k,v in geo.items():check(tst["reference"][k],v)
                assert len(tst["cases"])==len(fac)
            lastfaelle = {}
            for k,fall in enumerate(d["cases"]):
                v = fac[fall]
                aweg,bweg = ua@v,ub@v
                weg = bweg-aweg
                x = fit @ v
                rot = np.cross(x[3:],D)
                delta = np.linalg.norm(rest @ v,axis=1)
                h = np.linalg.norm(weg[:2])
                zahl = h if q["richtung"]=="Horizontal" else weg[2]
                lim = []
                fam = ueber.get(fall)
                if fam in ("SLS_CHAR","SLS_FREQ","SLS_QP"):
                    i = ("SLS_CHAR","SLS_FREQ","SLS_QP").index(fam)
                    n = q["laenge_durch"][i]
                    if n>0.:lim.append(1000.*L/n)
                    if q["grenze_mm"][i]>0.:lim.append(q["grenze_mm"][i])
                if stufe<2:
                    e = tst["cases"][k]
                    assert e["case"]==fall
                    if fam:assert e["family"]==fam
                    for name,soll in dict(aMm=aweg,bMm=bweg,relativeMm=weg,horizontalMm=h,
                                          lengthChangeMm=weg@(D/L),selectedMm=zahl).items():
                        check(e[name],soll)
                    if lim:
                        check(e["limitMm"],min(lim))
                        check(e["utilization"],abs(zahl)/min(lim))
                    else:assert e["limitMm"] is None and e["utilization"] is None
                    if lot:check(e["relativeHorizontalMrad"],h/L)
                    else:assert e["relativeHorizontalMrad"] is None
                    dreh = e["rotation"]
                    check(dreh["movementMm"],rot)
                    check(dreh["remainingMm"],weg-rot)
                    for key,soll in dict(meanMm=x[:3],rotationMrad=x[3:],
                                         rmsResidualMm=np.sqrt(w@(delta**2)), largestResidualMm=delta.max()).items():
                        check(dreh["fit"][key],soll)
                    pos = dreh["fit"]["largestResidualAtM"]
                    jj = np.linalg.norm(p-pos,axis=1).argmin()
                    check(p[jj],pos)
                    check(delta[jj],delta.max())
                    count += 1
                lastfaelle[fall] = dict(value=zahl,du=weg.tolist(),rot=rot.tolist(),
                                        limit=min(lim) if lim else None,rms=np.sqrt(w@(delta**2)))
            zeile.append(dict(name=q["name"],cases=lastfaelle))
        ergebnisse.append(zeile)
    assert count==432
    print("Messungen.",count,"Zeilen mit STRUCT verglichen. Größte absolute Rechendifferenz",mwert)
    print("SLS_CHAR-019. Ausgewählte Relativwege in mm, danach die Anteile der Drehung in XYZ je Netz.")
    for i,q in enumerate(paare):
        f = [j[i]["cases"]["SLS_CHAR-019"] for j in ergebnisse]
        print(q["name"],*(round(float(x["value"]),7) for x in f), "Grenze", f[0]["limit"])
        print("  Drehanteil",*(np.round(x["rot"],7).tolist() for x in f))
    for j,liste in enumerate(ergebnisse):
        anz = sum(1 for x in liste for t in x["cases"].values() if t["limit"] and abs(t["value"])>t["limit"])
        print("Netz",j+1,"· Überschreitungen synthetischer Weggrenzen",anz,
              "· Rest der Ausgleichsbewegung, RMS [mm] SLS_CHAR-019",liste[0]["cases"]["SLS_CHAR-019"]["rms"])
    return ergebnisse

def gzg_feld(d,a,b,kanten):
    """Prüfung der Wegdifferenz auch im Inneren der ebenen Dreiecke.

    Kriterium |ub−ua| − 0.05 max(|ua|,|ub|) − 0.1 je Komponente in mm.
    Das entspricht 0.975 |ub−ua| − 0.025 |ub+ua| − 0.1. Auf jeder Seite
    der Geraden ub+ua=0 ist der Ausdruck konvex. Außer den Eckpunkten
    sind daher höchstens die Schnitte mit dieser Geraden zu untersuchen.
    """
    t = b["tri"]
    i,j = t.ravel(),np.roll(t,-1,axis=1).ravel()
    alt = np.concatenate((a["U"],a["U"][kanten].mean(axis=1)))
    fac = faktoren(d)
    for fam in ("SLS_CHAR","SLS_FREQ","SLS_QP"):
        hoch = (-np.inf,)
        betroffen = set()
        for fall in d["cases"]:
            if not fall.startswith(fam):continue
            u,v = alt @ fac[fall],b["U"] @ fac[fall]
            for k in range(3):
                delta = (v-u)[:,k]
                w = (v+u)[:,k]
                gr = np.abs(delta)-.05*np.maximum(np.abs(v[:,k]),np.abs(u[:,k]))-.1
                wert = gr[i].copy()
                w0,w1 = w[i],w[j]
                q = np.flatnonzero(w0*w1<0.)
                s = w0[q]/(w0[q]-w1[q])
                kreuz = .975*np.abs((1.-s)*delta[i[q]]+s*delta[j[q]])-.1
                wert[q] = np.maximum(wert[q],kreuz)
                betroffen.update(b["ids"][np.flatnonzero(wert>0.)//3])
                h = wert.argmax()
                if wert[h]>hoch[0]:
                    z = 0. if wert[h]==gr[i[h]] else w0[h]/(w0[h]-w1[h])
                    p = (1.-z)*b["P"][i[h]]+z*b["P"][j[h]]
                    hoch = (float(wert[h]),fall,"xyz"[k],p.tolist())
        print(fam,"vollständiges Feld · Flächen über Ziel",len(betroffen),
              "größter Wert |Differenz| minus Toleranz [mm]",*hoch)

def gesamt():
    d=einlesen()
    gc.collect()
    P,T,ids=list(netze(d))[1]
    a=rechnen(d,P,T,ids)
    neu,tri,kanten=halbieren(P,T)
    assert len(tri)==75904 and len(neu)<40000
    b=rechnen(d,neu,tri,np.repeat(ids,4))
    vergleiche(d,a,b,kanten)
    gzg_feld(d,a,b,kanten)
    ueberblick(d,a,b)
    if (ordner/"Haus-Geschosswege-Rechendaten.json").is_file():
        wege(d,a,b)

if __name__=="__main__":
    gesamt()
