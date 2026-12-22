# Bauwerke mit Rechen- und Messwerten vergleichen

## Eigene Referenzdaten

In den **Ergebnissen** unter **Vergleich mit Berechnung oder Messung** eine Serie anlegen. Angeben, wer welchen Stand womit gerechnet oder gemessen hat und welche Abweichungen zwischen den Modellen bestehen. Handrechnung, Messung, interne Rechenprobe und Fremdrechnung sind getrennte Kategorien. Eine von außen gelieferte Datei ist allein noch keine unabhängige Rechnung.

1. Je Zeile Fall, Ort, Komponente und Einheit wählen. Nach Möglichkeit das zugehörige Bauteil in 3D markieren. Für Stabstationen die Orientierung A nach B, die Schnittseite und die drei lokalen Achsen prüfen. An einem Knoten mit Einzellast sind beide einseitigen Werte sinnvoll. Bei mehreren Lagern den gemeinsamen Momentenbezug in m angeben.
2. Werte manuell eintragen oder eine Vorlage für dasselbe Projekt und denselben Lauf ausgeben. JSON speichert eine vollständige Serie. In der CSV-Vorlage nur **Wert**, **Absolut** und **Prozent** ausfüllen. Die Reihenfolge darf sich ändern. Kennung, Fall, Geometrie, Einheit, Achsen und Bindung müssen erhalten bleiben. UTF-8 und Semikolon verwenden. Für Lagergruppen JSON verwenden.
3. Die Vorschau prüfen, übernehmen oder abbrechen. Die letzte Übernahme lässt sich zurücknehmen. Eine Zuordnung erst nach Prüfung der Quelle bestätigen. Jede Änderung der Messung hebt die Bestätigung auf. Bei einer neuen Revision innerhalb desselben Projekts und Modells ist eine begründete Neuzuordnung möglich. Geänderte Geometrie und Achsen einzeln prüfen. Die bisherige Bindung und die Begründung bleiben dokumentiert.
4. Eine Toleranz mit Herkunft eingeben, wenn eine begründete Vorgabe vorliegt. Für Differenz d = STRUCT − Bezug gilt |d| ≤ absolut + Prozent · |Bezug| / 100. Ohne Grenze bleiben die Zahlen Vergleichswerte. Bezugswert 0 erhält keine prozentuale Abweichung. Für ein örtliches Ergebnis lässt sich der Fall samt Fundstelle in 3D aufrufen.

Der Bericht unter `referenceComparison` enthält auch die noch nicht erfassten Fälle und Bauteile. Eine Vergleichsstelle deckt weder ein ganzes Bauteil noch alle Laststellungen ab. Bei Stabfasern ist die elastische Normalspannung N/A + My·z/Iy − Mz·y/Iz, Zug positiv. Für die Dehnung wird durch E geteilt. Die Stelle liegt bei den lokalen Koordinaten y und z relativ zum Schwerpunkt. Zugelassen sind lineare, gerade, doppelsymmetrische Stäbe und im Material liegende Punkte. Bei Hohlprofilen ist die Schwerpunktfaser in der Regel unzulässig. Keine freie Temperaturdehnung, Wölbnormalspannung oder örtliche Spannungskonzentration. Bei Verbundwirkung nur den angesetzten Stabanteil vergleichen.

## Schwingungsmessungen

Unter **Netz und Lauf → Schwingungen mit Bauwerksmessung vergleichen** die Massen zusätzlich für diesen Vergleich eintragen. Zu jedem Punkt gehören eine eindeutige Bezeichnung, die tatsächlichen globalen Koordinaten eines FE-Knotens und das Gewicht. Bei bekannten Massen in Tonnen wird die Frequenz in Hz bestimmt. Sonst **Nur Verhältnisse** wählen. Dann werden die positiven relativen Gewichte auf Summe eins normiert. Die Frequenzverhältnisse bleiben gegenüber der unbekannten gemeinsamen Skalierung unverändert. Die relative Massenverteilung ist weiterhin ausschlaggebend.

Die lineare räumliche Steifigkeit, Lager und Versätze kommen aus dem aktuellen Modell. Beim Ansatz der Trägheit nur in X und Y wirken die verbleibenden räumlichen Freiheitsgrade statisch mit. Eine starre Deckenscheibe entsteht dadurch nicht. Es werden ausschließlich die angegebenen Punktmassen verwendet. Für jede Höhenlage sind Masse, Schwerpunkt und polares Trägheitsmoment einsehbar. Das System soll die Messsituation abbilden. Weder Normmassen noch das Erdbebenspektrum werden überschrieben. Kontakt, Ausfall und nichtlineare Steifigkeit sind ausgeschlossen.

STRUCT löst das symmetrische Nachgiebigkeitsproblem im Massenraum mit dem Operator √M K⁻¹ √M. Projektion, Restmaß, Orthogonalität und Summe der effektiven Anteile werden kontrolliert. Für jede massennormierte Form u ist die effektive Beteiligung der Richtung r gleich (uᵀ M r)²/(rᵀ M r). Für Drehung um Z gilt r = (−Δy, Δx, 0) zum Gesamtmassenschwerpunkt. Bei verschwindendem polarem Trägheitsmoment bleibt der Wert offen. Effektiver Anteil und Formanteil in einer Richtung sind verschiedene Größen.

Den Rang über alle Formen oder innerhalb einer Richtung wählen. In einer Richtung zählen nur Formen mit mehr als der Hälfte ihrer massengewichteten Norm in dieser Richtung. Das ist eine Auswahllogik und keine Regel des Eurocodes. Für Frequenzverhältnisse mit einem zweiten Kanal derselben Herkunftsart vergleichen. Bei nahen oder gekoppelten Eigenwerten kann sich die Reihenfolge ändern. Die Zuordnung dann anhand der 3D-Formen und der gemessenen Anteile prüfen. Die absolute Größe der dargestellten Eigenform ist kein statischer Weg.

Für reelle Messordinaten a und gleich abgetastete Modellordinaten b wird der ungewichtete MAC = (aᵀb)² / ((aᵀa)(bᵀb)) gebildet. Mindestens zwei eindeutige Orte bzw. Richtungen und eine von null verschiedene Norm sind erforderlich. Der MAC ist skalierungsunabhängig und liefert allein keinen Genauigkeitsnachweis. [Erläuterung des MAC im Forschungsbericht des US-Verkehrsministeriums](https://rosap.ntl.bts.gov/view/dot/27869/dot_27869_DS1.pdf#page=18).

## Drei öffentlich belegte Vergleichsobjekte

Die Modelle sind lokale Rekonstruktionen mit eigenem Prüfstatus. Sie sind weder Originalpläne noch Ausführungsunterlagen. Unbekannte Projektdaten und frei gewählte Kontrollannahmen sind getrennt ausgewiesen. Die hier verwendeten numerischen Toleranzen gelten ausschließlich für die Rechenproben.

### NIST NFRL-CF2 · statische Laststufen

Das zweigeschossige Versuchstragwerk hat zwölf Stahlstützen, sechs Felder im ersten Geschoss und eine obere Aussteifungsebene. Die Lasteinleitung erfolgt an 24 Stellen. Das Modell bildet den ungerissenen Aufbeton über eine 82,55 mm dicke Schale und den Hebelarm der Stahlträger über diskrete starre Verbindungen ab. Die angenäherten Verbundabstände, Anschlussgelenke, Riegelachsen, Randfelder und die fehlende Rippen-, Blech- und Schlupfwirkung beeinflussen die Ergebnisse. Geometrie und Messanordnung nach [NIST TN 2203, Abb. 3, 4, 7, 27, 34 und 40–42](https://nvlpubs.nist.gov/nistpubs/TechnicalNotes/NIST.TN.2203.pdf#page=17). Betonmodul 25,3 bzw. 24,9 GPa nach [NIST TN 2269, Tabelle 2](https://nvlpubs.nist.gov/nistpubs/TechnicalNotes/NIST.TN.2269.pdf#page=27). Querschnitte nach [Nucor-Yamato, S. 27–33](https://nucoryamato.com/StaticData/catalog.pdf#page=27). Die Brandrechnung aus TN 2269 wird hier nicht als kalter Vergleich benutzt.

Die Datei [NFRL-Daten.json](../beispiele/NFRL-Daten.json) enthält ausschließlich ausgewertete Kenngrößen aus dem [öffentlichen NIST-Datensatz](https://doi.org/10.18434/mds2-2792). Zeitnull ist der Beginn der hydraulischen Belastung, je Fenster 30 Messungen. Die Mittel von 945 bis unter 975 s und 1800 bis unter 1830 s werden um die Mittel von 240 bis unter 270 s vermindert. Das ergibt reine Zusatzkräfte und Zusatzwege vor der Zündung. Das Programm teilt die vier gemessenen Gruppenkräfte einzeln durch sechs. Die 24 Angriffspunkte werden aus den Fußmaßen abgeleitet. Positive Abwärtswege werden in negatives globales z umgerechnet. VD4 bleibt wegen widersprüchlicher Ortsangaben offen. VD11 hat einen abweichenden Bezug. Die anderen zwölf Weggeber werden an beiden Stufen verglichen.

Bei den Dehnungen ist die gemeinsame NTP-Zeit maßgebend. Der Versatz der beiden Messrechner beträgt 0,10271 s. Der Vergleich verwendet die Trägerstegmitten B6, B13 und B16, die beiden Untergurtmittel der Hauptträger und an vier Stützen die arithmetischen Mittel der vier Eckdehnungen. Die Zuordnung B6_4 ist widersprüchlich. Daher fehlt der Untergurt B6. Getrennt ausgewiesen sind aus den gemessenen Dehnungen geschätzte Normalkräfte und Momente im Stahlprofil. Die Messlage am Steg wird mit dem Schwerpunkt gleichgesetzt. Die Schätzung setzt Ebenbleiben des Querschnitts, elastisches Verhalten und den angenommenen E-Modul voraus. Solche Werte sind keine direkt gemessenen Schnittkräfte. Lokale Effekte und Messstreuung bleiben zu beurteilen.

Für den unabhängigen Rechenweg verwendet [NFRL_Ritz.py](../Werkzeuge/NFRL_Ritz.py) ein eigenes Netz mit bikubischer Kirchhoff-Kinematik nach dem [Bogner-Fox-Schmitt-Ansatz](https://defelement.org/elements/bogner-fox-schmitt.html), Membranwirkung und exzentrischen Rippen. Die Auflager und die Koppelung sind dort anders idealisiert. Das ist eine projektinterne Gegenrechnung mit eigener Diskretisierung, keine externe Prüfung. Nur die Gleichgewichtssumme der zwölf Stützen und der Gesamtschnitt besitzen analytisch bekannte Resultierende.

### Grenoble · neun Ebenen

Das bewohnte Stahlbetongebäude wurde mit Umgebungsanregung und während eines Brückenabbruchs untersucht. Grundlage sind [Michel, Guéguen und Bard, S. 14–19, Tabellen 1 und 3, Abb. 5 und 12](https://arxiv.org/pdf/0710.1210#page=14). Die Geschosssteifigkeiten wurden aus der ersten Form in Abb. 12 in GN/m abgelesen. In jeder Ebene stellt ein Ersatzstab mit gesperrten Rotationen die beiden Werte 12 EI/L³ dar. Neun gleich hohe Abschnitte über etwa 35 m und gleiche relative Massen sind Idealisierungen. Die sichtbaren Stabmaße sind keine gemessenen Wohnhausquerschnitte.

Die Quelle ermöglicht hier keine gesicherte absolute Etagenmasse. Daher ausschließlich Frequenzverhältnisse. Die in Abb. 5 abgelesenen Ordinaten sind gerundet. Die ersten beiden Grundformen gehören zur Kalibrierung. Tabelle 1 listet die zweite Längsform nicht separat, die Angabe 7,71 Hz stammt aus dem Text auf S. 15. Die zweite Querform im Abbruchversuch hat laut Tabelle 3 nur eine schwache Übereinstimmung mit der zugehörigen Umgebungsform. Das reduzierte Modell erfasst keine Torsion und keine Wechselwirkung mit der Nachbarbebauung. Für die interne Kontrolle werden die Eigenwerte separat aus zwei tridiagonalen Geschossmatrizen über eine Sturm-Folge bestimmt. Die Wege unter zwei rechnerischen Dachlasten folgen aus der Summe der Einzelnachgiebigkeiten.

### SPEAR · JRC Ispra

Das dreigeschossige Versuchsgebäude im Maßstab 1:1 liefert eine externe Vergleichsrechnung an einem unregelmäßigen Tragwerk. Der Grundriss und die Höhen beziehen sich auf [Bhatt und Mitautoren, Abb. 1 und Abschnitt 2](https://www.iitk.ac.in/nicee/wcee/article/14_05-01-0159.PDF#page=2). Die Lage des Ursprungs, die Zählung der Stützen und die unterschiedlichen Koordinatenbezüge sind in [Mola, Negro und Pinto, Abb. 2](https://www.iitk.ac.in/nicee/wcee/article/13_3304.pdf#page=3) und [Fajfar und Mitautoren, Abb. 1, Tabelle 2](https://ikpir.com/projects/spear/SPEARinternationalWorkshopPaper.pdf#page=6) dokumentiert. Das Modell verwendet C8 als Ursprung, X nach rechts und Y nach oben im Grundriss.

Die am Versuch orientierten Massen, Schwerpunkte und polaren Trägheiten werden auf neun Punkte pro Geschoss verteilt. Für die Verteilung wird die Entropie der neun Massenanteile bei gleicher Ausgangsgewichtung maximiert. Ein Newton-Verfahren löst die vier Momentenbedingungen für Masse, beide Schwerpunktkoordinaten und polare Trägheit. Die Exponentialform sichert positive Massen. Eine unbeschränkte quadratische Verteilung ergab am Eckpunkt C8 negative Werte und wurde verworfen. Die Vervollständigung der räumlichen Massen ist eine Modellannahme. Nur die horizontalen Massen sind aktiv. Die statischen Prüflasten aus Schwere, X, Y und Torsion wirken einzeln. Für jede Ebene werden je Lastbild sechs Schnittresultierende um den definierten Schnittpunkt geprüft.

Die Referenzwerte der Fremdrechnung sind sechs Perioden und effektive Massenanteile aus [Pinho, Bento und Bhatt, Tabelle 2.1](https://www.iitk.ac.in/nicee/wcee/article/14_05-01-0158.PDF#page=2). Die drei experimentellen Frequenzen stammen aus [Mola, Negro und Pinto, Kontrollversuch 0,02 g](https://www.iitk.ac.in/nicee/wcee/article/13_3304.pdf#page=8). STRUCT verwendet eine elastische Platte, die Stütze C6 als Stab und E = 30 GPa als ausdrücklich gesetzte Kontrollannahme. Unterzüge unterhalb der Platte sind über starre Versatzarme verbunden. Die Fremdrechnung verwendet ein anderes Materialmodell und eine starre Deckenscheibe. Die Zuordnung nach Frequenzrang ist ein erster Vergleich. Bei anderer Formenreihenfolge darf eine Rangabweichung nicht als gesicherte Abweichung derselben Mode interpretiert werden. Der Versuch wird nicht als Erdbebenzeitreihe nachgerechnet.

## Befund am unveränderten Modell

Für CF2 wurden 1.420 Knoten, 1.252 Schalendreiecke und 736 Stabelemente verwendet. Die 24 Kraft- und Momentensummen beider Laststufen am Fundament und am Geschossschnitt stimmen mit der Handrechnung bis auf weniger als 0,000001 kN bzw. kNm überein. Das prüft die Resultierenden des Systems. Die Messkanäle und die unabhängige Plattenrechnung haben eigene Bezugswerte.

| Vertikaler Weg in mm, nach unten negativ | Messung | STRUCT | Ritz 24 × 16 | Ritz 48 × 32 |
|---|---:|---:|---:|---:|
| VD5 · 945 s | −1,936 | −1,606 | −1,764 | −1,764 |
| VD5 · 1.800 s | −3,182 | −2,546 | −2,795 | −2,795 |

Die mittlere absolute Abweichung von den zwölf Wegmessungen beträgt 0,262 mm bei 945 s und 0,474 mm bei 1.800 s. Die größte Abweichung bei 1.800 s liegt an VD10 mit 1,207 mm. An VD12, VD13 und VD14 haben die kleinen rechnerischen Werte bei 1.800 s ein anderes Vorzeichen als die Messwerte. Für die Interpretation sind unter anderem Bezugspunkte, Bauzustand, Randbedingungen und Verbundsteifigkeit zu prüfen. Aus den Summen allein lässt sich keine Ursache der Abweichungen ableiten. Bei den aus Dehnung geschätzten Normalkräften erreicht die Differenz 15,42 kN. Die Stufen, Kanäle und Einheiten bleiben im Einzelnachweis getrennt.

Beim Wohnhaus in Grenoble weicht das Verhältnis der ersten beiden horizontalen Frequenzen aus Umgebungsanregung um +0,53 % ab. Die höheren Frequenzverhältnisse weichen in Querrichtung um −36,40 % und −44,28 % ab. Die erste Form war bereits Grundlage der Ersatzsteifigkeiten. Die höheren Formen zeigen die Grenze des reduzierten Modells. Die Originaldaten, die getroffenen Annahmen und die unsichere Modenzuordnung sind bei den jeweiligen Zeilen angegeben.

Beim SPEAR-Gebäude mit 1.158 Knoten und 1.350 Schalendreiecken wurden vier Lastfälle an drei Geschossschnitten überprüft. Bei allen 72 Komponenten liegt die Differenz zur unabhängigen statischen Summation unter 0,00000002 kN bzw. kNm. Für die Eigenfrequenzen ergibt sich beim Sortieren nach aufsteigender Frequenz ein anderes Bild.

| Rang | STRUCT in Hz | [Vergleichsrechnung](https://www.iitk.ac.in/nicee/wcee/article/14_05-01-0158.PDF#page=2) in Hz | Abweichung | [Versuch bei 0,02 g](https://www.iitk.ac.in/nicee/wcee/article/13_3304.pdf#page=8) in Hz | Abweichung |
|---|---:|---:|---:|---:|---:|
| 1 | 1,953 | 1,613 | +21,06 % | 1,19 | +64,08 % |
| 2 | 2,228 | 1,887 | +18,07 % | 1,29 | +72,69 % |
| 3 | 2,665 | 2,273 | +17,27 % | 1,50 | +77,69 % |
| 4 | 5,488 | 4,545 | +20,74 % | – | – |
| 5 | 6,499 | 5,556 | +16,99 % | – | – |
| 6 | 7,823 | 7,143 | +9,52 % | – | – |

Die Rangfolge für Torsion und Querverschiebung ist in den beiden Quellen verschieden. Ohne übereinstimmende Formvektoren ist der Vergleich nach Rang nur ein Hinweis. Materialzustand, Lagerung, Massenverteilung, Verbund und Steifigkeitsansätze erfordern eine eigene Prüfung. Die statische Gleichgewichtsprüfung validiert weder die Steifigkeit noch die Erdbebenberechnung.

Für die Mess- und Fremdvergleichsreihen wurde keine Annahmegrenze erfunden. Der Bericht weist sie als Vergleiche ohne Grenzwert aus. Auch bei engen Übereinstimmungen bleibt die fachliche Beurteilung offen.

## Wiederholen

Mit einem vorhandenen Python ab 3.11 und NumPy lässt sich die zusätzliche NIST-Rechnung ohne Netzwerk ausführen. `NFRL_Messung.py` liest optional die vom NIST bezogene Originaldatei unter Kontrolle ihres veröffentlichten Prüfwerts. Bei direkter Verwendung der ausgewerteten Kenngrößen ist die Arbeitsmappe nicht nötig.

```powershell
python Werkzeuge/NFRL_Ritz.py C:\Pruefung\NFRL-Ritz.json
$env:STRUCT_NFRL_RITZ = "C:\Pruefung\NFRL-Ritz.json"
$env:STRUCT_VERGLEICHE = "C:\Pruefung"
cargo test --locked referenz::tests
```

Einen leeren vorhandenen Zielordner verwenden. Ohne `STRUCT_VERGLEICHE` bleiben die Entwürfe im Arbeitsspeicher. Ohne `STRUCT_NFRL_RITZ` entfallen die zwei zusätzlichen Vergleichsserien. Die lokalen Entwürfe `NFRL-CF2.json`, `Grenoble.json` und `SPEAR.json` können jeweils über **Entwurf öffnen** und mit `--rechnen` in die [Prüfmappe](Pruefmappe.md) übernommen werden. Ein Vergleich wird durch das erneute Öffnen nicht fachlich bestätigt.
