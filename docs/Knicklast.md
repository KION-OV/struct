# Globale Knicklast und Eigenformen

Die Verzweigungsanalyse ermittelt den Lastfaktor des gesamten gekoppelten Gebäudes für ein festes Lastbild. Ein Faktor von 2 bedeutet, dass die ideale elastische Verzweigung des diskreten Modells bei gemeinsamer Verdopplung aller Einwirkungen dieses Falls eintritt. Das Ergebnis sagt nichts über eine zulässige Laststeigerung oder das Erreichen der Traglast aus.

## Arbeiten im Modell

1. Im Gebäudemodell Lager, Federn, Stabquerschnitte, Gelenke, Versatzarme, Schalen, Lasten und Kombinationen festlegen und den **linearen Gebäudelauf** durchführen.
2. Unter **Kritischer Lastfaktor** eine Verzweigungsanalyse einrichten. Einen berechneten Fall oder eine Kombination auswählen. Die Auswahl skaliert alle zugehörigen Kräfte gemeinsam. Für jede weitere maßgebende Kombination ist eine eigene Rechnung nötig.
3. Je Richtung eine bis acht Formen anfordern. Pro Biegeebene sind null bis sechs zusätzliche innere Formen möglich. Die Voreinstellung verwendet vier. Null lässt nur das kubische Stabfeld und die tatsächlichen Gelenke zu. Bei beidseitig festgehaltenen Knoten und Drehungen reicht ein einzelnes kubisches Feld für das Ausbiegen zwischen den Knoten nicht aus.
4. **Eigenformen berechnen** starten. Den ersten positiven Faktor und seine unabhängige Kontrolle prüfen. Negative Faktoren beziehen sich auf die Umkehr sämtlicher Einwirkungen. Sie werden bei der Ermittlung des positiven Faktors getrennt gehalten.
5. Die Form im Modell drehen oder eine Orthogonalansicht wählen. Die Darstellung lässt sich vergrößern und im Vorzeichen umkehren. Ein Klick auf einen Knoten zeigt seine Koordinaten und die normierten Werte. Die Prozentangabe skaliert nur die Darstellung relativ zur räumlichen Modelldiagonale.
6. Unter **Kräfte des Bezugsfalls** die verwendeten Schnittgrößen prüfen. Die Stab- und Schalenelemente folgen der Nummerierung im FEM-Netz ab 0. Die modalen Arbeitsanteile helfen bei der Zuordnung zu Stäben, Schalen oder Versatzarmen. Stabilisierende Anteile können negativ sein.
7. Ansatz und Netz verfeinern und Form sowie Lastfaktor vergleichen. Bei Mehrfachwerten kann sich die Basis des Eigenraums drehen. Für die Beurteilung die zusammengehörigen Formen betrachten. Eine lokale Form kann vor dem globalen Ausweichen auftreten.
8. Erst nach dieser Kontrolle bei Bedarf den elastischen EC3-Vergleich aktivieren. Ausgabe, Geltung, Fundstelle und Netzprüfung dokumentieren. Jede Änderung des Modellstands oder der Eingaben macht die Bestätigung ungültig.

## Rechenweg

### Statischer Bezugszustand

Die Berechnung verwendet dieselbe Steifigkeitsassemblierung, Gleichungsnummerierung, Freigabekondensation, Lagerung, Federn, starren Bindungen und Reduktion der Bohrrotationen wie der FEM-Lauf. Vor dem Aufbau von G prüft sie Gleichgewicht, Knotenbindungen, Endnormalkräfte und Membrankräfte erneut. Lasten und Schnittgrößen anderer Kombinationen fließen nicht in das Lastbild ein.

Das Problem lautet **K φ = α G φ** mit der elastischen Steifigkeit K und der negativen geometrischen Steifigkeit G. Zug ist positiv. Die Gewichtung bleibt vorzeichenbehaftet.

- **Stäbe.** In beiden lokalen Ebenen wird die negative Normalkraft mit den Produkten der Neigungsansätze integriert. Die Normalkraft verläuft linear zwischen −Fₓ,A und Fₓ,B. Das entspricht den konstanten Linienlasten jedes geraden FEM-Elements. An Gelenken bleibt die statisch kondensierte elastische Matrix des Solvers erhalten. Die unabhängigen Abweichungen der freigegebenen Neigungen ergänzen den symmetrischen Block aus 4 EI/L auf der Diagonalen und 2 EI/L als Kopplung. Damit bleiben auch bei zwei Gelenken die inneren Ausweichformen erhalten.
- **Innere Biegung.** Die Krümmungen der zusätzlichen Formen sind verschobene Legendre-Polynome ab Grad 2. Zweimaliges Integrieren ab 0 ergibt Formen mit verschwindenden Randwerten und Randneigungen. Ihr elastischer Block ist diagonal und orthogonal zum kubischen Feld. Für p Zusatzformen wird die geometrische Steifigkeit mit p + 3 Gaußpunkten integriert. Das erfasst alle Produkte der Neigungen mit linear veränderlicher Normalkraft.
- **Schalen.** Die Normalverschiebung liefert den Beitrag −∫ ∇wᵀ N ∇w dA mit dem vollständigen symmetrischen Membrantensor aus Nx, Ny und Nxy. Das Dreieck verwendet den konstanten Membranzustand. Im Rechteck werden die Membrankräfte aus dem tatsächlichen Verschiebungsfeld an allen vier Integrationspunkten bestimmt. Die Kontrolle am Zentrum erfolgt unabhängig davon mit der FEM-Ausgabe.
- **Versatzarme.** Zusätzlich zur starren linearen Abbildung geht die zweite Variation der Exzentrizität ein. Für den Vektor r vom Bezug zum Ende, die Kraft F des Arms am Ende und die Drehung ω am Bezug ergibt sich der Beitrag (F·r)|ω|² − (F·ω)(r·ω). Das Vorzeichen folgt aus der virtuellen Arbeit am Armende.

### Lösung und Kontrolle

Der Profilspeicher der FEM liefert K = L Lᵀ. Das symmetrische Problem A q = μ q mit A = L⁻¹ G L⁻ᵀ, μ = 1/α und φ = L⁻ᵀ q vermeidet eine Inversion der oft singulären geometrischen Matrix. Kleine Probleme bis 104 Gleichungen werden vollständig diagonalisiert. Größere verwenden einen Block-Krylov-Raum mit doppelter Orthogonalisierung und Neustarts an beiden Spektralrändern. Das projizierte Problem wird durch symmetrische Jacobi-Rotationen gelöst. Unauflösbare Eigenwerte unterhalb der relativen Schranke von 10⁻¹² und Formen mit relativem Residuum über 10⁻⁷ werden ausgelassen.

Unabhängig von der Eigenwertiteration prüft eine zweite Faktorisierung **K − β G** mit β = 0,99999 α. Die inneren Freiheitsgrade werden dabei vor den Knotengleichungen eliminiert. Ist die Matrix positiv definit, ergibt sich zusammen mit dem Rayleigh-Quotienten eine numerische Eingrenzung des ersten Betrags zwischen |β| und |α| pro Lastrichtung. Bei misslungener Kontrolle bleiben der kritische Faktor und die normative Einordnung offen. Die Eingrenzung betrifft das diskrete System. Höhere Formen des Teilraumverfahrens können Lücken enthalten.

Die normierte Form erreicht den Verschiebungsbetrag 1 am größten Wert aller Knoten und 33 äquidistanter Stationen je Stab. Die größte Komponente an dieser Stelle wird positiv orientiert. Drehungen und Neigungen sind auf dieselbe Länge bezogen. Die Eigenform beschreibt eine Richtung mit freier Amplitude.

### Modellgrenzen und offene Prüfung

Mechanismen, unzureichende Cholesky-Pivots, Widersprüche zwischen Lauf und Netz, Kontakt, einseitige Stäbe und nichtlineare Ausgangszustände sperren die Analyse. Eine fehlende destabilisierende Last, ein Nullmodus der geometrischen Matrix oder ausbleibende Konvergenz ergeben keine fiktive Zahl für den kritischen Faktor. Ein kleiner relativer Pivot unter 10⁻⁷ sperrt den EC3-Vergleich. Die Matrixgrenze des FEM-Solvers und die zusätzliche Speichergrenze des Suchraums bleiben wirksam.

Das Verfahren gilt für ein ideales elastisches System mit konservativen, richtungsfesten Lasten. Es erfasst Stabbiegung aus Normalkraft und Schalenbeulen aus Membrankräften. Wölbkrafttorsion, Biegedrillknicken aus Biegemomenten, Folgelasten, Imperfektionen, plastische Umlagerungen, Rissbildung sowie nichtlineare Traglastpfade sind gesondert zu behandeln. Die Anwendung auf gemischte Konstruktionen verlangt eine projektspezifische Beurteilung der Steifigkeiten und Nachweisregeln.

## EC3-Vergleich für Deutschland und Österreich

Der optionale Vergleich verwendet allein die elastische Regel der ersten Generation nach [EN 1993-1-1, Abschnitt 5.2.1(3), Gleichung (5.1)](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf). Der vorgeschlagene Wert 10 ist die europäische Grundregel für die elastische Berechnung. Die plastische Berechnung mit ihren abweichenden Anforderungen ist ausgeschlossen.

- **Deutschland.** Die Eingabe ordnet das Projekt DIN EN 1993-1-1:2010-12 mit A1:2014-07 und einem der Anhänge von 2015, 2018 oder 2022 zu. [A1 und Nationaler Anhang im amtlichen Anlagenband](https://www.niedersachsen.de/download/140005/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_2.pdf) und [DIN Media zur Ausgabe von 2022](https://www.dinmedia.de/en/standard/din-en-1993-1-1-na/356983440) dokumentieren die Ausgaben. Die Geltung und die im Projekt eingeführten Regeln sind zu belegen.
- **Österreich.** Die Eingabe führt [ÖNORM EN 1993-1-1:2014-10-15](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-1-2014-10-15~p2092770) mit [ÖNORM B 1993-1-1:2017-11-01](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-1-2017-11-01~p2342334). Die öffentlichen Katalogdaten belegen die Ausgaben. Der nationale Volltext und der für das Bundesland geltende Stand müssen projektseitig geprüft werden.
- **Ausgabengrenze.** [DIN EN 1993-1-1/NA:2026-04](https://www.dinmedia.de/de/norm/din-en-1993-1-1-na/399086476) und [ÖNORM EN 1993-1-1:2026-08-15](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-1-2026-08-15~p5041206) gehören nicht zum implementierten Normvergleich. Die physikalische Analyse ist von der Auswahl einer Normausgabe unabhängig.

Die Einordnung benötigt eine echte STR-Kombination aus dem bestätigten Einwirkungsmodell. Land, Generation, Regelstand, Leiteinwirkung und Faktoren müssen übereinstimmen. Synthetische Prüfstände und freie Fälle erlauben nur die physikalische Analyse. Ein strengerer projektspezifischer Grenzwert ist möglich. Der Vergleich bleibt offen, wenn die Fundstelle fehlt, die erste Verzweigung ungesichert ist oder der Grenzwert innerhalb des numerischen Intervalls liegt.

Der JSON-Bericht `kionov.elastic-buckling/1` enthält Bezugsfall, Eingaben, Schnittgrößen, Moden, Residuen, Kontrollwerte und Modellgrenzen. Nur der unabhängig kontrollierte positive Faktor wird als `alphaCr` geführt. Die Zuordnung von Knoten und Elementen folgt dem gemeinsam exportierten FEM-Netz. Die fachliche Prüfung bleibt offen und `designApproved` bleibt falsch.

## Rechnerische Grundlagen

Die unabhängigen Euler- und Plattenvergleiche stützen sich auf die MIT-Vorlesungen über [Stabknicken](https://ocw.mit.edu/courses/2-080j-structural-mechanics-fall-2013/68c42799d8ec61fe7933cc5f7f74f8c1_MIT2_080JF13_Lecture10.pdf) und [Plattenbeulen](https://ocw.mit.edu/courses/2-080j-structural-mechanics-fall-2013/345c462fe40421ea0f795bd35d2e4af1_MIT2_080JF13_Lecture11.pdf). Die mathematischen Grundlagen der Anreicherung und Integration sind im NIST-Handbuch zu [Orthogonalität](https://dlmf.nist.gov/18.3), [Rekursion](https://dlmf.nist.gov/18.9) und [Gauß-Quadratur](https://dlmf.nist.gov/3.5) beschrieben. Die zweite Variation der Versatzarme folgt aus der Entwicklung der starren Rotation um den Bezugspunkt. Zur geometrischen Steifigkeit starrer Bindungen siehe [Yang und Mitautoren](https://www.sciencedirect.com/science/article/pii/S0045782506002945).

## Unabhängige Vergleichsrechnungen

Die vier gezielten Prüfgruppen in `src/knicklast/tests.rs` prüfen das gesamte Eigenproblem einschließlich der FEM-Schnittstelle.

- **Eulerfälle.** Für einen quadratischen Stab mit 200 mm Seitenlänge, E = 210 GPa, L = 4 m und P = 2 000 kN ergibt sich mit Gelenken an beiden Enden rechnerisch α = π² EI/(P L²) = 8,635904. Beide Biegerichtungen haben denselben Faktor. Getestet werden auch die feste Einspannung an beiden Enden, reine Zuglast, verschwindende Normalkraft, ein linearer Vorzeichenwechsel im Stab und ein Mechanismus bei freier Torsion.
- **Verschieblicher Rahmen.** Zwei Stützen derselben Abmessungen mit festen Füßen tragen je P. Ein biegesteifer Riegel der Länge d = 3 m verbindet die Köpfe. Die symmetrische Verschiebungsform liefert mit k = 6 EI/d und ρ = k L / [EI (1 + 4 k L/(EA d²))] die Gleichung u cos u + ρ sin u = 0. Die erste maßgebende Wurzel u = 2,801103 ergibt α = 6,865407. Die unabhängige Vergleichslösung berücksichtigt auch die entgegengesetzten Längenänderungen der Stützen.
- **Exzentrische Krafteinleitung.** Eine Kragstütze mit einem starren, axial um 1 m verlängerten Kopf erhält die Druckkraft am Armende. Die eigenständige Gleichung cos u − (1 m/L) u sin u = 0 liefert α = 1,399293.
- **Quadratplatte.** Die allseitig gelenkig gelagerte, einachsig gedrückte Platte mit 4 m Kantenlänge, 40 mm Dicke, E = 210 GPa, ν = 0,3 und Nx = −200 kN/m hat im klassischen dünnen Plattenmodell den Referenzfaktor 4 π² D / (L² |Nx|) = 15,184007. D ist die Plattenbiegesteifigkeit. Die Schalen des FEM-Laufs berücksichtigen zusätzlich Schubverformungen.

| Schalennetz | Faktor bei 10 × 10 Feldern | Faktor bei 18 × 18 Feldern | Abweichung im feinen Netz |
|---|---:|---:|---:|
| Ein Rechteck pro Feld | 15,372048 | 15,214110 | +0,20 % |
| Zwei Dreiecke pro Feld | 17,240532 | 15,441529 | +1,70 % |

Beim groben Dreiecksnetz beträgt die Abweichung noch +13,54 %. Das Beispiel zeigt, weshalb eine kleine Eigenwertabweichung des Lösers keine Konvergenzkontrolle des Modells ersetzt.

**Projektbeispiele.** Die DE- und AT-Prüfstände verwenden je ein IPE 300 mit vier Stabelementen. Die deutsche Variante ist eine Gelenkstütze, die österreichische eine Kragstütze. Beide prüfen den Lastfaktor aus der wirksamen schwachen Achse und der tatsächlichen STR-Kombination. Die synthetische Kennzeichnung bleibt in den gespeicherten Beispielen erhalten. Der optionale Prüfexport über `STRUCT_KNICKLAST_ORDNER` legt `Knicklast-DE.json` und `Knicklast-AT.json` nur in einem vorhandenen absoluten Zielordner und ohne Überschreiben an.
