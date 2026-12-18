# Stahlanschlüsse

STRUCT wertet die lokalen Schnittgrößen an einem gewählten Stabende aus und überträgt sie auf Schrauben, Bleche und Kehlnähte. Für eine geschraubte Stirnplatte kann der gesamte Weg vom Profil über die Nähte und das erste Blech bis zur Schraubengruppe und zum Gegenblech untersucht werden. Die Zeichnung zeigt das Lochbild, die Blechränder, Nahtwurzeln und die Scherkraftrichtung je Schraube. Ein Klick öffnet die Einzelwerte.

## Anwendungsbereich

Die Berechnung umfasst Komponenten von Anschlüssen unter vorwiegend ruhender Beanspruchung nach der ersten Eurocode-Generation. Einschließlich der angrenzenden Platten ist ein Nachweis des gesamten Knotens gesondert zu führen. Das Modell erzeugt keine Anschlussfedern und verändert keine Gelenke im Gesamtmodell. Die Vereinbarkeit der tatsächlichen Steifigkeit, Duktilität und Rotation mit dem verwendeten Tragwerksmodell ist zu dokumentieren.

Die Eingabe ist auf gerade tragende Stäbe mit einem hinterlegten Stahlprofil, Baustähle S235, S275, S355 und S460 sowie Blech- und Profilteildicken von 3 bis 40 mm begrenzt. Es werden unversetzte rechteckige Schraubenraster, normale Rundlöcher ohne Senkung und geradlinige, gleichschenklige Kehlnähte an rechtwinkligen Stößen unterstützt. Für einen Anschluss werden bis zu 16 Spalten, 16 Reihen und 64 Nahtlinien ausgewertet.

Nicht eingeschlossen sind Ermüdung, Erdbeben, Brand, dynamische Stoßlasten, die Klassifizierung einer vollständigen Momenten-Rotations-Kennlinie, die Bemessung kompletter Hohlprofilknoten, Anker im Beton, reibschlüssige Hybridverbindungen mit gemeinsamer Kraftaufteilung auf Nähte und Schrauben, Langlöcher, Passschrauben, Injektionsschrauben, Niete, Rundnähte und Stumpfnähte. Bei einem erforderlichen weitergehenden Verfahren darf die Komponentenauswertung keine Freigabe ersetzen.

## Normen und Quellen

| Geltungsbereich | Stand und Anwendung |
|---|---|
| Europäisches Grundverfahren | [DIN EN 1993-1-8:2010-12 im Niedersächsischen Ministerialblatt](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=27) mit den Abschnitten 2, 3, 4 und 6. Für Brutto- und Nettoquerschnitte gilt [EN 1993-1-1, 6.2.3](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf#page=55). |
| Deutschland mit Referenzanhang 2010 | [DIN EN 1993-1-8/NA:2010-12](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=157), insbesondere 2.2, 3.1.1, 3.4.2, 4.5.2 und 4.5.3.2. Für Querschnitte ist DIN EN 1993-1-1/NA:2015-08, 6.1(1) im Hochbau hinterlegt. Dieser ältere Stand erfordert eine ausdrückliche Geltungsprüfung. |
| Deutschland mit Anhang 2020 | [DIN EN 1993-1-8/NA:2020-11](https://www.dinmedia.de/de/norm/din-en-1993-1-8-na/325675793) änderte wesentliche nationale Festlegungen einschließlich 2.2 und der Regeln für Mindestnahtdicken. Die projektspezifisch zulässigen Parameter und Verfahren werden mit Fundstelle erfasst. |
| Österreich | [ÖNORM EN 1993-1-8:2012-03-01](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-8-2012-03-01~p1924763) mit [ÖNORM B 1993-1-8:2015-11-01](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-8-2015-11-01~p2166052). Nationale Werte und Regeln mit Abschnitt und Anwendbarkeit eingeben. |

Der deutsche Referenzstand mit Anhang 2010 legt γM2 der Verbindung auf 1,25, γM3 auf 1,25 und γM3,ser auf 1,1 fest. Für die angesetzten Querschnittsnachweise werden γM0 = 1 und γM2 = 1,25 verwendet. Bei den nationalen Ausgaben Deutschland 2020 und Österreich 2015 sind die Ausgabebezeichnungen öffentlich belegt. Ihre nationalen Detailwerte sind nicht aus einem verifizierten vollständigen Anhang hinterlegt. Die Eingabe muss die anzuwendenden Beiwerte, die Werkstoffzuordnung und gegebenenfalls das nationale Mindestmaß der Schweißnaht und den Korrelationsbeiwert belegen. Im Versuchsentwurf verwendete Prüfwerte haben keine Projektgeltung. Neuere Normgenerationen werden nicht mit diesem Verfahren kombiniert.

## Von der Stabachse zum Anschluss

1. Im Gesamtmodell die reale Achse, das Stahlprofil, den Werkstoff und die Schnittgrößen erzeugenden Lastkombinationen erfassen. Der Anschluss übernimmt die Steifigkeit und Profilgeometrie des ausgewählten Stabs.
2. Unter Stahlanschlüsse den Stab wählen und eine eindeutige Anschlusskennung anlegen. Land, Bundesland, geltende Normausgabe, Bemessungsgrundlage und Quellen der Material- und Verbindungsdaten eingeben.
3. Das Stabende A oder B und die Ebene der Verbindung festlegen. Bei der Stirnplatte liegt die Verbindung in der lokalen yz-Ebene. Die Zeichnung zeigt das rechtshändige Koordinatensystem u, v, w. Positives w zeigt zum angeschlossenen Stab.
4. Den Hebelarm vom Anschlussursprung zum FEM-Stabende in mm eingeben. Bei Schrauben liegt der Ursprung im Schwerpunkt des Lochbilds in der Scherfuge, bei einer reinen Schweißverbindung in der Nahtebene. Die Mitte jedes Blechs ist relativ zum Ursprung definiert. Bei der kombinierten Stirnplatte liegt die Nahtgruppe auf der Stabseite im Abstand der ersten Blechdicke.
5. Platten, Schraubengarnituren, Gewindelage, Montagekreise, gegebenenfalls kontrollierte Vorspannung, Gleitflächen, Zugkomponenten und Nahtlinien eingeben. Konstruktive Voraussetzungen mit Belegen bestätigen.
6. Den Modellstand bestätigen und den maßgebenden Fall oder eine andere Kombination in der Auswertung wählen.

Die Eingangswerte am positiven x-Schnittufer sind N, Vy, Vz in kN und Mt, My, Mz in kNm. Für die Wirkung des Stabs auf das Gegenstück bleibt das Vorzeichen am Anfang A erhalten. Am Ende B kehren alle sechs Vorzeichen um. Nach der Drehung in die Anschlussachsen addiert STRUCT das Moment aus dem Kreuzprodukt des Hebelarms mit der Kraft. Die Kräfte bleiben zu jedem Zeitpunkt derselben Kombination zugeordnet.

Die Übernahme verwendet alle klassifizierten ULS_STR-Sätze des linearen Rechenlaufs. Für Kategorie B kommen SLS_CHAR-Sätze hinzu. Bei manueller Übernahme werden die bereits kombinierten, gleichzeitigen Schnittgrößen am ursprünglichen Stabende eingegeben. Die Vollständigkeit des manuellen Satzes bleibt als Prüfpunkt sichtbar. Mehrere Einträge an einem Stabende erhalten jeweils die volle Wirkung.

## Schraubengruppen und Bleche

- Die elastische Verteilung verwendet gleich steife Punkte. Die direkte Scherung verteilt sich gleichmäßig. Das Torsionsmoment erzeugt eine tangentiale Komponente proportional zum Radius. Die Normalwirkung ergibt sich aus der Normalkraft und der linearen Druck- und Zugverteilung infolge beider Biegemomente. Fehlt für ein Moment der erforderliche Hebelarm, wird die Rechnung gesperrt.
- Einschnittige Verbindungen können Zug und Scherung übertragen. Die zweischnittige Variante setzt zwei gleiche Außenlaschen und mittige Krafteinleitung in der Ebene voraus. Je Außenlasche wird die Hälfte der Scherkraft angesetzt.
- Die Eingabe der Schrauben umfasst die Klassen 4.6, 5.6, 8.8 und 10.9. Für kontrollierte Vorspannung sind 8.8 oder 10.9 vorgesehen. Die Schaftfläche folgt aus dem Durchmesser, die Spannungsfläche aus der dokumentierten Garnitur. Das Lochspiel ist für die Ausführung nach EN 1090-2 zu prüfen. Die Eingabe lässt für M12 und M14 höchstens 1 mm, für M16 bis M24 höchstens 2 mm und darüber höchstens 3 mm zu. Zum Hintergrund siehe [JRC-Workshop zur Ausführung](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2022-06/06_Eurocodes_Steel_Workshop_WALD.pdf#page=13).
- Randabstände und Teilungen folgen Tabelle 3.3. Für Druck oder Bewitterung prüft die Software zusätzlich die maximalen Teilungen. Druckbeanspruchte Bleche erfordern einen gesonderten Nachweis gegen Beulen.
- Abscheren, Lochleibung, Schraubenzug, Durchstanzen und die Interaktion folgen Tabelle 3.4. Futterbleche und lange Anschlüsse reduzieren die Schertragfähigkeit nach 3.6.1 und 3.8. Bei einem Torsionsmoment verwendet die Bemessung konservativ die Rasterdiagonale für die Anschlusslänge.
- Die Lochleibung wird für beide Platten und beide Randrichtungen berechnet. Die Einzelkomponenten werden konservativ linear zusammengezählt. Für die Gruppentragfähigkeit gilt zusätzlich die Untergrenze nach 3.7 mit dem kleinsten maßgebenden Widerstand.
- Gleiten wird bei Kategorie B im Gebrauchszustand und bei Kategorie C im Tragfähigkeitszustand geprüft. Der Ansatz berücksichtigt die kontrollierte Vorspannung, Zahl der Reibflächen, Reibungszahl und den Einfluss der gleichzeitigen Schraubenzugkraft nach 3.9.2.
- Für jeden der beiden Blechschnitte werden Brutto- und Nettoflächen und die Widerstände nach EN 1993-1-1, 6.2.3 ausgegeben. Der Ansatz nutzt die Summe der Kraftbeträge je Richtung ohne günstige Aufhebung durch Gegenkräfte. Bei Kategorie C wird der plastische Widerstand des Nettoquerschnitts angesetzt.
- Für Blockversagen nach 3.10.2 untersucht das Modell rechteckige Ausbruchpfade zu beiden Enden jeder Plattenachse. Untersucht werden Teilgruppen mit zwei Scherflächen und Pfade zur seitlichen Kante mit einer Scherfläche. Eine exzentrische Gruppe erhält den reduzierten Zuganteil. Sonderrisslinien und die Wechselwirkung mit lokaler Plattenbiegung bleiben separat zu beurteilen.

## Zug, Abstützung und Kontakt

Die elastische äußere Zugkraft und die zusätzliche Abstützkraft Q werden getrennt ausgegeben. Für den Schraubennachweis muss ein belegter Faktor für die gesamte Schraubenzugkraft einschließlich Q vorliegen. Die Ermittlung von Q aus der tatsächlichen Steifigkeit der Platten ist eine Projekteingabe. Druck über Kontakt benötigt einen belegten Widerstand je zugeordneter Kontaktzone.

Bei zwei Schrauben je Reihe ermittelt das Verfahren für jede Einzelreihe und jede Gruppe direkt benachbarter Reihen die Biegetragfähigkeit beider Platten nach [6.2.4 und Tabelle 6.2](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=80). Für nicht ausgesteifte Stützenflansche werden die wirksamen Längen nach [Tabelle 6.4](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=92) berechnet. Für andere zulässige Bauteile können m, emin und die beiden Summen wirksamer Längen je Teilgruppe mit Nachweis vorgegeben werden.

Die Dehnlänge Lb umfasst die Klemmlänge einschließlich Unterlegscheiben sowie die halbe Summe von Kopf- und Mutternhöhe. Der Vergleich mit Lb* bestimmt die möglichen Versagensformen. Die Rechnung verwendet Verfahren 1 ohne Verstärkungsblech. Den Widerstand der Grundkomponente vergleicht sie mit der äußeren Zugkraft. Die Abstützkraft wird nur im Schraubennachweis hinzugerechnet. Eine extern bearbeitete Grundkomponente erscheint in der Auswertung als offener Punkt.

## Kehlnahtgruppen

Der Profilvorschlag nutzt die geraden Kanten des tatsächlichen Stabquerschnitts. Bei I-Profilen werden Steg und Gurte einschließlich der durch Radien verkürzten geraden Kanten getrennt erfasst. In der yz-Ebene werden Nahtlage, Teilblechdicke und Nahtseite mit der Profilkante abgeglichen. Der freie Platz für die Schenkel und die Montage wird separat berücksichtigt.

Die wirksame Länge enthält nach 4.5.1 an beiden Enden jeweils einen Abzug der wirksamen Nahtdicke, sofern die volle Ausbildung der Enden nicht bestätigt ist. Die Mindestlänge beträgt max(30 mm, 6a). Die Nahtdicke muss mindestens 3 mm und das national erforderliche Mindestmaß erreichen. Bei langen Überlappungen wird 4.11 berücksichtigt.

Die Verteilung nutzt die analytischen Linienintegrale der wirksamen Nahtflächen. Schwerpunkt, Flächenträgheitsmomente, Deviationsmoment und polares Moment bestimmen die Spannungen aus den sechs gleichzeitigen Kraft- und Momentenkomponenten. Die Spannungen sind entlang jedes wirksamen Abschnitts linear. Daher genügen die Endpunkte für die Maxima der konvexen Vergleichsgrößen. Ergebnis und Bericht enthalten das richtungsbezogene sowie das vereinfachte Verfahren nach 4.5.3. Maßgebend ist das ausgewählte Verfahren. Bei der Normalspannung verwendet die Rechnung konservativ den Betrag.

## Bericht

Das Berichtsfeld für Stahlanschlüsse verwendet das Schema «kionov.steel-joint-design/1». Jeder Eintrag enthält Anschlusskennung, Stabkennung, Eingaben, Berechnungsstand, fallbezogene Werte und offene Punkte oder den konkreten Sperrgrund. Der Bericht erteilt keine Bemessungsfreigabe. Bestätigungen sind an Modelllauf, Anschlusskennung und Eingaben gebunden.

## Rechenkontrolle

Der synthetische Vergleichsfall für Deutschland und Österreich verwendet einen Einfeldträger mit 6 m Spannweite, IPE 300 und 10 kN/m Gleichlast. Bei γG = 1,35 ergeben sich 40,5 kN je Ende und 6,75 kN je Schraube eines zentrisch beanspruchten Rasters mit sechs Schrauben. Die lokale v-Achse wechselt zwischen den beiden Enden ihr Vorzeichen. Der Abstand von 12 mm zur Nahtgruppe ergibt zusätzlich 0,486 kNm.

Bei sechs Schrauben M20 der Klasse 8.8, Gewinde in der Scherfuge, As = 245 mm² und 310 mm Anschlusslänge ergibt sich mit βLf = 0,9975 ein Scherwiderstand von 93,8448 kN je Schraube. Für Kategorie B mit μ = 0,4 und γM3,ser = 1,1 stehen im charakteristischen Gebrauchszustand 5,0 kN je Schraube einem Gleitwiderstand von 49,891 kN gegenüber.

Weitere Vergleichsfälle kontrollieren das Gleichgewicht aller drei Kräfte und Momente, die sechs möglichen benachbarten Gruppen aus drei Zugreihen je Blech und zwei parallele Kehlnähte unter zentrischer und exzentrischer Last. Die Ergebnisse sind für die Softwareprüfung bestimmt.
