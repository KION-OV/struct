"""Synthetische Lagerstudie für das PLAN-Haus. Nur lokale Dateien lesen.

Vorhersage aus dem ersten Hausmodell mit unabhängigen Knotenbedingungen.
Erst danach die tatsächliche Lösung der Variante B zum Vergleich öffnen.
Benötigt Hausvergleich.py, Python ab 3.10, NumPy ab 1.24.
"""
import gc
import json
from Hausvergleich import ordner, np, lasten, matrix, loesen, pruefe, quellen, energien

def netze(d):
    """Erste Stufe aus dem Grundnetz, zweite durch eigene Kantenteilung."""
    punkte = list(d["pointsM"])
    tri = [f[0] for f in d["faces"]]
    ids = np.asarray([f[2] for f in d["faces"]])
    yield np.asarray(punkte), np.asarray(tri), ids
    kanten = {}
    neu = []
    def mitte(a,b):
        e = tuple(sorted([a,b]))
        if e not in kanten:
            kanten[e] = len(punkte)
            punkte.append(((np.asarray(punkte[a])+punkte[b])*.5).tolist())
        return kanten[e]
    for a,b,c in tri:
        x,y,z = mitte(a,b),mitte(b,c),mitte(c,a)
        neu.extend([[a,x,z],[x,b,y],[z,y,c],[x,y,z]])
    yield np.asarray(punkte), np.asarray(neu), np.repeat(ids,4)

def rand(P, variant):
    """Vertikale Randbedingung in X = 16 m auf z = −0,22 m."""
    am_rand = (np.abs(P[:,0]-16.)<1e-8) & (np.abs(P[:,2]+.22)<1e-8)
    laenge = .6 if variant else 0.
    return [np.flatnonzero(am_rand & (np.abs(P[:,1]-y)<laenge+1e-8)) for y in (2.,8.)]

def reaktionen(F, feder, fix, U, lokal, idx):
    """Reaktionen aus allen Elementkräften ohne die äußere Knotenlast."""
    r = -F.copy()
    element = (lokal @ U[idx].reshape(-1,18,3)).reshape(-1,3,6,3)
    for k in range(3):
        np.add.at(r,idx[:,k],element[:,k])
    rest = r.copy()
    rest[:,2] += feder[:,None]*U[:,2]
    rest[fix] = 0.
    pruefe(rest,0.,1e-6,"Freie Gleichungen")
    return r

def rechnung(d,P,tri,ids,netz):
    material = {t["id"]: t for t in d["system"]["teile"] if t["rolle"]=="Tragend"}
    xyz = P[tri]
    area = np.linalg.norm(np.cross(xyz[:,1]-xyz[:,0],xyz[:,2]-xyz[:,0]),axis=1)*.5
    F, ks, fix0 = lasten(d,material,P,tri,xyz,ids,area)
    K,M,lokal = matrix(P,tri,xyz,area,material,ids,d["surfaceAxesXYZ"])
    gewichte = {v["case"]:[v["factors"].get(k,0.) for k in quellen] for v in d["designBasis"]["combinations"]}
    gewichte.update(zip(quellen,np.eye(3)))
    assert set(gewichte)==set(d["cases"]) and len(gewichte)==27
    reihen = {}
    for typ in ("A","B"):
        r = rand(P,typ=="B")
        assert all(len(v)==(2+netz if typ=="B" else 1) for v in r)
        fix = fix0.copy()
        for v in r:
            fix[v,2] = True
        assert np.count_nonzero(fix[:,2]) == sum(len(v) for v in r)
        vertikal = fix[:,2] | (ks>0.)
        # Die Materialsteifigkeit ist in A und B identisch. Nur die
        # fixierten Freiheitsgrade im Gleichungslöser unterscheiden sich.
        kopie = [{j:k.copy() for j,k in row.items()} for row in K]
        U,n = loesen(kopie,F,ks,fix)
        del kopie
        R = reaktionen(F,ks,fix,U,lokal,tri)
        H = M @ U[tri].reshape(-1,18,3)
        print("Netz",netz,"Lager",typ,"Freiheitsgrade",n,flush=True)
        energien(P,tri,ids,area,material,F,ks,U,H,gewichte)
        for fall in d["cases"]:
            w = gewichte[fall]
            r_z = R[:,2] @ w
            q = np.concatenate(r)
            fl = r_z[q].sum()
            # Resultierende über jeder Auflagerspur mitsamt Achsmoment.
            mx = (P[q,1]-4.) @ r_z[q]
            linien = [[float(r_z[I].sum()),float((P[I,1]-y)@r_z[I])]
                      for I,y in zip(r,(2.3,7.7) if typ=="B" else (2.,8.))]
            row = reihen.setdefault(fall,{})
            row[typ] = {"n":n,"z":float(1000.*(U[:,2]@w).min()),
                        "Rz":float(fl),"Lager":linien,
                        "MinRz":float(r_z[vertikal].min()), "Mx":float(mx)}
        if typ=="A":
            UA = U
            HA = H
    del K, M, lokal
    achsen = np.array([d["surfaceAxesXYZ"][key][:2] for key in ids])
    abstand = xyz-xyz.mean(axis=1)[:,None,:]
    lokal = np.einsum("fkn,fjn->fjk",achsen,abstand)
    quer = np.stack([-lokal[:,:,1],lokal[:,:,0]],axis=-1)
    for fall,row in reihen.items():
        w = gewichte[fall]
        du = np.max(np.abs(1000.*((U[:,:3]-UA[:,:3])@w)),axis=0)
        q = (H-HA)@w
        schale = np.max(np.abs(q[:,:6]),axis=0)
        schub = np.max(np.abs(q[:,None,6:8] + quer*q[:,None,8:9]),axis=(0,1))
        row["aenderung"] = np.r_[du,schale,schub].tolist()
        row["dMx"] = row["B"]["Mx"] - row["A"]["Mx"]
        if fall in ("ULS_STR-008","ULS_STR-018","SLS_CHAR-019"):
            print(fall, "Rz B [kN]", row["B"]["Rz"], "Δ Mx [kNm]",row["dMx"],
                  "min uz [mm]",row["A"]["z"],row["B"]["z"],flush=True)
    return reihen

def vorhersage():
    d = json.loads((ordner/"Haus-Halbierung-Rechendaten.json").read_bytes())
    assert d["syntheticAssumptions"] and d["run"]=="sha256:9e56bf20e8449bec9ea0d41dd21919caad0ddc58d2e96102b274de095d5afff4"
    ret = []
    for i,netz in enumerate(netze(d)):
        ret.append(rechnung(d,*netz,i))
        gc.collect()
    return ret

def abgleichen(w):
    d = json.loads((ordner/"Haus-Lagerannahmen-Rechendaten.json").read_bytes())
    assert d["syntheticAssumptions"] and not d["designApproved"] and not d["release"]
    z = d["meshStudy"]
    v = z["supportSensitivity"]
    assert v["schema"]=="kionov.support-sensitivity/1" and not v["designApproved"]
    assert v["primaryRuns"]==[d["run"],z["comparisonRun"]]
    assert len(set(v["primaryRuns"]+v["variantRuns"]))==4
    a = z["supportBalance"]
    b = v["supportBalance"]
    assert not a["open"] and not b["open"] and not b["designApproved"]
    assert len(v["cases"])==len(a["cases"])==len(b["cases"])==len(d["cases"])==27
    x = d["system"]["kontrollnetz"]["lagerbild"]
    assert x["punkte"]==d["system"]["lager"][:2] and len(x["linien"])==2
    for i,line in enumerate(x["linien"]):
        pruefe(line["a"],[16.,(2.,8.)[i],-.22],1e-8,"Linienanfang")
        pruefe(line["b"],[16.,(2.6,7.4)[i],-.22],1e-8,"Linienende")
        assert line["fix"]==[False,False,True] and not any(line["feder"])
    fehler = {"R":0., "u":0., "NMQ":0., "Schnitt":0.}
    def vgl(g,x,y):
        fehler[g]=max(fehler[g],pruefe(x,y,1e-5,g))
    comp=["ux","uy","uz","Nx","Ny","Nxy","Mxx","Myy","Mxy","Qx","Qy"]
    for k,fall in enumerate(d["cases"]):
        r = v["cases"][k]
        assert fall==r["case"]==a["cases"][k]["case"]==b["cases"][k]["case"]
        assert len(r["sections"])==3
        for n in range(2):
            q = w[n][fall]
            eff = r["responses"][n]
            for i,typ in enumerate(("A","B")):
                val=q[typ]
                t=(a,b)[i]
                assert val["n"]==v["equations"][i][n]
                vgl("u",val["z"],eff["lowestZ"][i]["value"])
                sn=t["cases"][k]["cuts"][0]
                vgl("R",[0.,0.,val["Rz"],val["Mx"],-10.*val["Rz"],0.],sn["supports"][n])
                vgl("R",np.zeros(6),t["cases"][k]["residual"][n])
                if i==1:
                    vgl("R",val["MinRz"],eff["variantVerticalMin"]["value"])
                    nr = [j for j,g in enumerate(t["groups"]) if g["kind"]=="line"]
                    assert len(nr)==2
                    for j in nr:
                        g=t["groups"][j]
                        s=g["lineIndices"][0]
                        vgl("R",[0.,0.,*val["Lager"][s],0.,0.],t["cases"][k]["reactions"][j][n])
            for i,name in enumerate(comp):
                h=eff["differences"][name]
                g="u" if i<3 else "NMQ"
                vgl(g,h["variant"]-h["primary"],h["change"])
                vgl(g,q["aenderung"][i],abs(h["change"]))
            for i,s in enumerate(r["sections"]):
                # Nur der unterste Schnitt hat Auflager oberhalb der Ebene.
                dF=q["B"]["Rz"]-q["A"]["Rz"]
                delta=[0.,0.,dF,q["dMx"],-10.*dF,0.] if i==0 else np.zeros(6)
                vgl("Schnitt",delta,s["modelDifference"][n])
                vgl("Schnitt",np.subtract(s["variant"][n],s["primary"][n]),delta)
                vgl("Schnitt",np.subtract(s["modelDifference"][1],s["modelDifference"][0]),s["interaction"])
                vgl("Schnitt",np.subtract(s["meshChangeVariant"],s["meshChangePrimary"]),s["interaction"])
        if fall in ("ULS_STR-008","ULS_STR-018","SLS_CHAR-019"):
            s=r["sections"][0]
            print(fall,"Geschossschnitt 1 · Mx [kNm] in A und B, jeweils Grund- und Kontrollnetz")
            print("  A", [q[3] for q in s["primary"]], "B",[q[3] for q in s["variant"]])
            print("  Δ Lager", [q[3] for q in s["modelDifference"]], "Wechselwirkung",s["interaction"][3])
    print("Größte absolute Differenzen zu STRUCT, jeweils in Ausgabeeinheit",fehler)
    print("Vier Gesamtläufe, 27 Fälle, 3 Schnitte. Synthetische Lagerung. Keine Bemessungsfreigabe.")

if __name__=="__main__":
    abgleichen(vorhersage())
