# Stahlermüdung im Gebäudemodell

STRUCT wertet mögliche Rissorte an Stahlstäben mit einem gemeinsamen Betriebsprogramm aus. Jede Momentaufnahme koppelt die Einwirkungen desselben Zeitpunkts. So bleiben Vorzeichen, Reihenfolge und der Übergang zwischen hohen und kleinen Lastwechseln erhalten. An einer Einzellast oder einem Knotenmoment können beide Schnittufer unterschiedliche Ergebnisse haben.

Der Rechenweg gilt für die erste Eurocode-Generation, Nennspannungen und korrigierte Nennspannungen. Ein Ergebnis beschreibt nur die gewählten Rissorte. Die fachliche Prüfung bleibt offen. Der Bericht setzt `designApproved` auch bei kleinen Ausnutzungen auf `false`.

## Vorgehen im Projekt

1. Einen geraden Stahlstab mit belegtem Profil, tatsächlichen Auflagern und Gelenken anlegen. Basisfälle in den Einwirkungen nach EN 1990 klassifizieren. Dauerlasten gehören zu G, veränderliche Betriebseinwirkungen zu Q. Für eine wechselnde Richtung separate Fälle anlegen.
2. Land, Region, Anwendungsnorm und geltende Ausgabe prüfen. Den Gesamtstand bestätigen und linear rechnen. Die Zuordnung vergleicht Querschnitt, Material, Fallliste, Regelstand sowie die Schnittkräfte aus der Überlagerung mit den häufigen FEM-Kombinationen.
3. In **Stahlermüdung** das Betriebsprogramm anlegen. Zeitraum, Gesamtzahl der Programme, Einwirkungsbeiwert γFf, dynamische Effekte, Lastdaten und Ausführung belegen. Ein Programm durchläuft die Phasen in ihrer Reihenfolge. Eine Phase wiederholt ihre Momentaufnahmen als zusammenhängenden Block. Die Anzahl der Programme gilt für den gesamten Zeitraum.
4. Je Rissort ein Detail anlegen. Stab, Station ab Anfang A, Schnittufer und Profilkoordinaten eintragen. Im Profilbild lässt sich der Punkt anklicken. Die Eingabefelder erlauben die genaue Lage. Den Werkstoff und die Streckgrenze für den maßgebenden Dickenbereich belegen.
5. Kerbfall, Ausführungsbedingungen, zusätzliche Spannungskonzentrationen, Sicherheitskonzept und Vorschaden dokumentieren. Auch ein unbelasteter Neubau braucht eine Angabe zur Vorgeschichte. Nach Prüfung des Lastverlaufs das Detail für den aktuellen Gebäudelauf bestätigen.
6. In der Verlaufsgrafik einen Zeitpunkt wählen. Die sechs gleichzeitigen Kräfte und beide Spannungen erscheinen unter dem Verlauf. Im Kollektiv lassen sich die beiden Ausgangszustände, der Kurvenast und der jeweilige Schadensanteil auswählen. Alle beteiligten Schnittufer prüfen.

Das Prüfmerkmal umfasst den Rechenstand, die Programmeingaben, das Detail, die Querschnittsübertragung und die tatsächlich ausgewerteten Kräfte. Bei Änderungen verlangt STRUCT eine neue Zuordnung. Gesperrte Positionen tragen im Bericht einen Grund und keine Ausnutzung. Andere Details bleiben einzeln prüfbar.

### Eingabe als Tabelle

Die Tabelle kann aus einer Tabellenkalkulation mit Tabulatoren oder Semikolon eingefügt werden. Die Spalten nach `Dynamik` heißen wie die zugehörigen Q-Basisfälle. Dezimalpunkt und Komma sind zulässig. Zusammenhängende Zeilen desselben Phasennamens haben eine gemeinsame Wiederholungszahl.

```text
Phase;Wiederholungen;Schritt;Dynamik;Q1;Q2
Volllast;2;Ruhe;1;0;0
Volllast;2;Hub;1,05;1;1
Volllast;2;Ruhe;1;0;0
Teillast;6;Ruhe;1;0;0
Teillast;6;Hub;1,05;0,5;0,5
Teillast;6;Ruhe;1;0;0
```

Alle G-Fälle wirken mit 1,0. Die Momentaufnahme verwendet `F = Σ G + φ · Σ(fᵢ Qᵢ)`. Der Dynamikbeiwert φ multipliziert nur Q. Ein bereits dynamisch bestimmter Lastfall darf keinen zweiten Zuschlag erhalten. Gegenseitig ausgeschlossene oder alternative Fälle dürfen nicht gleichzeitig auftreten. Gekoppelte Q-Fälle müssen denselben Anteil haben. Eigenständige Bemessungskombinationen, außergewöhnliche Ereignisse und Extremwerthüllen können keine Q-Spalte ersetzen.

## Spannungen und Detailklassen

Längen längs der Stabachse werden in Metern angegeben, Profilmaße in Millimetern. Das lokale y zeigt entlang der Breite, z entlang der Höhe. Am positiven x-Ufer bedeutet N > 0 Zug. Die Kräftefolge lautet N, Vy, Vz, Mt, My, Mz in kN und kNm. Die Gleichungen verwenden N und mm, die Ergebnisse MPa.

- Das Bruttoquerschnittsmodell bildet `σ = N/A + My·z/Iy − Mz·y/Iz`. Für I/H-Profile folgt der Längsschub aus `τ = Vz·S(z)/(Iy·b(z))`. Die statischen Momente enthalten die Walzradien. Am Steg-Flansch-Übergang gilt der stegseitige Wert. In Flanschauskragungen mit veränderlicher Querkraft verlangt die Rechnung ein örtliches Modell. In Vollrechtecken lässt sich die parabolische Verteilung aus Vz oder Vy ansetzen.
- Zwei gleiche, durchgehende Halskehlnähte übertragen den Schubfluss mit `τ∥ = Vz·SFlansch/(Iy·2a)`. Dieser eigene Rissort deckt allein den Längsschub der Naht ab. Die Querbeanspruchung der Naht, ihre Wurzel, die Nahtenden und der Grundwerkstoff bleiben eigene Prüfungen nach Abschnitt 5.
- Bei veränderlichen Nebenkomponenten außerhalb des gewählten Modells ist eine örtliche Übertragung erforderlich. Zwei signierte Einflusszeilen liefern dann σ und τ aus allen sechs gleichzeitigen Kräften. Jeder Wert beschreibt MPa je kN beziehungsweise kNm. Zusätzliche Faktoren kf werden erst danach aufgebracht. Die Gültigkeit über den gesamten Zyklus und die lokale Modellierung sind extern zu belegen. Die Software berechnet keine Detailsteifigkeit aus einem Schraubenbild.
- Bei möglicher Klasse 4 unter gleichmäßiger Druckspannung ist die Bruttorechnung gesperrt. Das örtliche Modell braucht einen Nachweis nach EN 1993-1-5 und eine Beurteilung des Blech- oder Stegblechatmens. Die Einordnung ist ein vorsorglicher Filter. Die Berechnung verwendet die Geometrie aus der Profilbibliothek bei Normaltemperatur.

| Detail | Fundstelle in EN 1993-1-9 | Ansatz in MPa |
|---|---|---|
| Walzblech, Walzprofil, nahtloses Rohr | Tabelle 8.1 Nr. 1–3 und 6–7 | ΔσC 160, ΔτC 100 |
| Brennschnitt | Tabelle 8.1 Nr. 4–5 | ΔσC 140 oder 125 je Bearbeitung |
| Gewindezug oder Schaftschub | Tabelle 8.1 Nr. 14–15 | ΔσC 50 mit Größenbeiwert oder ΔτC 100, jeweils mit Detailmodell |
| Durchgehende Längsnähte | Tabelle 8.2 Nr. 1–3 und 5 | ΔσC 125, 112 oder 100 je Fertigung und Ansatzstellen |
| Querstoß im Blech oder Walzprofil | Tabelle 8.3 Nr. 1, 3 und 6 | ΔσC 112 oder 90 mit Dickenabminderung |
| Längsrippe | Tabelle 8.4 Nr. 1 | ΔσC 80, 71, 63 oder 56 nach Länge |
| Halskehlnähte | Tabelle 8.5 Nr. 8 | ΔτC 80 |
| Durchgeschweißter Rohrstoß bis 12,5 mm | Tabelle 8.6 Nr. 3–4 | ΔσC 71 rund oder 56 rechteckig, ohne Höherstufung |

Für wetterfeste Stähle nach Tabelle 8.1 Nr. 1 bis 5 wird die nächstniedrigere Normalklasse verwendet. Bei den erfassten Querstößen über 25 mm gilt `kₛ = (25/t)^0,2` mit der größten Werkstoffdicke. Bei Schraubenzug über 30 mm gilt `kₛ = (30/d)^0,25`. Die Auswahl verlangt den Abgleich von tatsächlicher Fertigung, Zeichnung und Rissrichtung mit der Tabellenzeile. Weitere Nennspannungsklassen erfordern dokumentierte Einflusszahlen, kₛ und die zugehörige Tabellenzeile. Sonderformate, Hauptspannungs- und Strukturspannungsklassen sowie versuchsgestützte Einstufungen sind ausgeschlossen.

## Zählung, Wöhlerlinien und Grenzen

Die endliche Rainflow-Zählung läuft für σ und τ getrennt über die gesamte chronologische Folge. Gleiche Nachbarwerte werden zusammengefasst. Offene Restwege zählen als halbe Spiele. Der Algorithmus vervielfacht einen wiederholten Block nur, wenn der vollständige Reststapel mit letztem Wert und Richtung wieder identisch ist. Andernfalls bleiben sämtliche Übergänge in der Zählung oder die Rechnung wird bei ausbleibender Stabilisierung gesperrt. Die Schwingbreiten werden absteigend und ohne Klassierungsverlust ausgewiesen. Jeder Eintrag enthält beide Ausgangszustände, Mittelwert, Spielzahl, Kurvenast und Schadensanteil.

Der optionale Ansatz nach 7.2.1 gewichtet nur den Druckanteil der einzelnen Normalschwingbreite mit 60 %. Er setzt ein nachweislich ungeschweißtes oder spannungsarm geglühtes Detail voraus. Für die Schubspannung und die Bereichsgrenze unter häufigen Einwirkungen gilt diese Reduktion nicht.

| Größe | Berechnung |
|---|---|
| Bemessung | ΔEd = γFf · Δwirksam, Cᵣd = kₛ · ΔC / γMf |
| Längsspannung, oberer Ast | NR = 2·10⁶ (Cᵣd / ΔEd)³ |
| Dauerfestigkeit | Dᵣd = (2/5)^(1/3) · Cᵣd |
| Erweiterter Ast bei Mischkollektiv oder Vorschaden | NR = 5·10⁶ (Dᵣd / ΔEd)⁵ |
| Schwelle für Längsspannung | Lᵣd = (5/100)^(1/5) · Dᵣd |
| Schubspannung | NR = 2·10⁶ (Cᵣd / ΔEd)⁵ |
| Schwelle für Schubspannung | Lᵣd = (2/100)^(1/5) · Cᵣd |

Liegen sämtliche Bemessungsschwingbreiten der Längsspannung unter Dᵣd und fehlt ein Vorschaden, entsteht in diesem Modell kein Normalspannungsbeitrag. Bei Erreichen der Dauerfestigkeit wird vorsorglich der obere Ast angesetzt. Unter Lᵣd entfällt der jeweilige Beitrag. Kleine Spiele zwischen Dᵣd und Lᵣd bleiben im gemischten Spektrum erhalten.

Je Kanal gilt die Palmgren-Miner-Summe `Dd = Dvor + Σ nᵢ/NRᵢ`. Die schädigungsäquivalenten Größen bei zwei Millionen Spielen werden aus Dd mit der dritten beziehungsweise fünften Wurzel berechnet. Für die gewöhnliche Interaktion nach 8(3) folgt `ησ³ + ητ⁵ = Dσ + Dτ ≤ 1`. Zusätzlich werden die beiden Einzelschäden, die äquivalenten Schwingbreiten und die Grenzen von 8(1) getrennt ausgewiesen. Die größte ausgewiesene Verhältniszahl kann deshalb von der Schadenssumme abweichen.

Die Bereichsgrenze verwendet die größte vorzeichenrichtige Differenz zwischen häufigen SLS_FREQ-Kombinationen und dem Zustand mit G allein. Für Δσ gilt 1,5 fy und für Δτ gilt 1,5 fy / √3. Es wird keine Ermüdungssicherheit aus einer bloßen Unterschreitung dieser Grenzen abgeleitet. Eine Fortschreibung in Jahren setzt dasselbe Programm und dieselbe jährliche Häufigkeit voraus. Sie ist keine Restlebensdauerprognose.

## Normbasis und Nachweisgrenzen

- Der [amtliche Abdruck im Niedersächsischen Ministerialblatt, Anlagenband 37i](https://www.niedersachsen.de/download/80810/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37i.pdf) enthält DIN EN 1993-1-9 und den deutschen Nationalen Anhang. Rechenbasis sind Abschnitte 2 bis 8, insbesondere Tabelle 3.1, die genannten Detailtabellen und Anhang A.
- In Deutschland sind die [Ausgabe 2010-12](https://www.dinmedia.de/de/norm/din-en-1993-1-9/134637025) und der [Nationale Anhang 2010-12](https://www.dinmedia.de/de/norm/din-en-1993-1-9-na/132951096) als erster Normenstand ausgewiesen. Der Nationale Anhang zu 2(2), 3(2), 3(7) und 5(2) verlangt einen Betriebsbezug, die Prüfung der einschlägigen Inspektionsvorgaben und die Beachtung des Blech- oder Stegblechatmens. Schadenstoleranz setzt einen nachgewiesenen Lastpfad im Schadensfall voraus. Das Konzept ohne Vorankündigung verlangt für Deutschland eine Begründung des Sonderfalls.
- Für Österreich wurden [ÖNORM EN 1993-1-9 vom 1. April 2013](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-9-2013-04-01~p1994810) und [ÖNORM B 1993-1-9 vom 15. März 2017](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-9-2017-03-15~p2291949) als zusammengehörige Ausgaben geprüft. Die frei zugänglichen Angaben belegen keine vollständigen österreichischen Parameter. Das Projekt muss dazu die einschlägigen Fundstellen und Werte liefern. Die Software übernimmt keine österreichischen γ-Werte automatisch.
- Neuere Normgenerationen werden in dieser Rechnung nicht vermischt. Die Anwendbarkeit am Projektort, besondere Regeln für Brücken und Kranbahnen, Korrosionsschutz, Betriebsbedingungen und Zusatzanforderungen der Ausführungsnormen bleiben gesondert zu prüfen. Das Modul prüft die Vollständigkeit von Belegfeldern und die Rechenvoraussetzungen. Es kann den Inhalt eines eingegebenen Gutachtens oder einer Prüfbescheinigung nicht verifizieren.

Das eingebaute Modell bildet linear überlagerbare Lastzustände ab. Kontaktwechsel, nichtlineare Steifigkeiten, wechselnde Schraubenvorspannung, plastische Lastpfade, lokale Schalenbeanspruchungen und explizite Rissfortschrittsrechnung sind nicht Gegenstand dieses Rechenwegs. Ein Betriebsprogramm kann bis zu 128 Phasen und insgesamt 4096 definierte Momente enthalten. Die Zählung wird vor Überschreitung der exakt darstellbaren Spielzahl gesperrt.

## Unabhängige Rechenkontrolle

Die beiden eigenständigen STRUCT-Dateien `Stahlermuedung-DE.json` und `Stahlermuedung-AT.json` verwenden absichtlich hohe, synthetische Betriebslasten. Sie enthalten rechnerische Überschreitungen. Die Modelle dienen der Softwareprüfung. Sie enthalten keine bestätigte Einstufung für das Bauen. Insbesondere sind 1,00 für γFf und 1,35 für γMf sowie die Kombinationsbeiwerte frei festgelegte Rechenwerte.

Beide Träger haben L = 2 m, G = 3 kN/m und Gabelauflager. Bei einer gleichmäßigen nach unten gerichteten Linienlast q gilt in der verwendeten Vorzeichenkonvention `Vz = −q(L/2 − x)` und `My = −q x (L − x)/2`. Das Programm wird in 50 Jahren insgesamt 200 000-mal durchlaufen. Die Phasen erzeugen 400 000 Volllastspiele, 1 200 000 halbe Lastamplituden und 8 000 000 Spiele bei 5 % Last. Der Begriff „halbe Lastamplitude“ bezieht sich auf die Höhe der Last. Alle drei Blöcke beginnen und enden bei G. Jeder Zyklus ist geschlossen.

### DE · Steg eines HE 200 B

Q1 und Q2 betragen 280 und 80 kN/m. Der dynamisch erhöhte Lastunterschied ist 378 kN/m. Der Prüfpunkt liegt bei x = 0,5 m, y = 0 und z = −60 mm. Für die unabhängige Integration werden zwei Flansche, der freie Steg und vier Zwickel aus Quadrat abzüglich Viertelkreis mit r = 18 mm und z₀ = 67 mm addiert.

- Iy = 56 961 760,58968 mm⁴ und S = 305 073,65334 mm³. Die Stegbreite ist 9 mm.
- Aus ΔMy = 141,75 kNm und ΔVz = 189 kN folgen Δσ = 149,310694 und Δτ = 112,471010 MPa.
- Mit Klassen 160 und 100 folgt Dσ = 0,509495176 und Dτ = 1,765305489. Der gemeinsame Wert 2,274800665 überschreitet die Grenze. Bei σ fällt die Teillast in den erweiterten Ast.

### AT · Geschweißter I-Träger

Der Träger ist 220 mm hoch, die Flansche messen 180 × 15 mm, der Steg 190 × 9 mm. Q1 und Q2 betragen 160 und 80 kN/m. Der dynamisch erhöhte Lastunterschied ist 252 kN/m. Aus der Differenz zweier Rechtecke folgt Iy = 61 979 250 mm⁴.

- An den zwei unteren Halskehlnähten mit je a = 5 mm ist x = 0,5 m. Aus S = 276 750 mm³ und ΔVz = 126 kN folgen Δτ = 56,261571 MPa und Dτ = 0,168743192. Für dieses Detail bleibt der Wert unter 1.
- Am Untergurt in Feldmitte ist die Querkraft null. Aus ΔMy = 126 kNm bei z = −95 mm folgt Δσ = 193,129152 MPa. Die mechanisierte durchgehende Längsnaht der Klasse 125 ergibt Dσ = 2,495441893. Das Detail überschreitet die Grenze.

Die Grenzwerte werden gegen diese separat aufgebauten Querschnittsintegrale und Gleichgewichtsbedingungen geprüft. Die Zählkontrolle verwendet außerdem die [veröffentlichte Rainflow-Referenzfolge von MathWorks](https://uk.mathworks.com/help/signal/ref/rainflow.html). Ein zweiter Vergleich expandiert eine Folge mit offenen Phasenübergängen vollständig und prüft das Ergebnis gegen die beschleunigte Blockzählung.

### Bericht und Dateiprüfung

`kionov.steel-fatigue/1` enthält das Betriebsprogramm, die tatsächlichen Kräfte, die Klassen und Übertragungszahlen, alle gezählten Streifen mit nᵢ und NRᵢ, die Teilschäden, Grenzwerte und offenen Prüfungen. Die internen Indizes für Phasen, Schritte und Spektren beginnen bei null. Die Oberfläche zählt ab eins. Mit gesetztem `STRUCT_STAHLERMUEDUNG_ORDNER` schreibt die Rechenkontrolle beide Beispiele in einen vorhandenen absoluten Zielordner und liest sie anschließend als eigenständige lokale Tragwerke wieder ein. Vorhandene Beispieldateien werden nicht überschrieben.
