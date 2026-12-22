"""Liest nur die kalte Laststufe der öffentlich verfügbaren NIST-Messung.

Eingabe ohne Netzzugriff: originale NFRL_CompositeFloorTest_No2_DataSet.xlsx,
DOI 10.18434/mds2-2792. Keine Kalibrierung anhand von STRUCT-Ergebnissen.
"""
import argparse
import hashlib
import json
from pathlib import Path
from statistics import mean, stdev
import xml.etree.ElementTree as ET
import zipfile

SOURCE = "https://doi.org/10.18434/mds2-2792"
SHA = "dce9e95769729aef961d3f8bf277681e97e00c18600c8f4e8ad593a642159563"
LOADS = ["Load" + q + " (kN)" for q in ["NE", "SE", "NW", "SW"]]
SENSORS = ["VD%d (mm)" % i for i in range(1, 15)]
TIMES = [(240, 270), (945, 975), (1800, 1830)]
STRAIN = [f"{b}_{i}" for b in ["B6", "B13", "B16"] for i in range(1, 5)]
STRAIN += [f"{c}B_{i}" for c in ["NE", "SE", "NW", "SW"] for i in range(4, 8)]


def rows(z, index, strings):
    with z.open("xl/worksheets/sheet%d.xml" % index) as f:
        for _, row in ET.iterparse(f):
            if row.tag.endswith("}row"):
                result = {}
                for cell in row.findall("{*}c"):
                    val = cell.findtext("{*}v")
                    if val is not None:
                        key = cell.get("r").rstrip("0123456789")
                        result[key] = strings[int(val)] if cell.get("t") == "s" else val
                yield result
                row.clear()


def dehnungen(daten, zeitnull):
    # Beide Messrechner laufen geringfügig versetzt. Maßgeblich ist die
    # gemeinsame NTP-Zeit, nicht die Nummer der Datenzeile.
    spalten = {v.strip(): k for k, v in next(daten).items()}
    keys = [spalten[u + " (microstrain)"] for u in STRAIN]
    werte = [[] for _ in TIMES]
    offsets = []
    for z in daten:
        t = float(z["A"]) - zeitnull
        if t >= TIMES[-1][1]:
            break
        offsets.append(t - float(z["B"]))
        for i, (start, end) in enumerate(TIMES):
            if start <= t < end:
                werte[i].append([float(z[k]) for k in keys])
    if any(len(x) != 30 for x in werte) or max(offsets) - min(offsets) > 0.01:
        raise ValueError("Zeitfenster oder Zeitbasis der Dehnungsmessung inkonsistent")
    mittel = [[mean(x) for x in zip(*fenster)] for fenster in werte]
    return {"versatz_s": round(mean(offsets), 7), "kanaele": STRAIN,
            "streuung_je_fenster_um_m": [[round(stdev(v), 7) for v in zip(*q)] for q in werte],
            "stufen": [dict(zip(STRAIN, [round(x - y, 7) for x, y in zip(q, mittel[0])]))
                       for q in mittel[1:]]}


def auswertung(positionen, ereignisse, reihen, dehnung):
    orte = {}
    for z in positionen:
        werte = [a for a in z.values() if a]
        if len(werte) >= 3 and werte[0] + " (mm)" in SENSORS:
            orte[werte[0]] = [round(float(x) * 0.01, 7) for x in werte[1:3]]
    if len(orte) != len(SENSORS):
        raise ValueError("Messplan unvollständig")
    events = {x["D"].strip(): float(x["B"]) for x in ereignisse if x.get("D") and x.get("A", "").isdigit()}
    zeit = events["Hydraulic loads of actuators began to ramp up"]
    if events["Pilot ignition"] - zeit < TIMES[-1][1]:
        raise ValueError("Temperaturbereich überschritten")
    spalten = {v.strip(): k for k, v in next(reihen).items()}
    keys = [spalten[u] for u in LOADS + SENSORS]
    a = [[] for _ in TIMES]
    for z in reihen:
        t = float(z["B"])
        if abs(float(z["A"]) - zeit - t) > 0.005:
            raise ValueError("Zeitachsen widersprechen sich")
        if t >= TIMES[-1][1]:
            break
        for i, (start, end) in enumerate(TIMES):
            if start <= t < end:
                a[i].append([float(z[k]) for k in keys])
    if any(len(x) != 30 for x in a):
        raise ValueError("Je Messfenster werden 30 Datensätze erwartet")
    werte = [[mean(x) for x in zip(*fenster)] for fenster in a]
    result = []
    for i, (begin, end) in enumerate(TIMES[1:], 1):
        diff = [round(x - y, 7) for x, y in zip(werte[i], werte[0])]
        result.append({"fall": "NFRL-%d" % begin, "intervall_s": [begin, end],
                       "kraefte_kn": diff[:4], "uz_mm": [-d for d in diff[4:]]})
    return {"quelle": SOURCE, "zeitnull": zeit, "von_s": list(TIMES[0]),
            "reihenfolge": LOADS, "messorte_m": orte, "stufen": result,
            "dehnung": dehnungen(dehnung, zeit),
            "streuung_je_fenster_kn_mm": [[round(stdev(v), 7) for v in zip(*q)] for q in a]}


def druck(x):
    return json.dumps(x, ensure_ascii=False, indent=2, allow_nan=False) + "\n"


def lesen(datei):
    with datei.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != SHA:
            raise ValueError("Andere Datei oder Version des Datensatzes")
    with zipfile.ZipFile(datei) as z:
        strings = ["".join(t.itertext()) for t in ET.fromstring(z.read("xl/sharedStrings.xml"))]
        return auswertung(*(rows(z, i, strings) for i in [3, 4, 7, 8]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("messung", type=Path)
    p.add_argument("ziel", type=Path, help="Neue JSON-Datei")
    args = p.parse_args()
    res = lesen(args.messung)
    with args.ziel.open("x", encoding="utf-8", newline="") as f:
        f.write(druck(res))
