"""Neun Netze des synthetischen Hauses an denselben Kontrollräumen vergleichen.

Python ab 3.10, nur Standardbibliothek. Erster Parameter ist der Ordner mit
den fünf Rechenausgaben. Optionaler zweiter Parameter ist eine neue CSV-Datei.
Keine Ersatzrechnung und kein eigener Tragfähigkeitsnachweis.
"""
from pathlib import Path
import csv
import json
import math
import sys


LOKAL = (" Entlang des Kellerwandfußes werden im räumlichen Abstand 0,60 m alle "
         "Schalen lokal dreimal und im Kontrollnetz viermal halbiert. Das übrige Haus "
         "behält sein Grundraster. Die Abweichung ist daher nur für diese lokale Änderung aussagekräftig.")
KASTEN = (" Synthetische Netzstudie. Entlang der Fußlinie und in beiden "
          "72-cm-Räumen einschließlich 18 cm Zugabe auf jeder Seite werden die "
          "Schalen dreimal lokal halbiert, im Kontrollnetz viermal. Alle Geschosse "
          "bleiben gekoppelt. Die zusätzliche Verfeinerung verändert keine Last und keinen Freischnitt.")
FOLGE = (" Synthetische Netzstudie. Im ganzen Haus Teilung zwei. Zusätzlich werden "
         "die Schalen um die Fußlinie und in den beiden 72-cm-Räumen einschließlich "
         "18 cm Zugabe auf jeder Seite zweimal lokal halbiert, im Kontrollnetz dreimal. "
         "Die Werte der getrennten Untersuchung mit Teilung eins haben dieselbe Sollteilung "
         "im Kern der Ecke. Übergänge prüfen.")
QUELLE = ("Haus-Anschluss-Plus", "Haus-Anschluss-Folge", "Haus-Anschlussraum",
          "Haus-Raumgrenze", "Haus-Raumfolge")
GROESSEN = ("Q", "Fx", "Fy", "Fz", "Mx", "My", "Mz")
WEGE = {"balance": "Bilanz", "raw": "Direktes Feld", "recovered": "Feld mit Q*"}
NETZE = ((4744, 18976), (18976, 75904), (8320, 17218))
PAARE = ((0, 1, "Gesamt 1 zu 2"), (1, 2, "Gesamt 2 zu 3"),
         (3, 4, "Lokal 1 zu 2"), (2, 4, "Gesamt 3 zu lokal 2"),
         (5, 6, "Raum 1 zu 2"), (4, 6, "Lokal 2 zu Raum 2"),
         (7, 8, "Raum mit feinerem Haus 1 zu 2"),
         (6, 8, "Raum 2 zu Raum mit feinerem Haus 2"),
         (2, 8, "Gesamt 3 zu Raum mit feinerem Haus 2"))


def pruefe(wert, grund):
    if not wert:
        raise ValueError(grund)


def kontext(d, index):
    s = d["system"].copy()
    pruefe(d["source"]["projekt_id"] == "K-18f178d8760fbb54-278c", "Unbekannte Quelle")
    pruefe(d["designBasis"]["run"] == d["run"] == s.pop("bestaetigt") == d["meshStudy"]["run"],
           "Widersprüchliche Laufkennung")
    pruefe(d["designApproved"] is False and s["innenrotation"] and s["schubkontrolle"],
           "Anderer Rechenansatz")
    pruefe(len(set(d["cases"])) == len(d["cases"]) == 27 and len(d["designBasis"]["combinations"]) == 24,
           "Fälle fehlen")
    s.pop("name")
    pruefe(s.pop("teilung") == (2 if index in (1, 4) else 1), "Grundteilung")
    s.pop("zielweite")
    s.pop("kontrollnetz")
    if index >= 2:
        text = (LOKAL, KASTEN, FOLGE)[index-2]
        zonen = s.pop("verdichtung")
        pruefe(s["annahmen"].endswith(text) and len(zonen) == (1 if index==2 else 3), "Geänderte Verdichtung")
        pruefe(all(x["stufen"] == (2 if index == 4 else 3) and x["zusaetzlich"]==1 for x in zonen), "Stufen")
        pruefe(zonen[0]["id"].endswith("8f09") and zonen[0]["kreis"]["radius_m"]==.6, "Fußstreifen")
        for raum, ende in zip(zonen[1:], "AB"):
            pruefe(raum["id"] == f"Wandfuß {ende} · 72 cm" and raum["raumzugabe_m"] == .18, "Raumgrenze")
        s["annahmen"] = s["annahmen"].removesuffix(text)
    return d["source"], s, d["cases"], {k: v for k, v in d["designBasis"].items() if k != "run"}


def lesen(datei, nummer):
    name = QUELLE[nummer]
    with datei.open("rb") as f:
        d = json.load(f)
    bezug = kontext(d, nummer)
    m = d["meshStudy"]
    netze = []
    for pos, (daten, lauf, typ) in enumerate(((d, d["run"], "reference"), (m, m["comparisonRun"], "refined"))):
        stand = daten["sectionBalance"]
        n = m[typ]["shells"]
        pruefe((n == NETZE[nummer][pos] if nummer<len(NETZE) else
                n>NETZE[2][pos] and m["reference"]["shells"]<m["refined"]["shells"])
               and lauf == stand["run"], f"{name} · Netz und Lauf")
        werte = {}
        for raum in stand["cuts"]:
            if "kasten" not in raum["plane"]:
                continue
            ort = raum["plane"]["name"]
            pruefe([f["case"] for f in raum["cases"]] == d["cases"], ort + " · Fallreihenfolge")
            for f in raum["cases"]:
                feld = f["boundaryField"]
                pruefe(feld["geometricLoads"] and len(feld["members"]) == 3, ort + " · Lastgrenze oder Bauteile")
                for id_, a in sorted(feld["members"].items()):
                    for art in WEGE:
                        key = (f["case"], ort, id_, art)
                        q = a[art + "ShearKn"]
                        v = a[art]
                        pruefe(len(v) == 6 and math.isclose(sum(x*y for x, y in zip(v[:3], a["normal"])),
                                q, abs_tol=1.e-7), str(key) + " · Vorzeichen der Schalennormalen")
                        pruefe(key not in werte and all(map(math.isfinite, [q, *v])), str(key))
                        werte[key] = (a["normal"], a["lengthM"], a["maxPieceM"], [q, *v])
        pruefe(len(werte) == 27*6*3*3, f"{name} · Unvollständige Freischnitte")
        netze.append((name, n, lauf, werte))
    return bezug, netze


def nebeneinander(a, b, identisch=False):
    pruefe(a[3].keys() == b[3].keys(), "Abweichende Kombinationen, Räume oder Bauteile")
    for key, (normal, laenge, h1, x) in a[3].items():
        n2, l2, h2, y = b[3][key]
        pruefe(math.dist(normal, n2) < 1.e-8 and abs(laenge - l2) < 1.e-7, str(key) + " · Geometrie")
        if identisch:
            pruefe(math.dist(x, y) < 1.e-5 and abs(h1-h2) < 1.e-7, str(key) + " · Gemeinsame Stufe")
        yield key, laenge, h1, h2, x, y


def auswertung(ordner):
    liste = []
    for nr, datei in enumerate(QUELLE):
        bezug, netze = lesen(ordner / (datei + "-Rechendaten.json"), nr)
        if not nr:
            original = bezug
        else:
            pruefe(bezug == original, "Quelle, Rechenansatz oder Einwirkungen geändert")
        if nr == 1:
            # Der Bericht des Folgelaufs wiederholt die mittlere Netzstufe.
            list(nebeneinander(liste[-1], netze[0], True))
            netze = netze[1:]
        liste.extend(netze)
    grenzen = original[1]["schnitte"]["grenzen"]
    rel = grenzen["relativ_prozent"] * .01
    kombi = {f["case"]: f["factors"] for f in original[3]["combinations"]}
    for i, j, reihe in PAARE:
        a, b = liste[i], liste[j]
        for (fall, ort, teil, art), laenge, h1, h2, x, y in nebeneinander(a, b):
            zeile = {"Paar": reihe, "Fall": fall, "Raum": ort, "PLAN-ID": teil, "Verfahren": WEGE[art],
                     "Datei A": a[0], "Datei B": b[0], "Dreiecke A": a[1], "Dreiecke B": b[1],
                     "Lauf A": a[2], "Lauf B": b[2], "Länge [m]": laenge,
                     "Größtes Schnittstück A [m]": h1, "Größtes Schnittstück B [m]": h2}
            for basis in ("G", "Q", "QN"):
                zeile["Faktor " + basis] = kombi.get(fall, {fall: 1.}).get(basis, 0.)
            ueber = []
            for k, (komp, u, v) in enumerate(zip(GROESSEN, x, y)):
                z = grenzen["kraft_kn" if k < 4 else "moment_knm"] + rel*max(abs(u), abs(v))
                einheit = " [kN]" if k < 4 else " [kNm]"
                for t, w in (("A", u), ("B", v), ("B minus A", v-u), ("Ziel", z)):
                    zeile[komp + " " + t + einheit] = w
                if abs(v-u) > z:
                    ueber.append(komp)
            zeile["Über Ziel"] = " ".join(ueber)
            yield zeile


def text(x):
    if isinstance(x, float):
        return f"{x:.9f}".replace(".", ",")
    pruefe(not str(x).lstrip().startswith(("=", "-", "+", "@")), "Unzulässiges Textfeld")
    return x


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit("python Raumnetze.py Beispielordner [neue.csv]")
    zeilen = list(auswertung(Path(sys.argv[1])))
    for _, _, paar in PAARE:
        g = [z for z in zeilen if z["Paar"] == paar]
        print(paar, len(g), "Zeilen, davon", sum("Q" in z["Über Ziel"].split() for z in g),
              "Q-Differenzen über dem synthetischen Ziel")
    if len(sys.argv) == 3:
        tabelle = [[text(x) for x in z.values()] for z in zeilen]
        with Path(sys.argv[2]).open("x", encoding="utf-8-sig", newline="") as f:
            w = csv.writer(f, delimiter=";")
            w.writerow(zeilen[0].keys())
            w.writerows(tabelle)
