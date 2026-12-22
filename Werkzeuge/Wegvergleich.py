"""Unabhängige Wege und Durchbiegungen im synthetischen Haus.

Für alle Messaufträge in Anschlussvergleich. Die Bezugsgerade wird aus
den berechneten Endwegen eines zusammenhängenden Materialbereichs gebildet.
Eine Öffnung beendet diesen Bereich. Messfenster setzen die Sehne nicht
zurück. Auch hier stammen keine Endwege aus den FE-Ergebnisdateien.
"""
from Folgenetz import an_ort, gewichteter_fit, np


def messpaare(d, bericht, r, fac, check):
    vorgaben = d["system"]["schnitte"]["wege"]
    werte = bericht["movementPairs"]
    assert len(vorgaben)==8 and [q["pair"] for q in werte]==vorgaben
    ref = vorgaben[0]["bezugsplatte"]
    geo, fit, rest, w, p = gewichteter_fit(r, ref)
    for mess, aus in zip(vorgaben, werte):
        assert mess["bezugsplatte"] == ref == aus["reference"]["memberId"]
        assert mess["richtung"] in ("Horizontal","Z") and not aus["designApproved"]
        assert len(aus["cases"]) == len(fac)
        for k,v in geo.items():
            check("Bezugsplatte",aus["reference"][k],v,1.e-6)
        ab = np.subtract(mess["b"]["punkt"],mess["a"]["punkt"])
        l = np.linalg.norm(ab)
        check("Messlänge m",aus["lengthM"],l,1.e-7)
        check("Messachse",aus["axis"],ab/l,1.e-8)
        lot = np.linalg.norm(ab[:2]) < 1.e-8
        assert aus["vertical"] == lot
        u,v = (an_ort(r,mess[k]) for k in ("a","b"))
        for j,g in enumerate(fac):
            a = aus["cases"][j]
            assert a["case"] == d["cases"][j]
            diff = (v-u) @ g
            h = np.linalg.norm(diff[:2])
            wert = h if mess["richtung"]=="Horizontal" else diff[2]
            for k, soll in dict(aMm=u@g,bMm=v@g,relativeMm=diff,horizontalMm=h,
                                lengthChangeMm=diff@(ab/l),selectedMm=wert).items():
                check("Messwege mm",a[k],soll,1.e-6)
            if lot:
                check("Drift mrad",a["relativeHorizontalMrad"],h/l,1.e-6)
            else:
                assert a["relativeHorizontalMrad"] is None
            grenzen = []
            for i,familie in enumerate(("SLS_CHAR","SLS_FREQ","SLS_QP")):
                if a["case"].startswith(familie+"-"):
                    assert a["family"] == familie
                    if mess["laenge_durch"][i]>0.:
                        grenzen.append(1000.*l/mess["laenge_durch"][i])
                    if mess["grenze_mm"][i]>0.:
                        grenzen.append(mess["grenze_mm"][i])
            if grenzen:
                check("Wegziel mm",a["limitMm"],min(grenzen),1.e-6)
                check("Wegverhältnis",a["utilization"],abs(wert)/min(grenzen),1.e-6)
            else:
                assert a["utilization"] is None and a["limitMm"] is None
            x = fit@g
            rot = np.cross(x[3:],ab)
            dreh = a["rotation"]
            check("Drehanteil mm",dreh["movementMm"],rot,1.e-6)
            check("Um Drehung bereinigter Weg mm",dreh["remainingMm"],diff-rot,1.e-6)
            check("Rotation mrad",dreh["fit"]["rotationMrad"],x[3:],1.e-6)
            fehler = np.linalg.norm(rest@g,axis=1)
            check("Starrkörperrest mm",dreh["fit"]["rmsResidualMm"],np.sqrt(w@(fehler**2)),1.e-6)
            pos = dreh["fit"]["largestResidualAtM"]
            k = np.linalg.norm(p-pos,axis=1).argmin()
            check("Starrkörperort m",p[k],pos,1.e-7)
            check("Rest am gewählten Punkt mm",fehler[k],fehler.max(),1.e-6)


def sehnen(l, schnitte, normal, fac, check):
    # Die vom unabhängigen Geradenschnitt gelieferten Intervalle
    # zusammenfassen. Bei durchgehenden Kanten beide Grenzwerte prüfen.
    reihen = []
    for lo,hi,a,b in sorted(schnitte,key=lambda v:v[0]):
        if not reihen or lo > reihen[-1][-1][0]+1.e-7:
            reihen.append([(lo,a)])
        else:
            assert abs(lo-reihen[-1][-1][0])<1.e-7
            check("Anschlussweg mm",reihen[-1][-1][1],a,1.e-6)
        reihen[-1].append((hi,b))
    assert len(reihen)==len(l["spansM"])>0
    for i,reihe in enumerate(reihen):
        x = np.array([s for s,_ in reihe])
        y = np.array([v for _,v in reihe])
        check("Sehne ab A in m",[x[0],x[-1]],l["spansM"][i],1.e-6)
        anteil = ((x-x[0])/(x[-1]-x[0]))[:,None,None]
        rel = y-(y[0]+anteil*(y[-1]-y[0]))
        for z,g in zip(l["cases"],fac):
            assert len(z["spans"])==len(reihen)
            w = z["spans"][i]
            check("Sehnenende mm",y[0]@g,w["u0Mm"],1.e-6)
            check("Sehnenende mm",y[-1]@g,w["u1Mm"],1.e-6)
            for name,ort,a in (("chordZMm","chordZAtM",(rel@g)[:,2]),
                               ("chordNormalMm","chordAtM",(rel@g)@normal),
                               ("normalMm","normalAtM",(y@g)@normal)):
                check("Sehne Maximum mm",abs(w[name]),np.max(abs(a)),1.e-6)
                assert x[0]-1.e-6<=w[ort]<=x[-1]+1.e-6
                check("Sehne am gewählten Ort mm",w[name],np.interp(w[ort],x,a),1.e-6)
