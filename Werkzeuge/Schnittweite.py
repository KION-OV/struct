"""Längenabdeckung auf dem Schnittrand des synthetischen Hauses überprüfen.

Schnittgeraden in den Bauteilebenen, Intervallüberlagerung aller Paare.
Das Vergleichsprogramm benutzt die Netzgeometrie, aber weder die geordneten
Segmente noch die bei der FEM verwendete Zuordnung der Schnittflächen.
Benötigt Python 3.10 und NumPy 1.24 oder neuer. Aufruf wie Raumnetze.py.
"""
from collections import defaultdict
import csv
import json
import sys
import numpy as np
# Die übrigen Prüfwerkzeuge erhalten nur den Eingabeordner.
csv_ziel = sys.argv.pop() if __name__=="__main__" and len(sys.argv)==3 else None
from Hausvergleich import ordner, pruefe
from Raumkontrolle import gerade
from Raumnetze import QUELLE, kontext, text


def abschnitte(m, plane, achsen):
    xyz, namen = m
    mitte = np.array(plane["punkt"])
    r, y, z = plane["kasten"]["halb_m"]
    assert abs(r-y)+abs(r-z)<1.e-8 and plane["normale"]==[1,0,0] and plane["kasten"]["quer"]==[0,1,0]
    p = xyz-mitte
    rand = np.all((p.min(axis=1)<=r+1.e-8) & (p.max(axis=1)>=-r-1.e-8),axis=1)
    rand &= (np.max(np.abs(p),axis=(1,2)) >= r-1.e-8)
    teile = defaultdict(list)
    for i in np.flatnonzero(rand):
        name = namen[i]
        basis = np.array(achsen[name])
        for j in range(3):
            for vor in (1,-1):
                q = list(gerade(p[i],r,basis,j,vor))
                if not q:
                    continue
                assert len(q)==2
                n = basis[:2].T @ q[0][2]
                t = np.cross(basis[2], n)
                m0 = (q[0][3]+q[1][3])*.5
                a = t @ m0
                b = q[0][1]
                weite = np.ptp(p[i] @ np.stack((t,n),axis=1),axis=0)
                seite = ("+" if vor==1 else "−")+"XYZ"[j]
                teile[name,seite].append((i,a-b,a+b,*weite,*(mitte+m0-a*t),*t))
    return teile


def nebeneinander(a,b,z):
    # Die Testkörper sind je Schnittseite eben. Gleichzeitige Überdeckung
    # über alle Intervallpaare unabhängig von Sortierung und Elementindex.
    x,y = np.array(a),np.array(b)
    pruefe(x[:,5:],y[0,5:],1.e-7,"Gerade vorher")
    pruefe(y[:,5:],x[0,5:],1.e-7,"Gerade nachher")
    assert [len(x),len(y)] == z["pieces"]
    links = np.maximum(x[:,None,1],y[None,:,1])
    rechts = np.minimum(x[:,None,2],y[None,:,2])
    mass = np.maximum(rechts-links,0.)
    pruefe(mass.sum(axis=1),x[:,2]-x[:,1],1.e-7,"Schnittdeckung vorher")
    pruefe(mass.sum(axis=0),y[:,2]-y[:,1],1.e-7,"Schnittdeckung nachher")
    differenz = x[:,None,3:5] - y[None,:,3:5]
    kleiner = np.all(differenz>1.e-8,axis=2)
    gleich = np.all(np.abs(differenz)<=1.e-8,axis=2)
    gruppen = [mass[u].sum() for u in (kleiner, gleich, ~(kleiner|gleich))]
    pruefe(gruppen,[z["finerM"],z["sameM"],z["otherM"]],1.e-7,"Längen der Gruppen")
    pruefe(mass.sum(),z["lengthM"],1.e-7,"Schnittlänge")
    pruefe(gruppen[0]/mass.sum(),z["finerShare"],1.e-7,"Anteil")
    assert z["fullyFiner"]==bool(np.all(kleiner[mass>2.e-9]))
    verh = np.max(y[None,:,3:5]/x[:,None,3:5],axis=2)
    q = z["critical"]
    pruefe(verh[mass>2.e-9].max(),q["largestRatio"],1.e-6,"Größtes Verhältnis")
    i,j = [int(np.flatnonzero(e[:,0]==k).item()) for e,k in zip([x,y],q["faces"])]
    assert mass[i,j]>0.
    pruefe(x[i,3:5],q["referenceM"],1.e-7,"Kritisches Element vorher")
    pruefe(y[j,3:5],q["refinedM"],1.e-7,"Kritisches Element nachher")
    pruefe(verh[i,j],q["largestRatio"],1.e-6,"Verhältnis am Ort")
    punkte = np.array([q["fromM"],q["toM"]])
    soll = x[0,5:8]+np.array([links[i,j],rechts[i,j]])[:,None]*x[0,8:]
    if (punkte[1]-punkte[0]) @ x[0,8:]<0.:
        punkte = punkte[::-1]
    pruefe(punkte,soll,1.e-7,"Fundort an der Schnittgeraden")


def lesen(nr):
    name = QUELLE[nr]
    with (ordner/(name+"-Rechendaten.json")).open("rb") as f:
        d = json.load(f)
    kontext(d,nr)
    m = d["meshStudy"]
    neu = m["refinedTopology"]
    assert neu["run"]==m["comparisonRun"]
    a = (np.array(d["pointsM"])[[x[0] for x in d["faces"]]], [x[2] for x in d["faces"]])
    b = (np.array(neu["pointsM"])[[x[1] for x in neu["shells"]]],
         [neu["members"][x[0]] for x in neu["shells"]])
    anzahl=0
    for v in m["sectionBalance"]["cuts"]:
        p=v["plane"]
        if "kasten" not in p:
            continue
        anzahl+=1
        assert p in d["system"]["schnitte"]["ebenen"]
        x,y=[abschnitte(g,p,d["surfaceAxesXYZ"]) for g in (a,b)]
        stuecke=v["boundary"]["meshResolution"]
        assert len(stuecke)==len(x)==len(y) and x.keys()==y.keys()
        for z in stuecke:
            k=(z["member"],z["side"])
            nebeneinander(x.pop(k),y.pop(k),z)
            q=z["critical"]
            # Das erste Zeichen einer CSV-Zelle darf keinen Formelausdruck
            # einleiten. Den Drehsinn in der lokalen Kastenbasis erhalten.
            assert z["side"] in ("+X", "−X", "+Y", "−Y", "+Z", "−Z")
            zeile={"Entwurf":name,"Raum":p["name"],"PLAN-ID":z["member"],"Seite":"Seite "+z["side"],
                   "Lauf A":d["run"],"Lauf B":m["comparisonRun"],"Dreiecke A":len(a[0]),"Dreiecke B":len(b[0]),
                   "Stücke A":z["pieces"][0],"Stücke B":z["pieces"][1],"Länge [m]":z["lengthM"],
                   "Feiner [m]":z["finerM"],"Gleiche Breiten [m]":z["sameM"],"Sonstige [m]":z["otherM"],
                   "Feiner [%]":z["finerShare"]*100.,"Durchgehend feiner":"ja" if z["fullyFiner"] else "nein",
                   "Kritisches Verhältnis":q["largestRatio"],"Element A":q["faces"][0],"Element B":q["faces"][1]}
            for n,code,l in (("Vorher","referenceM",("längs","quer")),("Nachher","refinedM",("längs","quer")),
                             ("Von","fromM","XYZ"),("Bis","toM","XYZ")):
                for richtung,wert in zip(l,q[code]):
                    zeile[f"{n} {richtung} [m]"]=wert
            yield zeile
    assert anzahl==6


if __name__=="__main__":
    if len(sys.argv)!=2 or not __debug__:
        raise SystemExit("python Schnittweite.py Beispielordner [neue.csv]")
    zeilen=[]
    for nr,name in enumerate(QUELLE):
        z=list(lesen(nr))
        ok=sum(x["Durchgehend feiner"]=="ja" for x in z)
        print(name,ok,"von",len(z),"Seiten durchgehend feiner",flush=True)
        zeilen.extend(z)
    if csv_ziel:
        tabelle = [[text(v) for v in x.values()] for x in zeilen]
        with open(csv_ziel,"x",newline="",encoding="utf-8-sig") as f:
            w=csv.writer(f,delimiter=";")
            w.writerow(zeilen[0].keys())
            w.writerows(tabelle)
