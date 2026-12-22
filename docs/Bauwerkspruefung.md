# Schnittgrößen und Verformungen im Gesamtmodell prüfen

Das Ziel ist eine nachvollziehbare Antwort auf drei Fragen. Welche Kombination wirkt an welchem Ort? Ist der Schnitt im Gleichgewicht? Wie stark hängt der Wert vom Netz und vom gewählten Tragmodell ab?

## Die 35,16 Prozent am Kellerwandfuß

Die Zahlen stammen aus dem **synthetisch ergänzten Lastmanager-Haus**. Das ältere [Beispiel mit anderen Lasten](Gebaeude.md) hat ein anderes Netz und ist keine Gegenrechnung. In der Lastmanager-Variante wirken im Fall `ULS_STR-008` die Faktoren 1,35 auf G und 1,50 auf Q. Die vertikale Gesamtlast bleibt bei −8.109,399 kN. Die größte Absenkung der charakteristischen Gebrauchskombinationen gehört zu `SLS_CHAR-019`.

Am Rücksprung der Bodenplatte bei XYZ (8, 2, −3,1) m treffen zwei Wände zusammen. Die untersuchte Wand reicht in X von 8 bis 12 m. Man vergleicht den Betrag der beiden transversalen Schubkomponenten in der Wand. Die maßgebenden Dreiecksschwerpunkte liegen bei (8,1333, 2, −2,6200) und (8,0952, 2, −2,7480) m. Ihre Entfernung zur Ecke ändert sich von 0,498 auf 0,365 m.

| Zielweite m | Knoten | Dreiecke | Spitze kN/m | Feste Bezugsfläche kN/m | Wandfuß kN | Tiefstes uz im GZG mm |
|---:|---:|---:|---:|---:|---:|---:|
| 0,75 | 1.633 | 3.134 | 552,216 | 552,216 | 291,621 | −8,196 |
| 0,60 | 2.461 | 4.744 | 746,394 | 453,349 | 310,608 | −8,303 |
| 0,50 | 3.581 | 6.948 | 704,578 | 332,059 | 308,377 | −8,376 |
| 0,42 | 4.992 | 9.740 | 779,332 | 330,535 | 309,816 | −8,425 |

**Spitze** bezeichnet den größten Betrag an den Elementschwerpunkten der Wand 8f09. **Feste Bezugsfläche** bezeichnet den Betrag des integrierten und durch die Fläche dividierten Vektors auf dem ursprünglichen 0,144-m²-Dreieck. Die drei Eckpunkte liegen bei (8, 2, −3,10), (8,40, 2, −2,38) und (8, 2, −2,38) m. **Wandfuß** ist die Summe der inneren Elementknotenkräfte dieser Wand in Richtung ihrer Normalen über den gesamten unteren Rand, einschließlich der Ecken. Diese Größe enthält noch keine Subtraktion äußerer Knotenlasten. Sie ist weder eine Bodenreaktion noch ein Bemessungswert pro Meter.

Bei 0,75 und 0,60 m liegt das GZT-Maximum in den Elementmitten des **gesamten Gebäudes** auf dieser Wand. Bei 0,50 und 0,42 m wandert das Maximum in die Bodenplatte 8f25. In deren Elementmitten beträgt es im selben Fall 726,16 und 809,22 kN/m. Bei einer Gegenüberstellung immer Bauteil, Rechenort, Achsen und Auswertungsart mitlesen. Werte an den Dreiecksecken gehören in eine andere Reihe.

Die tiefsten Stellen der beiden feineren Gesamtnetze liegen in der Decke 8f26 bei (3,750 / 4,000 / −0,220) und (3,724 / 4,364 / −0,220) m. Die zugehörigen Verschiebungen unterscheiden sich im Betrag um 0,0484 mm. Die größte Differenz der **räumlichen Verschiebungsvektoren am selben Ort** über alle charakteristischen Gebrauchsfälle beträgt 0,0850 mm im Fall `SLS_CHAR-009`. Hierdurch wird auch ein anderer maßgebender Lastfall sichtbar.

Für das verwendete Dreieck ist die Verschiebung quer zur Schale linear. Deshalb gilt für seinen einzelnen Kraftanteil Fᵢ am Eckknoten

`Fᵢ = A · grad(Nᵢ) · Q̄ = (Lᵢ / 2) · Q̄⊥`

Dabei ist Lᵢ die gegenüberliegende Kantenlänge und die Normalrichtung weist von der Kante ins Dreieck. Lᵢ geht von 0,4000 auf 0,3014 m zurück. Der Betrag des einzelnen Kraftanteils sinkt von 107,77 auf 103,51 kN. Die Normalkomponente zur jeweiligen Kante steigt im Betrag von 538,84 auf 686,82 kN/m. Bei geänderter Kantenrichtung wächst auch der parallele Anteil von 120,79 auf 292,20 kN/m. Die geometrische Summe ergibt 552,22 und 746,39 kN/m. Die Differenz von 35,16 % betrifft einen **wandernden lokalen Spitzenwert**. Bezogen auf dieselbe Fläche sinkt der Betrag um 17,90 %. Die Änderung lässt sich auf die andere Mittelungsfläche und die Änderung der diskreten Lösung auf identischer Fläche aufteilen.

**Konsequenz.** Von 0,50 auf 0,42 m ändert sich der Spitzenbetrag nochmals um +10,61 %. Die feste Bezugsfläche ändert sich um −0,46 %, die Kraftsumme am Wandfuß um +0,47 % und der Betrag der Absenkung um +0,58 %. Auch zwei ähnliche Werte belegen allein keine Konvergenz. Eine einzelne Ecke ist nicht für die Bemessung abgesichert. Mögliche Ursachen der Konzentration sind die Idealisierung der starren Anschlusslinien, der Steifigkeitssprung und die einspringende Ecke. Aus vier Netzen lässt sich eine mathematische Singularität nicht beweisen. Für die Anschlussbemessung reale Anschlussbreite, Lasteinleitung, Lager- und Rissbedingungen, Bewehrungsführung und D-Bereich belegen. Es gibt keinen pauschalen Korrekturfaktor und keine automatische Begrenzung der Spitze.

## Gegenrechnung am ganzen Wandstreifen

Ein zweiter Rechenweg rekonstruiert aus den Verschiebungen und Drehungen der drei Ecken die tangentialen Schubverzerrungen entlang der Kanten. Aus jeweils zwei Kantenrichtungen am Eckpunkt folgen die zwei Schubkomponenten. Integration über dieselbe 4 m breite Wand ergibt für die senkrechte Komponente Qv die folgenden Werte. Die Schnitte liegen oberhalb der jeweiligen Messlinie. Positive v-Richtung ist global Z, die Schalenaußennormale zeigt in negative Y-Richtung.

| Höhe über Sohle | 0,75 m | 0,60 m | 0,50 m | 0,42 m |
|---|---:|---:|---:|---:|
| 0 cm | −244,83 kN | −299,35 kN | −299,71 kN | −303,26 kN |
| 18 cm | −274,30 kN | −313,12 kN | −311,37 kN | −313,29 kN |
| 36 cm | −296,49 kN | −321,23 kN | −318,40 kN | −303,02 kN |
| 54 cm | −311,37 kN | −217,98 kN | −149,78 kN | −182,19 kN |

Der Betrag des Integrals ändert sich auf den letzten zwei Netzen am unteren Rand um rund 1,18 %, bei 54 cm um 21,64 %. Die über einen 36 cm hohen Streifen gemittelte Komponente Qv liegt bei −77,65 und −78,14 kN/m. Ein stabiles Flächenmittel reicht für einen einzelnen Bemessungsschnitt nicht aus. Aus diesen Ergebnissen folgt kein allgemeiner Mindestabstand von einer Ecke. Auch die Querwände übertragen Kräfte entlang der seitlichen Ränder.

Die ersten seitlichen Anschlussknoten liegen bei 72,0 / 57,6 / 48,0 / 41,14 cm über der Sohle. Der 54-cm-Schnitt liegt in den beiden ersten Netzen unterhalb des ersten Anschlussknotens, in den beiden letzten darüber. Das erkennt man unmittelbar an der Summe der diskreten Knotenkräfte auf derselben Seite. Sie beträgt −291,62 / −310,61 / −141,31 / −170,95 kN. Ein Teil der Kraft fließt schon seitlich ab. Auch der Verlauf zwischen den Knoten bleibt netzabhängig. Eine zusätzliche Gegenrechnung kann die Höhe als feste Netzkante vorgeben.

## Ein Schnitt mit zwei Rechenwegen

Eine Messlinie ändert die Steifigkeitsmatrix standardmäßig nicht. Wer in **Netz und Lauf** die Option **Linie als feste Kante beider Netze anlegen** aktiviert, fordert eine passende Elementteilung für den nächsten Lauf an. Endpunkte sowie Kreuzungen mit Stäben, Rändern, Öffnungen und benachbarten Flächen werden in die Vernetzung übernommen. Die Linie hat keine eigene Steifigkeit, Masse oder Lagerwirkung. Ungeeignete schmale Dreiecke oder eine unvollständige Kantenfolge erfordern eine Korrektur. Vor und nach dieser Änderung den gesamten Entwurf erneut prüfen.

Auf einer vollständigen Linie berechnet STRUCT zusätzlich zum Integral der Spannungsresultierenden die resultierende Schnittwirkung aus den **inneren Elementknotenkräften der ausgewählten Schale**. Der so ermittelte Vektor ist ein Bauteilbeitrag zum räumlichen Schnitt. Er erfasst alle Materialintervalle auf dieser Geraden, einschließlich der Kräfte an ihren Endknoten. Bei einem Teilschnitt entfällt diese Gegenrechnung. Eine zusätzliche Teilbreite darf nicht die gesamte Querkraft der Wand zugeschrieben bekommen.

Die positive Feldseite nimmt Knoten genau auf der Linie in den negativen Teil auf. Die negative Feldseite lässt sie außerhalb. Die Wirkrichtung der ausgewiesenen Kräfte bleibt gleich. Um einen Sprung zu prüfen, zwei gleich gerichtete Linien auf dieselbe Stelle legen, mit verschiedenen Namen und unterschiedlichen Feldseiten. Zum Erzwingen der Kante reicht eine davon. Bei Lasten, Lagern oder Querwänden an der Linie sind die beiden Grenzwerte im Allgemeinen verschieden. In das Integral gehen die angrenzenden Elemente auf der gewählten Seite ein.

`sectionBalance.lines[].sectionReference` nennt erfasste Dreiecke, Knoten, Vollständigkeit, Lastgrenze und Lage zur Vernetzung. `cases[].sectionForce` weist den diskreten Vektor `nodal` und die Änderung `loadCorrection` der äußeren Lasten aus. `global` ist ihre Differenz, `local` derselbe Vektor in den Schnittachsen. `stressMinusLocal` zeigt das integrierte Schalenfeld abzüglich des lokalen Knotenergebnisses. Beide beziehen sich auf die Mitte von A und B. Diese Differenz beschreibt zwei Auswertewege und ist kein Gleichgewichtsrest. Ohne Lastabgrenzung bleibt `loadCorrection` leer und nur der diskrete Vektor ist verfügbar.

### Wie viel übernehmen die Nachbarbauteile?

Bei einer vollständigen Messlinie entlang der Netzkanten gibt es zusätzlich eine Bilanz der ganzen Anschlussreihe. Für jeden Knoten werden beide Beiträge der untersuchten Wand, die äußeren Lasten, die Reaktionen und die Kräfte der Nachbarelemente und starren Arme zusammengeführt. Kräfte und Momente beziehen sich zunächst auf den jeweiligen Knoten in globalen Achsen. Zum Summieren werden alle Momente auf die Mitte der Messlinie transportiert. Die Summen stehen in den lokalen Schnittachsen.

In `jointBalance.nodes` muss an jedem Knoten die folgende Summe in allen sechs Komponenten verschwinden.

`positive − negative + external + supports + Σ adjacent + Σ arms`

Für den geometrischen Schnitt werden die Anteile verteilter Lasten der gewählten Wand auf beiden Seiten abgegrenzt. In `jointBalance.geometric` lässt sich der Sprung danach direkt dem verbleibenden Lastanteil, den Reaktionen, den Nachbarbauteilen und den Versatzarmen zuordnen. In dieser Vorzeichenkonvention gilt

`negativeMinusPositive = remainingLoad + supports + Σ adjacent + Σ arms`

An einer Außengrenze kann eine Seite leer sein. Wer einzelne Knotenwerte addiert, muss den Hebelarm und die Richtung berücksichtigen. Bei einer Teillinie oder fehlender Knotenreihe entfällt diese Zusatzbilanz. Eine leere Angabe hat keinen bekannten Zahlenwert.

### Festgehaltene Messkante im Beispielhaus

Im Fall `ULS_STR-008` teilt die 4,00 m lange Linie 54 cm über der Bodenplatte die Wand 8f09. Ihre Enden liegen auf den beiden Querwänden. Die Zielweite des Grundnetzes beträgt 0,50 m. Die Wand und die gemeinsamen Ränder werden in drei Stufen verfeinert. Die Zahlen in kN gehören zur Komponente senkrecht zur Wand. Die Schnittachsen und damit die Vorzeichen bleiben für beide Feldseiten gleich.

| Stufe | Dreiecke Wand | Dreiecke Gebäude | Feld oben | Knoten oben | Feld unten | Knoten unten | Sprung unten minus oben |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 440 | 7.344 | −165,12 | −169,73 | −231,19 | −206,97 | −37,24 |
| 2 | 1.760 | 9.008 | −181,69 | −184,93 | −217,17 | −205,47 | −20,54 |
| 3 | 7.040 | 14.927 | −192,37 | −194,11 | −210,67 | −205,07 | −10,96 |

Die Sprünge sind aus den ungerundeten Knotenergebnissen berechnet. Die Querwände 8f08 und 8f0a tragen in der ersten Stufe −30,45 und −6,79 kN bei. In der dritten Stufe verbleiben −9,25 und −1,71 kN. Die Stufen verändern die einer Knotenreihe zugewiesene Länge des seitlichen Anschlusses. Ein Sprung an einer diskreten Knotenreihe ist daher nicht ohne Weiteres eine auf dieser Linie angreifende reale Einzellast.

Am Fuß selbst sinkt der Betrag der Knotensumme über diese drei Stufen von 328,94 auf 294,69 und 272,81 kN. In der dritten Stufe liegen am Anschluss die Beiträge der beiden Querwände bei −7,15 und +1,15 kN, die Bodenplatte liefert +278,81 kN. Das Gleichgewicht gilt weiterhin. Die kleine Änderung von 0,47 % auf den beiden gröberen, unabhängig erzeugten Netzen ist **keine Fehlerschranke**. Die Lage der Netzkanten beeinflusst den Kraftfluss an dieser Stelle stark.

In den letzten beiden lokalen Stufen steigt die Spitze in einer Elementmitte von 1.359,69 auf 1.443,35 kN/m. Der größte Unterschied der räumlichen Verschiebungen an gleicher Stelle über die charakteristischen Gebrauchsfälle beträgt 0,0315 mm. Die Differenz der Querkraftfelder beträgt im quadratischen Mittel 15,52 kN/m. Die Geometrie, die Steifigkeit der Verbindung und die Abgrenzung des Anschlussbereichs sind zu prüfen, bevor für die Bemessung eine wirksame Breite oder ein Stabwerk festgelegt wird.

## Flächenvergleich und lokale Verfeinerung

Für dieselbe Wand vergleicht STRUCT die beiden vorzeichenbehafteten Querkraftvektoren vor der Mittelung. In jedem Schnittdreieck wird das Quadrat ihrer Differenz exakt integriert. Bei den drei Eckwerten v₁, v₂, v₃ eines affinen Vektorfelds und der Teilfläche A ergibt sich das Integral aus A/12 mal der Summe der drei Betragsquadrate und dem Betragsquadrat der Vektorsumme. Der RMS-Wert ist die Wurzel aus der Summe dieser Integrale geteilt durch die Nettofläche. Die relative Angabe verwendet den RMS-Wert des feineren Felds als Bezug. Sie ist eine **Differenz zweier diskreter Lösungen**. Für eine Fehlerschätzung zur exakten Lösung bräuchte man zusätzliche Voraussetzungen.

Die Kontrolle mit separat rekonstruierten Kantenverzerrungen und Quadratur an den Kantenmitten der Schnittdreiecke liefert im Fall `ULS_STR-008` für die 10,772 m² große Wand ohne Fensterfläche die folgenden Werte.

| Paar der Zielweiten in m | RMS Ausgang kN/m | RMS Kontrolle kN/m | RMS der Vektordifferenz kN/m | Bezogen auf Kontrolle |
|---|---:|---:|---:|---:|
| 0,75 → 0,60 | 91,91 | 94,09 | 62,95 | 66,90 % |
| 0,60 → 0,50 | 94,09 | 81,16 | 50,06 | 61,68 % |
| 0,50 → 0,42 | 81,16 | 79,57 | 38,71 | 48,65 % |

Die geringe Änderung der Summe am Wandfuß und die Empfindlichkeit des lokalen Felds sind miteinander vereinbar. Für das Feld gilt dieselbe absolute und relative Projekttoleranz in kN/m wie für die einzelnen Kraftkomponenten. Das Programm vergleicht die **Norm der Differenz** mit dem Ziel. Die Differenz der Normen allein würde die örtlichen Richtungsänderungen übersehen.

Unter **Netz und Lauf → Lokal verdichten** lässt sich eine ganze Mittelfläche oder ein Kreis um eine Stelle der Fläche wählen. Eine Stufe halbiert die Kanten der betroffenen Dreiecke. Jede gemeinsame Kante wird auch in der Nachbarfläche und an dort verlaufenden Stäben geteilt. Die Übergangselemente berücksichtigen die längste Kante, siehe [Verfürth, Kapitel III.1](https://homepage.ruhr-uni-bochum.de/ruediger.verfuerth/files/lectures/AdaptiveFEM.pdf#page=93). Überlappende Bereiche addieren ihre Stufen nicht. Der höhere Wert entscheidet. Die Kontrolle darf bei zusätzlichen lokalen Stufen mit demselben Grundnetz rechnen. Die Grenzen für Elementzahl, Qualität und Knotenabstand bleiben bestehen. Die Lasten, Lagerreaktionen und Schnittresultierenden werden je Netz neu ermittelt.

Die 3D-Ansicht `qeck` zeigt je Dreieck das Maximum des Querkraftbetrags an den drei Ecken. `qdelta` zeigt die Verteilung des RMS der Vektordifferenz und `udelta` den größten räumlichen Abstand der beiden Verschiebungsvektoren auf demselben Ausgangsdreieck. Die Wegauswertung erfasst auch Kreuzungen der Elementkanten. Die Flächenfarbe gehört bei `qdelta` und `udelta` zum ganzen ursprünglichen Dreieck. Sein Schwerpunkt markiert die Zelle. `meshStudy.cases[].faceComparison[i]` nennt für das Ausgangselement i die drei RMS-Werte in Tabellenreihenfolge und die maximale Wegdifferenz in mm. Die Kennwerte je Bauteil einschließlich des größten lokalen Unterschieds stehen unter `shearFields`. Die vollständige Kontrollrechnung bleibt ein zweiter Lauf desselben Bauwerks.

## Alle Bauteile im selben Lauf

Unter **Ergebnisse → Alle Bauteile** lassen sich die Werte einer Fallgruppe nach Größe ordnen und nach Geschoss, Material, Kennung oder offenem Netzbefund eingrenzen. Ein Klick führt zur Stelle und zum zugehörigen Fall. Der Eintrag der Kontrolle zeigt deren eigene Extremstelle. Um denselben Ort zu beurteilen, die ortsfesten Differenzen und Schnittwerte öffnen. An einer gemeinsamen Lagerstelle kann dieselbe Reaktion bei mehreren Bauteilen erscheinen. Reaktionen nur einmal je Knoten summieren.

Im Bericht enthalten `memberEnvelopes.members` und `meshStudy.memberEnvelopes.members` die Hüllen aller vernetzten Bauteile. Bei geeigneten geraden Stäben umfasst `fieldMaxima` auch die Biegelinie im Element. Ein falsches `complete` kennzeichnet den begrenzten Auswertungsumfang. `maxNodalDisplacementMm` bezieht sich allein auf die Knoten. Die Verformung eines beidseitig gehaltenen Trägers kann dazwischen erheblich größer sein.

`meshStudy.ziel.families` und `memberFamilies` trennen Anzahl und Überschreitungen je Fallgruppe und Messgröße. Die maßgebende Zeile maximiert den absoluten Unterschied abzüglich der zulässigen Abweichung. Ohne Zielwerte bleibt die Beurteilung offen. Ein Vergleich zweier Hüllwerte allein kann den Wechsel des maßgebenden Falls verdecken.

Die **Netzabdeckung** bezieht sich auf den jeweiligen Träger oder die jeweilige Fläche. Ein Ausgangselement zählt nur dann als durchgehend verfeinert, wenn jedes überlappende Kontrollelement kürzer bzw. flächenmäßig kleiner ist. `coverage` trennt diese Elemente von unveränderten und anders zugeschnittenen Elementen und gibt den Anteil an der gesamten Länge bzw. Fläche an. Eine lokale Verfeinerung an der Wand kann die Deckenverformung beeinflussen, ohne die Decke selbst abzudecken. Bei unvollständiger Abdeckung bleibt die Bauteilprüfung offen. Auch 100 % Abdeckung sagen allein nichts über die Güte der Lösung aus.

Wird die Zielweite verkleinert, wird neu trianguliert. Bei 0,50 und 0,42 m sind bei Wand 8f09 nur 90 der 110 Ausgangsdreiecke flächendeckend kleiner geteilt. Das entspricht 88,20 % ihrer Fläche. Auf den übrigen 20 Dreiecken liegen auch anders zugeschnittene, größere Elemente. Für eine durchgehende Gegenrechnung **Grundraster beibehalten und alle Kanten halbieren** wählen. STRUCT behält die Zielweite bei und verdoppelt die Teilung. Aus einem Ausgangsdreieck entstehen vier Dreiecke, aus regulären Stababschnitten zwei Abschnitte. Reine axiale Ausfallstäbe bleiben ungeteilt. Zusätzliche lokale Stufen müssen für diese Variante auf null stehen. Bei begrenztem Speicher einzelne kritische Bereiche gezielt verfeinern und die verbleibenden offenen Bereiche benennen.

Vor der nächsten Netzstufe den Bericht sichern. Unter **Netz und Lauf** lässt sich das Kontrollnetz als neues Grundnetz übernehmen. Bei einer gleichmäßigen oder lokalen Halbierung kann STRUCT zusätzlich die nächste Stufe vorbereiten. Anschließend den geänderten Stand prüfen und wieder bestätigen. Diese Änderung betrifft den ganzen Rechenlauf. Ein Anzeige- oder Geschossfilter hat darauf keinen Einfluss.

### Lastpfade durch die Lager prüfen

Im **Netzvergleich → Lager und Lastpfade** steht jede Reaktion im Vorzeichen des globalen Koordinatensystems. Die Reihenfolge ist Ausgangsnetz, Kontrollnetz, Differenz. Die Differenz ist immer Kontrolle minus Ausgang. Der Vergleich benutzt die projektbezogenen Kraft- und Momententoleranzen der Kontrollschnitte. Ohne diese Angaben bleibt die Bewertung offen.

- Das Punktlager liefert nur seine tatsächlich gehaltenen Richtungen. Die Reaktion eines gleichzeitig vorhandenen Bettungsanteils bleibt separat. Ein Klick auf eine Punktreaktion öffnet den gewählten Fall an genau diesem Lager im Ausgangsnetz.
- Bei einem Linienlager zählen die angeschlossenen Randknoten. Treffen zwei feste Linien in derselben Bewegungsrichtung an einer Ecke zusammen, lässt sich die Eckreaktion nicht eindeutig aufteilen. STRUCT fasst die verbundenen Linien in dieser Richtung zusammen. Parallele Federn erhalten dagegen ihren jeweiligen Anteil entsprechend der Knotensteifigkeit. Eine Feder mit halber Einflusslänge hat bei sonst gleichen Eigenschaften die halbe Steifigkeit.
- Bei der Flächenbettung zählt die Summe der vertikalen Federreaktionen der Platte. Für die Momente gilt in beiden Netzen derselbe Bezugspunkt. Bei einer einzelnen Linie ist es ihre Mitte, bei einer Gruppe verbundener Linien oder einer Bettung die Mitte der Koordinatenausdehnung im Ausgangsnetz.

Zur Gegenprobe wird jedes Moment nach der Regel `M am Ziel = M am Lager + (Lagerort − Zielort) × R` umgerechnet. Am Ursprung vergleicht STRUCT die Summe der Gruppen mit der Gesamtreaktion des Lösers. Für jeden Gebäudeschnitt werden die Lasten und Lager der positiven Seite um den Schnittpunkt bilanziert. Ihre Summe muss der Schnittwirkung auf den negativen Teil entsprechen. Die Zuordnung von Grenzknoten folgt bei beiden Seiten derselben Eingabe. Bei der geometrischen Lastteilung liegen auch die verteilten Lasten auf der jeweiligen Seite. Die Zuordnung einzelner Lagerknoten ändert sich dadurch nicht.

Im JSON enthält `meshStudy.supportBalance.groups` die Zuordnung mit Knotenlage, Index im Reaktionsfeld und Gewicht je Richtung. Die Indizes beginnen bei null. `cases[].reactions` enthält je Gruppe beide Vektoren in der Reihenfolge Rx, Ry, Rz, Mx, My, Mz in kN und kNm. In `cases[].cuts` liefern `external` und `supports` die Lasten und Lager der Gegenseite, `internal` die Schnittwirkung und `residual` die Differenz. Unter `parts` stehen Gruppenindex und beide zum Schnittpunkt transportierten Beiträge. Die Anteile sind in der Summe schon enthalten. Bei mehr als 500.000 Kombinationen aus Gruppen, Ebenen und Fällen entfallen nur die Einzelbeiträge je Ebene mit einer Meldung in `detailOpen`. Der Druckbericht nennt bei einem gekürzten Auszug die Anzahl enthaltener Fälle.

### Warum ändert sich das Geschossmoment?

Im Hausbeispiel mit 0,60 m Grundraster und anschließender Halbierung aller Kanten entstehen aus 4.744 Dreiecken 18.976. Alle 26 tragenden Flächen haben eine vollständige Netzabdeckung. Die tiefste Stelle im Fall `SLS_CHAR-019` verschiebt sich von −8,303 auf −8,469 mm. Über alle charakteristischen Gebrauchsfälle beträgt die größte räumliche Differenz am selben Ort 0,291 mm. Für die Verschiebung allein liegen 18 der 26 Bauteile innerhalb der gewählten Toleranzen. Die Prüfung aller Größen zusammen bleibt für alle 26 offen.

Bei 3 Ebenen, 10 STR-Kombinationen und 3 globalen Richtungen halten alle 90 Kraftvergleiche das synthetische Prüfziel ein. Zehn der 90 Momentenvergleiche liegen darüber. Im Fall `ULS_STR-018` liegt der unterste Schnitt bei (6 / 4 / −1,60) m. Die Lasten oberhalb der Ebene wirken mit gleichen Hebelarmen. Nur die beiden vertikalen Punktreaktionen des Anbaus liegen oberhalb dieses Schnitts.

| Lager bei x = 16 m und z = −0,22 m | Rz Ausgang kN | Rz Kontrolle kN | ΔRz kN | Hebelarm y in m | ΔMx kNm |
|---|---:|---:|---:|---:|---:|
| y = 2 m | 738,975 | 742,620 | +3,645 | −2 | −7,291 |
| y = 8 m | 453,826 | 417,024 | −36,802 | +4 | −147,208 |
| Summe der Änderungen | | | −33,157 | | −154,499 |

Das Moment um X geht von −903,009 auf −1.057,508 kNm zurück. Die Differenz übersteigt den Zielwert von 54,875 kNm. Die Bilanz beider Netze stimmt, doch das statisch unbestimmte System leitet die Last anders in die Auflager. Die tatsächliche Stützweite, Steifigkeit, Kontaktfläche und Setzungsbedingungen des Anbaus müssen vor der Bemessung geklärt werden. Größere Toleranzen oder die willkürliche Wahl des kleineren Moments lösen dieses Problem nicht.

### Wo unterscheiden sich die Verschiebungen?

Bei der vollständigen Netzhalbierung liegen 3.992 von 234.200 Vergleichen der Schalenwege über der eingegebenen Grenze für den charakteristischen GZG. Jede gemeinsame Stelle kann in mehreren Bauteilen oder Fällen erscheinen. Die Anzahl ist deshalb kein Flächenanteil. In allen acht betroffenen Bauteilen gehört die größte Überschreitung zu `SLS_CHAR-019`. Je Zeile gilt der größte Wert von `|Δu| − Grenze` am selben Ort. Der Bezug sind die globalen Achsen, die Beträge sind in mm angegeben.

| Bauteil | Richtung | Über der Grenze in fünf Fällen | Differenz | Grenze |
|---|---|---:|---:|---:|
| OG Wand 8edf | Y | 60 | 0,1355 | 0,1296 |
| OG Wand 8ee0 | Y | 54 | 0,1378 | 0,1304 |
| OG Wand 8ee1 | Y | 208 | 0,1475 | 0,1307 |
| OG Wand 8ee3 | Y | 525 | 0,1495 | 0,1311 |
| OG Wand 8ee4 | Y | 450 | 0,1523 | 0,1307 |
| OG Dach 8f24 | Y | 2.597 | 0,1495 | 0,1311 |
| EG Wand 8f2e | Z | 80 | 0,2347 | 0,2170 |
| EG Platte Anbau E.03 | Z | 18 | 0,2416 | 0,2245 |

Die größte Absenkung des ganzen Gebäudes liegt auf der Decke 8f26. Diese Decke gehört nicht zur obigen Liste. Der Betrag der Verformung und die Abweichung zwischen zwei Berechnungen beantworten verschiedene Fragen. Den Verschiebungsverlauf über die Höhe und die Verdrehung der Geschosse mitprüfen. Beim Anbau zuerst den Übergang zum Hauptgebäude und die Lagerbedingungen klären. Die Zahlen stammen aus `meshStudy.ziel.memberFamilies`. Die gruppenübergreifenden Ortsangaben in `meshStudy.ziel.members` können auch zu einem STR-Fall gehören.

### Zwei Annahmen zur Lagerung getrennt prüfen

Eine feine Diskretisierung allein gibt keinen Aufschluss darüber, ob ein Auflager tatsächlich wie ein einzelner fester Punkt wirkt. Unter **Netz und Lauf → Zusätzlich mit feinerem Netz gegenrechnen → Zweite Lagerannahme** kann man die Punkt- und Linienlager des Tragwerks als Variante B kopieren. A bleibt das maßgebende Modell. Eine geänderte Lagerung wird nur durch eine eigene Änderung des Tragwerks zur neuen Grundlage. Bei einem Wechsel des PLAN-Stands werden die Eingaben beibehalten, der Beleg muss erneut zugeordnet und der Gesamtstand bestätigt werden.

1. In B die Lagerbedingungen einschließlich der Steifigkeiten und Richtungen bearbeiten. Benötigte Lastpfade aus A beibehalten. Bei einem Wechsel von Punkt auf Linie die betreffende Richtung am Punkt freigeben oder das Punktlager in B entfernen. Die Eingaben beschreiben das komplette Lagerbild von B. Eine Flächenbettung bleibt in beiden Varianten gleich.
2. Bezeichnung, Beleg und Annahmen eintragen. Punkte müssen in beiden Netzen vorhanden sein. Eine Linie muss vollständig am Rand einer ebenen Schale liegen. Beim Vergleich bleiben die Achsen, Steifigkeiten der Bauteile, Lasten, Kombinationen und Knoten des jeweiligen Netzes identisch. Bei einer Lücke wird kein Ersatzknoten gewählt. Ein gleicher Satz wirksamer Randbedingungen wird abgelehnt.
3. Das bestätigte Tragwerk wird viermal gelöst. Unter **Ergebnisse → Einfluss der Lagerung** stehen die Werte desselben Falls und die Änderungen an identischen Orten. In A führt ein Klick zum Fall und Ort im Grundnetz. Bei Schalen bezeichnet der Marker die ausgewertete Ecke des einzelnen Dreiecks. Die Flächenfarbe in der jeweiligen Komponentendarstellung bezeichnet dagegen die Elementmitte.
4. Pro Geschossschnitt, Netz und Lastfall die Differenz B − A beachten. Die Änderung dieser Differenz zwischen den Netzen ist die Wechselwirkung. Wenn sie groß ist, lässt sich die Empfindlichkeit gegenüber der Auflagerannahme noch nicht zuverlässig beziffern. Ein geringerer Zahlenwert ist kein Auswahlkriterium für die reale Lagerung.

Der Vergleich ist für lineare beidseitige Lager einschließlich linearer Federn vorgesehen. Einseitiger Kontakt, Ausfallstäbe, Theorie II. Ordnung und lagerabhängige Ersatzkräfte aus Erdbeben sind gesperrt. Negative vertikale Reaktionen sind bei reinen Drucklagern unzulässig. Eine rechnerische Fixierung kann Zug aufnehmen. Eine Rückhaltung muss deshalb auch konstruktiv belegt sein.

Im JSON ist `meshStudy.supportSensitivity` vom Hauptlauf getrennt. `primaryRuns` und `variantRuns` enthalten jeweils die Prüfwerte von Grund- und Kontrollnetz. Die zweite Annahme mit Quellen steht unter `system.kontrollnetz.lagerbild`. `supportBalance` innerhalb der Studie enthält alle Lagergruppen von B. Die Parameter `variantMeshCriteria` beziehen sich auf die Reaktions- und Schnittvergleiche von B. Sie stellen keine vollständige Bauteilprüfung von B dar. Unter `cases[].sections` beziehen sich die sechs Komponenten auf dieselben globalen Achsen und denselben Bezugspunkt wie die primären Geschossschnitte. Pro Fall und Netz enthält `responses[].differences` den Betragsspitzenort der Änderung je Komponente mit den vorzeichenrichtigen Werten beider Annahmen und ihren Begleitwerten. Bei identischer Stablast ist die Momentendifferenz zwischen Knoten linear. Für die Wegdifferenz zählen auch die Extremstellen der Differenz beider Biegelinien. Bei Schalen wird das affine Feld an den Dreiecksecken verglichen.

**Verknüpfung 26 im lokalen Prüfpaket** öffnet `Haus-Lagerannahmen.json` mit beiden Lagerbildern. A hält die beiden Ecken des Anbaus in Z. In B halten bei x = 16 m und z = −0,22 m zwei je 60 cm lange Linien von y = 2,0 bis 2,6 m und von 7,4 bis 8,0 m dieselbe Richtung. Jede Linie erfasst zwei Knoten im Ausgangsnetz und drei im Kontrollnetz. Für `ULS_STR-018` ergeben sich im untersten Geschossschnitt folgende Momente.

| Mx um (6 / 4 / −1,60) m | Grundnetz kNm | Kontrollnetz kNm | Kontrolle minus Grundnetz kNm |
|---|---:|---:|---:|
| A · Punkte | −903,009 | −1.057,508 | −154,499 |
| B · Linien | −900,123 | −1.060,452 | −160,329 |
| B minus A | +2,886 | −2,944 | −5,830 |

Die Änderung allein durch die Lagerlänge ist hier mit knapp 3 kNm erheblich kleiner als der Einfluss des Netzes. Auch das Vorzeichen wechselt. Keines der beiden Lagerbilder hält das Ziel für dieses Geschossmoment ein. Bei `SLS_CHAR-019` liegen im Kontrollnetz die tiefsten Verschiebungen bei −8,469 und −8,471 mm. Der größte Unterschied an jeweils identischen Orten beträgt 0,089 mm. Der Vergleich der beiden Minima allein würde diesen Unterschied verbergen.

Der Abgleich beider Varianten ergibt negative vertikale Reaktionen allein im Basisfall `Q` ohne G. Im Kontrollnetz sind es bis zu −0,042 kN je Knoten. Die untersuchten Kombinationen mit ständigen Lasten liefern keine negative vertikale Reaktion. Diese Beobachtung gilt nur für die gewählten Fälle und Lager. Der Basisfall allein belegt kein Abheben unter einer bestimmten Bemessungskombination. Falls Zug ausgeschlossen ist, sind die maßgebenden Lastsituationen mit passendem Kontaktmodell einzeln zu rechnen.

### Unabhängiger Rechenweg für das synthetische Haus

Das lokale Prüfpaket enthält `Pruefung/Nachrechnen.py` für die Kontrolle der Lasten, Schnitte und Berichtswerte sowie `Pruefung/Hausvergleich.py` für einen zweiten Gleichungslöser. `Pruefung/Lagervergleich.py` übernimmt dessen Elementansatz, legt die zwei Lagerbilder unabhängig neu an und berechnet alle vier Lösungen aus dem Grundmodell, bevor es den Bericht zur zweiten Lagerannahme öffnet. Es prüft je Fall auch die Maximaländerungen zwischen beiden Lagerungen bei Wegen, Schalenkräften und Momenten. Die drei Programme lesen die mitgelieferten Rechendaten. Sie verändern weder Projekt noch Bericht.

Die Programme benötigen Python ab 3.10 mit aktivierten Prüfungen, die beiden FEM-Vergleiche zusätzlich NumPy ab 1.24. Für die Lagerstudie die beiden Dateien `Haus-Halbierung-Rechendaten.json` und `Haus-Lagerannahmen-Rechendaten.json` im selben Ordner bereitstellen. Aufruf im Quellstand mit `python Werkzeuge/Lagervergleich.py "Pfad/zum/Ordner/Beispiele"`. Die Skripte sind gezielt auf die synthetischen Eingaben abgestimmt. Eine geänderte Geometrie, andere Lasten oder ein anderes Lagerbild erfordern eigene Vergleichsmodelle.

Die identische Gegenrechnung liegt im Quellstand unter `Werkzeuge/Hausvergleich.py`. Mit `python Werkzeuge/Hausvergleich.py "Pfad/zum/Ordner/Beispiele"` werden die vier Dateien `Haus-Lastmanager-Rechendaten.json`, `Haus-Kontrollschnitte-Rechendaten.json`, `Haus-Folgestufe-Rechendaten.json` und `Haus-Halbierung-Rechendaten.json` gelesen. Sie müssen zum beschriebenen synthetischen Haus passen. Die Rechenprobe erfordert NumPy ab 1.24 und aktivierte Python-Prüfungen. Für die normale Benutzung von STRUCT wird Python nicht benötigt.

Der zweite Löser übernimmt Netzkoordinaten, Achsen und Eingaben der Hausbeispiele. Er bildet die Steifigkeit aus den Kantenbedingungen und den Flächenträgheitsmomenten, integriert Polygon- und Linienlasten erneut und eliminiert die unbekannten Bewegungen blockweise. Für alle 27 Fälle werden Knotenbewegungen, Drehungen, Lagerreaktionen, innere Kräfte und Momente verglichen. Das Kontrollnetz mit 49.254 freien Freiheitsgraden erzeugt er selbst durch Halbieren der gemeinsamen Kanten. Für diese Stufe werden 3.640 Hüllwerte und die Unterschiede der Wege und Querkraftfelder auf jeder Ausgangsfläche kontrolliert. Arbeit und Energie sowie die Gegenseitigkeit der drei Basisfälle sind zusätzliche Kontrollen.

Die beiden Löser reproduzieren am ursprünglichen Netzpaar die örtlichen Spitzen 552,216 und 746,394 kN/m. Der größte Unterschied der Querkraftkomponenten in den Elementmitten liegt dort unter 0,00000003 kN/m. Die Übereinstimmung gilt für dasselbe idealisierte Modell. Sie belegt weder die Konvergenz an der Ecke noch die Eignung des gewählten Anschlusses für ein reales Gebäude.

### Drei Netzstufen für dieselben Lasten

Für die dritte Stufe teilt `Werkzeuge/Folgenetz.py` alle realen Dreieckskanten der zweiten Stufe nochmals in der Mitte. An den Anschlüssen teilen sich die betroffenen Flächen weiterhin die Knoten. Die folgenden Zahlen stammen aus dem getrennten Prüfprogramm. Die 75.904 Dreiecke und 193.532 freien Freiheitsgrade lagen über der früheren Grenze. Die [Anschlusskontrolle](Anschlusskontrolle.md) beschreibt den zusätzlichen Lauf in STRUCT auf 64-Bit-Systemen. Alle drei Stufen haben die Geometrie, Lasten, Bettung und Punktlager von `Haus-Halbierung`. Das Raster beginnt bei 0,60 m. Der Vergleich mit dem ursprünglichen 0,75-m-Raster steht am Anfang dieser Anleitung.

| Fall und Größe | 4.744 Dreiecke | 18.976 Dreiecke | 75.904 Dreiecke |
|---|---:|---:|---:|
| STR 008 · größte Schubresultierende in den Dreiecksmitten von 8f09, kN/m | 746,39 | 974,97 | 1.122,70 |
| STR 008 · Betrag des Schubmittelwerts auf denselben 0,144 m², kN/m | 453,35 | 327,66 | 300,83 |
| STR 008 · Summe der Querkräfte aus der Wand entlang des Fußes, kN | 310,61 | 316,63 | 303,10 |
| STR 018 · Reaktion am Anbau, y = 2 m, kN | 738,97 | 742,62 | 741,29 |
| STR 018 · Reaktion am Anbau, y = 8 m, kN | 453,83 | 417,02 | 399,03 |
| STR 018 · Mx im untersten Gebäudeschnitt, kNm | −903,01 | −1.057,51 | −1.126,83 |
| SLS CHAR 019 · tiefster Punkt des Gebäudes, mm | −8,3034 | −8,4686 | −8,5209 |
| SLS CHAR 019 · mittleres uy am Dach nach Flächenanteil, mm | +0,4122 | +0,5428 | +0,5977 |

Vom zweiten zum dritten Netz beträgt die Änderung von Mx im Fall 018 noch −69,33 kNm. Davon kommen +2,65 kNm aus dem Lager bei y = 2 m und −71,98 kNm aus dem Lager bei y = 8 m. Das numerische Ziel von 58,34 kNm ist überschritten. In den zehn STR-Fällen liegen über alle drei Schnitte 0 von 90 Kraftkomponenten und 10 von 90 Momentenkomponenten über den Testgrenzen. Das flächengewichtete quadratische Mittel der **Differenz** beider Schubfelder beträgt auf der Kellerwand im Fall 008 noch 25,24 kN/m. Bei 24 von 26 Flächen überschreitet dieses Maß in mindestens einem STR-Fall die Vorgabe. Die Ecke bleibt für eine lokale Bemessung offen. Auch die Schwankung der Kraftsumme am ganzen Wandfuß gehört zum Befund.

Im Gebrauchszustand ändert sich der Wegvektor am stärksten an (12, 8, 6,18) m um 0,1421 mm. Für die einzelnen Komponenten gilt hier als **synthetische Netzvorgabe** 0,10 mm zuzüglich 5 % des größeren Betrags. Alle 26 Flächen bleiben beim letzten Vergleich für alle fünf charakteristischen, fünf häufigen und vier quasi-ständigen Kombinationen innerhalb dieser Vorgabe. Das Programm prüft im dritten Netz auch die Dreiecksinnenräume. Für die beiden linearen Felder a und b in mm ist der Abstand zur Grenze gleich `0,975 |b−a| − 0,025 |b+a| − 0,1`. Auf jeder Seite von `a+b=0` ist dieser Ausdruck konvex. Eckpunkte und Schnittpunkte dieser Geraden mit den Dreieckskanten genügen. Der kleinste Abstand unter der Grenze beträgt 0,0693 mm.

Die Wegprüfung betrifft die Empfindlichkeit gegenüber dem Netz. Für die zulässige Durchbiegung, den Ausbau und die Differenzsetzungen sind eigene Projektgrenzen nötig. Die Annahmen zum Anschluss des Anbaus, die Bettung, der Steifigkeitszustand und die Gültigkeit der angesetzten Lasten bleiben am realen Projekt zu prüfen.

### Geschosswege, Setzungen und Drehung

Zwei Punkte A und B mit Bauteilkennung und Koordinaten in Metern festlegen. STRUCT berechnet `Δu = u(B) − u(A)` in jedem vollständigen Fall. Der Wert kann eine globale Komponente, der Betrag in XY oder XYZ oder die Projektion auf die Ausgangsachse AB sein. Bei lotrechten Paaren erscheint zusätzlich der Horizontalweg geteilt durch die Höhe. Die Projektion entspricht einer Längenänderung erster Ordnung. Im Inneren einer Schale gelten die Dreiecksfunktionen, auf der Stabachse die Biegelinie des linearen Laufs. Im inkrementellen Stabmodell nur vorhandene FE-Knoten verwenden. Punkte in Öffnungen oder mehrdeutige Zuordnungen sperren den Auftrag.

Eine optionale waagrechte Bezugsplatte liefert einen Vergleich mit einer kleinen starren Bewegung. Jeder Dreiecksknoten erhält ein Drittel der angeschlossenen Flächen. Aus den Knotenverschiebungen folgen der flächengewichtete Mittelwert und die Drehung ω, die die gewichtete Summe der quadratischen Restwege minimieren. Der Drehanteil am Messpaar ist `ω × (B − A)`. Die mittlere und die größte Restabweichung zeigen, wie gut dieser Ansatz die Platte beschreibt. Der verbleibende Weg ist eine Diagnose. Für Grenzen zählt stets der vollständige Relativweg. Aus der Ausgleichsrechnung folgt keine Aussage über die Ursache.

Die Grenzen sind für jede GZG-Gruppe in mm oder als L/n einzugeben. L bezeichnet den Abstand zwischen A und B. Ist beides eingetragen, zählt die engere Grenze. Ohne positive Vorgabe bleibt die Bewertung offen. Änderungen der Quelle erfordern eine neue fachliche Grundlage. Der Bericht hält beide Knotenwege oder Interpolationen, die Fallkennung und die Lage im jeweiligen Netz fest. In JSON stehen die Daten in `sectionBalance.movementPairs` und `meshStudy.sectionBalance.movementPairs`. Bei einer zusätzlichen Lagerstudie enthält `meshStudy.supportSensitivity.variantMovementPairs` die beiden Netze von B in dieser Reihenfolge.

Der lokale Fall `Haus-Geschosswege` ergänzt acht Messungen ohne Veränderung am statischen System. Im Ordner `Beispiele` liegen die Rechendaten und der HTML-Bericht. `python Pruefung/Folgenetz.py` im Prüfpaket oder `python Werkzeuge/Folgenetz.py "Pfad/zum/Ordner/Beispiele"` im Quellstand benötigt 64-Bit-Python, NumPy und mindestens 3 GiB freien Arbeitsspeicher. Die dritte Netzstufe kann mehrere Minuten dauern. Der Vergleich verwendet das feste synthetische Haus und zusätzlich die Messungen, sofern die zugehörigen Rechendaten im selben Ordner liegen.

### Räumlicher Rahmen mit geschlossener Lösung

Der zweite Gebäudefall trennt die Rechengenauigkeit von der Frage, wie ein reales Bauwerk zu idealisieren ist. Vier am Fuß eingespannte Stützen mit 40 × 40 cm stehen an den Ecken eines 6 × 4 m großen Rechtecks. Sie laufen über zwei jeweils 3 m hohe Geschosse durch. Auf 3 und 6 m Höhe verbinden vier beidseitig biegegelenkige Riegel mit 30 × 55 cm die Stützen. Das elastische Material hat E = 30 GPa. Es gibt keine zusätzliche Deckenwirkung. Das Beispiel prüft die Theorie I. Ordnung und die Lagerung im unverformten System.

Die ständige Gleichlast G beträgt 12 kN/m je Riegel, die veränderliche Gleichlast Q 6 kN/m. Ein zusätzlicher Eigengewichtsansatz ist in diesem Rechenbeispiel ausgeschlossen. Der gemeinsame Lastfall H enthält an jedem der vier Eckpunkte die Kräfte (2 / −1 / 0) kN auf der unteren und (4 / −2 / 0) kN auf der oberen Ebene. G, Q und H sind frei angesetzte Prüfwerte. Die 16 Stäbe werden in der zweiten Rechnung in insgesamt 64 Elemente unterteilt.

- Die Riegel einer Ebene haben bei gleichmäßiger Verschiebung der Stützenköpfe keine zusätzliche Verdrehung aus der horizontalen Last. An jeder Ecke wirken in Z die Reaktionen aus je einem halben langen und einem halben kurzen Riegel. Für eine kombinierte Gleichlast q entstehen 5 q je Ebene und 10 q je Fußpunkt in kN.
- Der Riegel R-2-A verläuft auf der oberen Ebene von (0 / 0 / 6) bis (6 / 0 / 6) m. Am positiven x-Ufer gilt `Vz(x) = q (x − L/2)` und `My(x) = −q x (L − x)/2`. Bei 1,35 G und 1,50 Q ist q = 25,2 kN/m. Der linke und rechte Grenzwert im Feld betragen −75,60 und +75,60 kN. Das Moment in Feldmitte beträgt −113,40 kNm.
- Für G + Q folgen aus `5 q L⁴ / (384 EI)` und q = 18 kN/m am selben Träger 2,434 mm Durchbiegung relativ zur Verbindungsgeraden der verschobenen Feldenden. Mit EA = 4.800.000 kN der Stütze beträgt die axiale Verkürzung am Dach `(10 q · 3 + 5 q · 3) / EA`, also 0,169 mm. Die absolute Absenkung in Feldmitte beträgt 2,603 mm.
- Eine horizontale Kraft F in Höhe a liefert für die eingespannte Stütze in Höhe z die Verschiebung `F · min(a,z)² · [3 max(a,z) − min(a,z)] / (6 EI)`. Die beiden Lastanteile addieren sich. Für H allein betragen die horizontalen Kopfverschiebungen (5,203 / −2,602) mm. Der Geschossschnitt durch den Grundrissmittelpunkt auf z = 1,50 m ergibt (24 / −12 / 0) kN sowie (42 / 84 / 0) kNm. Für den Schnitt auf z = 4,50 m ergeben sich (16 / −8 / 0) kN und (12 / 24 / 0) kNm.

Die Gegenrechnung prüft alle Basisfälle und Kombinationen mit ihren eigenen Faktoren. Für einen Stab enthalten `responseChecks.fields[].rows` und `refinedRows` die Auswertung derselben Messstrecke in beiden Gesamtnetzen. Die Nummer der Kontrolle verweist auf `meshStudy.refinedBars` mit der zugehörigen Achse, Kennung und den beiden Gelenken. Ein Wechsel der Extremstelle ist möglich. Der Lastfall, die Begleitwerte und die Koordinaten gehören immer zur jeweiligen Zeile. Nachträglich geänderte Messfelder verwenden die gespeicherten Knotenwege und Endkräfte desselben Laufs.

Der Test `beide_geschosse_alle_faelle_und_beide_netze` erstellt den synthetischen Entwurf über die reguläre Anwendungsschnittstelle. Mit der optionalen Umgebungsvariable `STRUCT_RAHMEN` legt er `Rahmen.json` in einem vorhandenen Verzeichnis ab und öffnet die Datei erneut. Die Datei darf dort noch nicht existieren. Im lokalen Prüfpaket startet die Verknüpfung 25 den Rahmen.

### Gegenrechnung am Stab UZ-04

Der eigene synthetische PLAN-Träger ist 6 m lang, 30 cm breit und 55 cm hoch. Mit E = 30 GPa, 20 kN/m in G sowie einer Einzellast von 30 kN in Q bei x = 2 m entstehen bei 1,35 G und 1,50 Q die Auflagerkräfte 111 und 96 kN. Am positiven x-Ufer gilt vor der Einzellast `Vz = 27 x − 111` in kN, danach kommen 45 kN hinzu. Die Grenzwerte bei x = 2 m sind −57 und −12 kN. Das Moment in kNm ist `My = 13,5 x² − 111 x + 45 max(0, x − 2)`. Das Minimum beträgt −170,667 kNm bei x = 2,444 m. Die Lastposition und die Station des maßgebenden Moments unterscheiden sich.

Die elastische Biegelinie für G + Q hat bei x = 2,931 m ein Minimum von −3,629 mm. Für das kürzere Messfeld 1 bis 5 m ist die Gerade durch die beiden verschobenen Feldenden abzuziehen. Dann beträgt die tiefste Abweichung −1,797 mm bei x = 2,955 m. Die beiden Werte gelten für dasselbe Tragwerk. Der Feldabschnitt erhält keine neuen Auflager. Grenzwerte in den Prüfdaten sind ausschließlich synthetische Eingaben.

## Ablauf

1. **Tragwerk** öffnen. Einheiten, Wahl der Mittelflächen, Höhen, Öffnungen, Verbindungen, Lagerungen, wirksame Steifigkeiten und die Bilanz aller Körper prüfen. Der [Lastmanager](Lastmanager.md) liefert die Gewichtsermittlung und die getrennten Stellungen. Jede Einwirkung und ihre Herkunft dokumentieren.
2. Unter **Netz und Lauf** einen Gebäudeschnitt oder eine Schalenlinie hinzufügen. Bei einem Geschossschnitt mit Normale (0, 0, 1) wird der untere Teil betrachtet. Festlegen, ob Knoten auf der Ebene dazugehören. Die Summe aus Lasten, Reaktionen und Schnittgrößen muss mit den um den Bezugspunkt gebildeten Momenten im Gleichgewicht stehen. Bei II. Ordnung ist dieser Freischnitt gesperrt.
3. Für eine Schalenlinie A und B in der Mittelfläche wählen. z ist die Flächennormale, n = z × AB / Länge, t = −AB / Länge. Der positive Schnitt wirkt auf das negative Schnittufer. Liegt die Linie auf Elementkanten, wählt die Feldseite den Grenzwert. Auf demselben geraden Stück lassen sich beide Seiten mit zwei getrennt benannten Linien prüfen. Eine Öffnung erzeugt getrennte Messstrecken.
4. Eine feste Streifenbreite optional links und rechts der Linie festlegen. Bei einer **vollständigen Randkante** zusätzlich die inneren Knotenkräfte anfordern. Die Randknoten müssen im Netz vorhanden sein. Eine Teillänge ohne belegte Endknoten oder eine innere Linie ist dafür unzulässig.
5. Ein feineres Kontrollnetz und begründete Projektgrenzen festlegen. Je Einheit gilt `|B − A| ≤ absolut + relativ · max(|A|, |B|)`. Die absolute Größe schützt vor sinnlosen Prozentwerten nahe null. Die Grenzen sind eine fachliche Eingabe. Überschreitungen in einer Komponente bleiben bei der anderen sichtbar.
6. Den Gesamtstand ausdrücklich bestätigen und rechnen. In **Ergebnisse** die Kombination, zugehörigen Komponenten und den Ort in 3D öffnen. `qabs` zeigt den Betrag von Qx und Qy am Elementmittelpunkt, `mhaupt` den größten Hauptmomentenbetrag. Ein Filter ändert nur den sichtbaren Ausschnitt.
7. Über die Suche **Feld- und Schnittprüfung** aufrufen. Bei einem Stab Anfang und Ende ab A in Metern eingeben. Bei Schalen die zuvor berechnete Linie auswählen. Messrichtung und Weggrenzen je GZG-Familie projektbezogen angeben. 0 lässt die jeweilige Bewertung offen. Für die relative Auswertung zählt die Sehne der verschobenen Enden. Bei Öffnungen ist jede zusammenhängende Materialstrecke eine eigene Messbasis. Ein Endpunkt ist nicht automatisch ein Auflager.
8. **Prüfbericht** und Maschinenbericht gemeinsam aufbewahren. Revisionsänderungen, Materialwechsel, Laständerungen und geänderte Felder verlangen eine Neubewertung. Ein erneuter Rechenlauf mit unverändertem Modell löst keine fachliche Freigabe aus.

## Rechenverfahren und Grenzen

- Der Schalenfreischnitt über Elementknotenkräfte dient dem diskreten Gleichgewicht. Er ordnet äußere Lasten nach den belasteten Knoten zu. Geradlinige Stablasten werden auf die eingeschlossene Länge aufgeteilt. Die Momentenbilanz enthält auch starre Versatzarme. Alle Kräfte stammen weiterhin aus dem Gesamtsystem.
- Im zweiten Schritt teilt die geometrische Lastgrenze verteilte Lasten ebener Schalen an der Ebene. Für Druckfelder werden die getroffenen Dreiecke samt tatsächlicher Überdeckung und erstem Moment geschnitten. Bei linear veränderlichen Streckenlasten wird über die verbleibende Länge samt Hebelarm integriert. Die Differenz zur Knotenzuordnung wird fallweise mit den tatsächlichen Kombinationsfaktoren auf die Lastseite addiert und auf der Schnittseite abgezogen. Lager, Bettung, Einzelkräfte und Erdbebenkräfte bleiben an ihren FE-Knoten. Bei gesondertem Stützwand-Erddruck und betroffenen gekrümmten Schalen fehlt die geometrische Lastgrenze. Das Programm kennzeichnet die verbleibende diskrete Rechnung.
- Ein Linienschnitt integriert die Spannungsresultierenden auf der geometrischen Strecke, einschließlich des Momententransports. Die Membrankräfte sind je Dreieck konstant. Die Biegemomente sind im Grundelement konstant und mit inneren Drehungen quadratisch. Das Schubfeld ist affin. Mit dem Hebelarm wird der Integrand höchstens quadratisch. Ausgewertet werden beide Enden und die Mitte des geschnittenen Teilstücks. Ein Integral der diskreten Schubspannungen ist auf allgemeinen Schnitten nicht exakt gleichgewichtig. Es wird nicht künstlich an die Knotenbilanz angeglichen.
- Das Kontrollnetz schneidet beide Triangulierungen geometrisch. Für das Mittel über eine feste Fläche zählt der **Schwerpunkt jedes tatsächlichen Überschneidungspolygons**. Für Wegkomponenten werden auch Kantenkreuzungen ausgewertet. Für die Abweichung von Beträgen werden die ausgewerteten Punkte angegeben. Es gilt keine allgemeine Extremaussage für die Differenz zweier Beträge. Bei Stäben werden gleichzeitig vorhandene Endkräfte und die vollständige Biegelinie verglichen.
- Der lineare Stab verwendet die Euler-Bernoulli-Krümmung und globale Knotenwege. Die Auswertung sucht Extrema zwischen den Knoten, auch innerhalb eines frei gewählten Messfelds. Eine signierte Vorform ist parabolisch und zählt zur relativen Gebrauchsmessung. Auflagerverschiebungen werden gesondert sichtbar. Bei II. Ordnung, ausgefallenen Stäben, gekrümmten Achsen und unvereinbaren Lastansätzen ist diese Ergänzung gesperrt.
- Für Stahl und Holz werden die elastischen Normalspannungen aus gleichzeitigem N, My und Mz über den Feldabschnitt untersucht. Auch innere Extremstellen der kombinierten Spannung können maßgebend sein. Die Eingangswerte sind belegte projektbezogene Grenzwerte. Stabilität, Schub und Materialinteraktion sind in [Stahlbau](Stahlbau.md) und [Holzbau](Holzbau.md) getrennt zu prüfen. Für Holz ist ein Kriechanteil aus der zugehörigen quasi-ständigen Laststellung nur bei gleichem Kriechverhalten des linearen Systems vorgesehen. Lokale Schubverformung und nationaler Nettoansatz verbleiben beim EC5-Fachnachweis.
- Die EC2-Streifenprüfung verwendet Gleichungen 6.2a/b für ungestörte, gleichmäßig dicke isotrope Normalbetonflächen ohne Querkraftbewehrung. Die Längsbewehrung muss in beiden Messrichtungen und auf beiden Seiten mit mindestens lbd + d ab dem Schnitt belegt sein. Aus beiden Lagen zählt der jeweils kleinere Widerstand. Druck wird nicht günstig angesetzt, Zug wird abgezogen. Die zusätzliche Summe der beiden gerichteten Ausnutzungen ist eine konservative Projektkontrolle. Sie ersetzt keine Interaktionsregel eines nationalen Anhangs. Bewehrungsgeometrie, Durchstanzen, Verbund, Stabilität, Anschluss und gerissene Steifigkeit sind eigenständige Aufgaben.
- `sectionBalance` enthält Schnitte, Achsen, Abschnitte und Grenzwerte. `meshStudy` führt das zweite Netz mit der tatsächlichen Fallzuordnung und `ziel` für die Toleranzen. `responseChecks` bindet die Felder und die numerischen Befunde an den Gebäudelauf. `designApproved` bleibt falsch. `ULS_SEIS` bleibt von `ULS_STR` getrennt.

## Quellen zum Verfahren

Für die Bewegung der Bezugsplatte siehe [NIST zum gewichteten Ausgleich](https://www.itl.nist.gov/div898/handbook/pmd/section4/pmd432.htm) und [University of Washington, Abschnitt 3.5.3 zu kleinen Drehungen](https://courses.washington.edu/mengr503/Chapter_3.pdf#page=34).

Für den Rahmen lassen sich die beiden Verschiebungsansätze bei [Purdue University, ME 323, Kragarm mit Einzellast, Fall 4](https://www.purdue.edu/freeform/me323/wp-content/uploads/sites/2/2023/10/Exam2-Equations-_Superposition_Fall-2023_10_27_2023.pdf#page=2) und [MIT OpenCourseWare, Einfeldträger mit Gleichlast](https://ocw.mit.edu/courses/2-082-ship-structural-analysis-design-13-122-spring-2003/737b352ff63d7f434bc26dbde30f8775_notes_27_buckling.pdf#page=1) nachschlagen. Die Überlagerung setzt ein lineares System voraus.

Die [Energieanteile der Reissner-Mindlin-Platte](https://web.mit.edu/kjb/www/Publications_Prior_to_1998/Mixed-Interpolated_Elements_for_Reissner_Mindlin_Plates.pdf#page=2) beschreiben Brezzi, Bathe und Fortin. Für die Energieprüfung kommen hier noch Membran und elastische Bettung hinzu.

Zur Interpretation von Eckspitzen siehe [COMSOL zur lokalen Netzverfeinerung](https://www.comsol.com/blogs/how-identify-resolve-singularities-model-meshing). Das Prinzip der Auswertung mit Elementknotenkräften erläutert [Abaqus zu Freischnitten](https://docs.software.vt.edu/abaqusv2026/English/SIMACAECAERefMap/simacae-m-Fbd-sb.htm). [Lee, Lee und Bathe zur Konvergenz von Dreiecksschalen](https://web.mit.edu/kjb/www/Principal_Publications/The_MITC3%2B_shell_element_and_its_performance.pdf) untersuchen ein weiterentwickeltes Element. STRUCT verwendet den eigenen linearen Kantenansatz. Diese Quellen sind keine unabhängige Validierung der Anwendung.

Zum Normalbetonstreifen siehe [EN 1992-1-1 Abschnitt 6.2.2](https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf#page=96) und den [deutschen nationalen Anhang](https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf#page=120). Ausgaben und Einführung am Standort prüfen. Die österreichischen Werte müssen aus dem anwendbaren nationalen Text eingegeben werden. Für Endverformungen siehe [EN 1995-1-1 Abschnitt 2.2.3](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=49) einschließlich der projektbezogenen Änderungen. Für Stahl siehe [EN 1993-1-1 Abschnitt 6](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf).
