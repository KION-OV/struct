"""Räumliche Änderung von Verschiebung, Q und Q* zwischen zwei Schalennetzen.

Nur für das synthetische Haus der Anschlussstudie. Bei regulären Stufen
werden die Mittelpunkte der alten Kanten direkt benutzt. Für die örtliche
Verdichtung entstehen die Schnittzellen durch Abschneiden in affinen
Flächenkoordinaten. Alle drei Basislösungen stammen aus Anschlussvergleich.
Der Prüfweg verwendet keine aus STRUCT übernommenen Verformungen. Nur der
abschließende Abgleich liest die berichteten Werte.
"""
import json
import os
from itertools import product

from Hausvergleich import np, ordner, pruefe, teile
from Folgenetz import halbieren, faktoren
from Raumkontrolle import plattendruck
from Schubspur import feld


def zuordnung(netz, punkte, indizes, namen):
    """Unabhängige Nummerierung der Kinder auf die Berichtsnummern abbilden.

    Der Schwerpunkt liefert nur Kandidaten. Entscheidend sind das Bauteil
    und alle drei Eckpunkte, unabhängig von der Reihenfolge. Eine doppelte
    oder unvollständige Zuordnung bricht die Kontrolle ab.
    """
    a=netz["P"][netz["tri"]]
    b=np.asarray(punkte)[np.asarray(indizes)]
    assert a.shape==b.shape==(len(namen),3,3)
    def raster(t):
        return np.floor(t.mean(axis=1)*1.e6).astype(np.int64)
    ort={}
    for i,(name,xyz) in enumerate(zip(namen,raster(b))):
        ort.setdefault((name,*xyz),[]).append(i)
    karte=np.empty(len(b),dtype=np.int64)
    for i,(name,xyz) in enumerate(zip(netz["ids"],raster(a))):
        treffer=ort.get((name,*xyz),[])
        if len(treffer)!=1:
            treffer=[j for delta in product((-1,0,1),repeat=3)
                     for j in ort.get((name,*(xyz+delta)),[])
                     if np.linalg.norm(a[i].mean(axis=0)-b[j].mean(axis=0))<1.e-8]
        assert len(treffer)==1, (name,i,"Keine eindeutige Elementgeometrie")
        karte[i]=treffer[0]
    assert len(np.unique(karte))==len(a), "Nummerierung ist nicht bijektiv"
    abstand=np.linalg.norm(a[:,:,None,:]-b[karte,None,:,:],axis=3)
    pruefe(abstand.min(axis=2),0.,1.e-8,"Eckpunkte im STRUCT-Netz")
    pruefe(abstand.min(axis=1),0.,1.e-8,"Eckpunkte in der Gegenrechnung")
    return karte


def achsen(t):
    normalen=(np.roll(t,-1,axis=1)-t)[:,:,::-1]*[1.,-1.]
    return (normalen/np.linalg.norm(normalen,axis=2,keepdims=True)).swapaxes(1,2)


def ueberdeckung(p, q, e):
    """Intervallüberschneidung auf drei unabhängigen Kantennormalen.

    Die Punkte beider Netze sind auf ganze Nanometer gerundet. Die maximal
    mögliche Abweichung zweier Darstellungen beträgt √3 nm. Eine schmalere
    Überdeckung kann keinen Vergleich diskontinuierlicher Grenzwerte tragen.
    """
    u,v=p @ e,q @ e
    breite=(np.minimum(u.max(axis=-2),v.max(axis=-2))
            -np.maximum(u.min(axis=-2),v.min(axis=-2)))
    return breite.min(axis=-1)>np.sqrt(3.)*1.e-9


def lokal(a, b, ka, kb, basis):
    """Überlagerung auch bei nicht ineinander enthaltenen Dreiecken."""
    ta,tb = a["tri"][ka], b["tri"][kb]
    p,q = a["P"][ta], b["P"][tb]
    u,v = a["U"][ta], b["U"][tb]
    ax = basis[:2].T
    xy,zw = (p-p[0,0]) @ ax, (q-p[0,0]) @ ax
    mi,ma = xy.min(axis=1), xy.max(axis=1)
    lo,hi = zw.min(axis=1), zw.max(axis=1)
    # Homogene Koordinaten für beide Richtungen des affinen Übergangs.
    def homogen(x):
        return np.concatenate([x, np.ones((*x.shape[:2],1))],axis=2)
    qa = np.linalg.inv(homogen(xy))
    qb = homogen(zw)
    ea,eb=achsen(xy),achsen(zw)
    # Die Norm der Ableitung einer Flächenkoordinate ist 1/Höhe.
    raster=np.sqrt(3.)*1.e-9*np.linalg.norm(qa[:,:2,:],axis=1)
    einheit = np.eye(3)
    gewichte=[]
    el=[]
    teile_a = np.zeros(len(ta))
    teile_b = np.zeros(len(tb))
    for j in range(len(tb)):
        kandidaten = np.flatnonzero((ma[:,0]>lo[j,0]-1.e-11) & (mi[:,0]<hi[j,0]+1.e-11)
                                     & (ma[:,1]>lo[j,1]-1.e-11) & (mi[:,1]<hi[j,1]+1.e-11))
        # Die beiden Sätze von Achsen sind nötig, weil auch eine Kante des
        # Kontrollnetzes die Berührung auf der falschen Seite begrenzen kann.
        aktiv=(ueberdeckung(xy[kandidaten],zw[j],ea[kandidaten])
               & ueberdeckung(xy[kandidaten],zw[j],eb[j]))
        for i in kandidaten[aktiv]:
            z = qb[j] @ qa[i]
            z[np.abs(z)<1.e-11]=0.
            if z.max(axis=0).min()<=0.:
                continue
            rx=list(einheit)
            if not np.all(z>=-raster[i]):
                for h in z.T:
                    rx=teile(rx,h)
            for k in range(2,len(rx)):
                n=np.array([rx[0],rx[k-1],rx[k]])
                area=abs(np.linalg.det(n))*b["area"][kb[j]]
                if area<1.e-14:
                    continue
                teile_a[i]+=area
                teile_b[j]+=area
                el.append((i,j,area))
                gewichte.append((n @ z,n))
    pruefe(teile_a,a["area"][ka],1.e-8,"Flächendeckung Grundnetz")
    pruefe(teile_b,b["area"][kb],1.e-8,"Flächendeckung Kontrollnetz")
    i,j = np.array(el,dtype=float).T[:2].astype(int)
    area=np.array(el)[:,2]
    na,nb = np.array(gewichte).swapaxes(0,1)
    ort=nb @ q[j]
    pruefe(na @ p[i],ort,1.e-8,"Ortsidentität")
    return (ort,area,np.einsum("ijk,ikmh->ijmh",na,u[i]),np.einsum("ijk,ikmh->ijmh",nb,v[j]),
            i,j,na,nb)


def felder(d, a, b, ziel=None, schub=None):
    """Pro Fläche exakte Quadratur über die drei Kantenmitten.

    Das Betragsmaximum der affinen Vektordifferenz liegt am Eckpunkt.
    Das Quadrat des Betrags wird mit einer anderen Integrationsregel als
    im Hauptprogramm flächengewichtet ausgewertet.
    """
    fc=faktoren(d)
    f=np.array([fc[n] for n in d["cases"]],dtype=float)
    assert f.shape==(27,3)
    if schub is not None:
        g=d["meshStudy"]["refinedTopology"]
        karte_a=zuordnung(a,d["pointsM"],[t[0] for t in d["faces"]],[t[2] for t in d["faces"]])
        karte_b=zuordnung(b,g["pointsM"],[t[1] for t in g["shells"]],
                          [g["members"][t[0]] for t in g["shells"]])
    regulaer=not d["system"].get("verdichtung")
    if regulaer:
        p,t,k=halbieren(a["P"],a["tri"])
        pruefe(p,b["P"],1.e-8,"Kantenmitten")
        assert np.array_equal(t,b["tri"]) and np.array_equal(np.repeat(a["ids"],4),b["ids"])
        alt=np.concatenate([a["U"],a["U"][k].mean(axis=1)])
    er={name:{} for name in d["cases"]}
    delta={}
    def test(k,x,y,eps=1.e-6):
        delta[k]=max(delta.get(k,0.),pruefe(x,y,eps,k))
    def rms(w):
        mittel=0.5*(w+np.roll(w,1,axis=1))
        # Drei Basisfälle, einschließlich aller Kreuzterme.
        gram=np.einsum("kjab,kjac,k->bc",mittel,mittel,area)/(3*area.sum())
        return np.sqrt(np.maximum(0.,np.einsum("ib,bc,ic->i",f,gram,f)))

    def quer(daten, index, auswahl, gewicht):
        # Schubspuren aus der unabhängigen SVD des ganzen Bauteils.
        mat=next(w for w in d["system"]["teile"] if w["id"]==name)
        aktiv=[l for l in d["system"]["lasten"] if l["id"]==name]
        lasten=()
        if abs(basis[2,2])>1.e-9:
            lasten=plattendruck(d,daten,mat,basis,index,aktiv)[0]
        rek,roh=feld(daten,index,basis,pruefe,*lasten)
        def punktwerte(x):
            if gewicht is None:
                return x[auswahl]
            return np.einsum("ijk,ikmh->ijmh",gewicht,x[auswahl])
        return punktwerte(roh),punktwerte(rek)

    def schubvergleich(x,y,stern):
        # Zwei Grenzwerte an derselben Kante haben verschiedene
        # Dreieckszuordnungen. Die berichtete Spur muss wirklich zu einem
        # der maximalen Vektorpaare in der Nähe dieser Stelle gehören.
        r1,r2,rd=[rms(z) for z in (x,y,y-x)]
        x,y=x.reshape(-1,2,3),y.reshape(-1,2,3)
        typ="Q* " if stern else "Q "
        for nr,(fall,koef) in enumerate(zip(d["cases"],f)):
            u,v=x @ koef,y @ koef
            dif=np.linalg.norm(v-u,axis=1)
            maximum=dif.max()
            ref,fein=np.linalg.norm(u,axis=1).max(),np.linalg.norm(v,axis=1).max()
            if stern:
                h=schub[nr]["members"][name]["mesh"]
                elemente=h["faces"]
                assert schub[nr]["case"]==fall
                rmswert,maxwert=h["differenceRmsKnM"],h["maxDifferenceKnM"]
                rgr,mgr=h["rmsLimitKnM"],h["maxLimitKnM"]
                grenzwerte=h["rmsExceeded"],h["maxExceeded"]
                punkt, links, rechts=h["atM"],h["reference"],h["refined"]
            else:
                h=ziel[nr]["shearFields"][name]
                elemente=h["elements"]
                if regulaer:
                    # Je verfeinertem Dreieck genau ein Mutterelement.
                    # Eine zusätzliche Schnittfläche bedeutete z. B. einen
                    # Rundungsstreifen längs einer gemeinsamen Netzkante.
                    assert h["cells"]==len(kb), (name,fall,"Schnittzellen",h["cells"],len(kb))
                test("Q Spitzen je Netz",[ref,fein],[h["referenceMax"],h["refinedMax"]],4.e-5)
                rmswert,maxwert=h["differenceRms"],h["maxDifference"]
                rgr,mgr=h["limit"],h["maxLimit"]
                grenzwerte=h["exceeded"],h["maxExceeded"]
                punkt, links, rechts=h["xyzM"],h["referenceQ"],h["refinedQ"]
                test("Q RMS Felder",[r1[nr],r2[nr]],[h["referenceRms"],h["refinedRms"]],2.e-5)
            test(typ+"Fläche",area.sum(),h["areaM2"])
            test(typ+"RMS Änderung",rd[nr],rmswert,2.e-5)
            test(typ+"Maximum",maximum,maxwert,4.e-5)
            ix=np.flatnonzero(abs(dif-maximum)<4.e-5)
            pos=np.linalg.norm(ort[ix]-punkt,axis=1)
            paar=(karte_a[ka[ia[ix//3]]]==elemente[0]) & (karte_b[kb[ib[ix//3]]]==elemente[1])
            ids=ix[(pos<1.e-7) & paar]
            assert len(ids), (name,fall,typ,punkt,elemente,"Kein übereinstimmender Fundort und kein passendes Ufer")
            j=ids[(np.linalg.norm(u[ids]-links,axis=1)+np.linalg.norm(v[ids]-rechts,axis=1)).argmin()]
            test(typ+"Werte am Maximum",[u[j],v[j]],[links,rechts],5.e-5)
            lim=d["system"]["schnitte"]["grenzen"]
            gr=lim["kraft_kn_m"]+lim["relativ_prozent"]*np.array(
                    [max(r1[nr],r2[nr]),max(ref,fein)])/100.
            test(typ+"Ziele",gr,[rgr,mgr],1.e-5)
            assert list(grenzwerte)==[bool(rd[nr]>gr[0]),bool(maximum>gr[1])]
    assert set(a["ids"])==set(b["ids"]) and len(set(a["ids"]))==26
    namen=set(a["ids"])
    for name in sorted(namen):
        ka=np.flatnonzero(a["ids"]==name)
        kb=np.flatnonzero(b["ids"]==name)
        basis=np.asarray(d["surfaceAxesXYZ"][name])
        if regulaer:
            tri=b["tri"][kb]
            ort,area=b["P"][tri],b["area"][kb]
            u,v=alt[tri],b["U"][tri]
            # Geometrie der vier Kinder gemäß halbieren().
            t=np.eye(3)
            r,s,w=(t+np.roll(t,-1,axis=0))*0.5
            kind=np.array([[t[0],r,w],[r,t[1],s],[w,s,t[2]],[r,s,w]])
            ia=np.repeat(np.arange(len(ka)),4)
            ib=np.arange(len(kb))
            na,nb=np.tile(kind,(len(ka),1,1)),None
            pruefe(na @ a["P"][a["tri"][ka[ia]]],ort,1.e-8,"Ortsidentität")
        else:
            ort,area,u,v,ia,ib,na,nb=lokal(a,b,ka,kb,basis)
        r1,r2,rd=[rms(x) for x in (u,v,v-u)]
        ort=ort.reshape(-1,3)
        if schub is not None:
            qa,ra=quer(a,ka,ia,na)
            qb,rb=quer(b,kb,ib,nb)
            schubvergleich(qa,qb,False)
            schubvergleich(ra,rb,True)
        w1,w2=u.reshape(-1,3,3),v.reshape(-1,3,3)
        for ii,(fall,koef) in enumerate(zip(d["cases"],f)):
            va,vb=w1 @ koef,w2 @ koef
            diff=np.linalg.norm(vb-va,axis=1)
            i=int(diff.argmax())
            spitze=[np.linalg.norm(x,axis=1).max() for x in [va,vb]]
            z=er[fall][str(name)]=dict(areaM2=float(area.sum()),referenceRmsMm=float(r1[ii]),
                    refinedRmsMm=float(r2[ii]),differenceRmsMm=float(rd[ii]),
                    referencePeakMm=float(spitze[0]),refinedPeakMm=float(spitze[1]),
                    maxDifferenceMm=float(diff[i]),atM=ort[i].tolist(),
                    referenceMm=va[i].tolist(),refinedMm=vb[i].tolist(),differenceMm=(vb[i]-va[i]).tolist())
            if ziel is None:
                continue
            h=ziel[ii]
            assert h["case"]==fall and set(h["displacementFields"])==namen
            g=h["displacementFields"][name]
            if regulaer:
                assert g["cells"]==len(kb), (name,fall,"Wegvergleich",g["cells"],len(kb))
            for k in ("areaM2","referenceRmsMm","refinedRmsMm","differenceRmsMm",
                      "referencePeakMm","refinedPeakMm","maxDifferenceMm"):
                test(k,z[k],g[k])
            # Bei Gleichstand ist jede Stelle mit demselben Maximalwert zulässig.
            ix=np.flatnonzero(abs(diff-diff[i])<1.e-6)
            ent=np.linalg.norm(ort[ix]-np.asarray(g["atM"]),axis=1)
            j=ix[ent.argmin()]
            test("Fundort m",ort[j],g["atM"],1.e-7)
            for k,m in (("referenceMm",va),("refinedMm",vb),("differenceMm",vb-va)):
                test(k,m[j],g[k])
            lim=d["system"]["schnitte"]["grenzen"]
            for typ,dif,bez in (("rms",rd[ii],max(r1[ii],r2[ii])),("max",diff[i],max(spitze))):
                gr=lim["weg_mm"]+lim["relativ_prozent"]*bez/100.
                test("Ziel mm",gr,g[typ+"LimitMm"])
                assert bool(dif>gr)==g[typ+"Exceeded"]
    return er,delta

def zusammenfassung(er):
    for art in ("SLS_CHAR","SLS_FREQ","SLS_QP","ULS_STR"):
        alle=[(f,k,w) for f,q in er.items() if f.startswith(art+"-") for k,w in q.items()]
        fall,teil,ort=max(alle,key=lambda z:z[2]["maxDifferenceMm"])
        print(art,fall,teil,json.dumps(ort,ensure_ascii=False),flush=True)


if __name__=="__main__":
    from Anschlussvergleich import rechnung
    name=os.environ.get("STRUCT_GEGENRECHNUNG","Haus-Anschlussraum")
    if name not in ("Haus-Anschlussraum","Haus-Wandfuss","Haus-Anschluss-Plus",
                    "Haus-Anschluss-Folge","Haus-Punkt-Folge","Haus-Anschluss-Standard",
                    "Haus-Raumgrenze","Haus-Raumfolge"):
        raise ValueError("Nur die sechs synthetischen Testprojekte verwenden.")
    with (ordner/(name+"-Rechendaten.json")).open("rb") as f:
        d=json.load(f)
    m=d["meshStudy"]
    assert m["run"]==d["run"]==d["designBasis"]["run"] and m["comparisonRun"]!=d["run"]
    # Beide Grundlösungen unabhängig aus Eingaben und Netz berechnen.
    del d["results"],d["sectionBalance"],d["memberEnvelopes"]
    m.pop("supportSensitivity",None)
    schub=m.pop("sectionBalance")["shearRecovery"]["cases"]
    m.pop("memberEnvelopes",None)
    z=[{k:v[k] for k in ("case","displacementFields","shearFields")} for v in m.pop("cases")]
    a=rechnung(d,0,True)
    b=rechnung(d,1,True)
    e,delta=felder(d,a,b,z,schub)
    zusammenfassung(e)
    print("Größte absolute Differenzen zur Anwendung",json.dumps(delta,ensure_ascii=False),flush=True)
