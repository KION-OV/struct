# Holzanschlüsse am Stabende

Die Ansicht **Holzanschlüsse** bemisst eine ebene Stiftgruppe an einem geraden Rechteckstab aus Nadelholz. Sie zeigt für jede STR-Kombination aus dem Gebäudemodell, welche Kraft auf welchen Stift wirkt, an welchem Rand der Abstand knapp wird und welcher Tragmechanismus den Widerstand bestimmt. Die Anschlussrechnung ändert die Steifigkeit und Lagerung des Gebäudemodells nicht. Sie erteilt keine Freigabe.

## Eingabe und Kontrolle

1. Einen tragenden Stab auswählen und dem Anschluss einen eindeutigen Namen geben. A und B bezeichnen Anfang und Ende der Stabachse. Das Holz kann über den Achspunkt hinausragen. Der Überstand ist der Abstand zwischen dem Hirnholz und dem zugeordneten FEM-Knoten.
2. In der lokalen xz-Ebene ist v die positive z-Achse, in der xy-Ebene die positive y-Achse. Die u-Achse zeigt vom gewählten Hirnholz in das Bauteil. Am Ende B kehrt sie ihre Richtung gegenüber der Stabachse um. Die positive Stiftachse w folgt aus u × v. Bei Schrauben liegt der Kopf auf der positiven Seite.
3. Land, Bundesland und für das Projekt gültige Ausgabe bestätigen. Sobald eine Einwirkungsgrundlage vorliegt, müssen Land, Region und Normengeneration übereinstimmen. Kennwerte von C24 oder GL24h lassen sich übernehmen. Nutzungsklasse, Festigkeitsklasse und Herstellerbelege sind für jede Holzseite zu prüfen.
4. Holzlaschen mit Dicke, Faserrichtung, Lastweiterleitung und vier Randabständen ergänzen. Die Randabstände beziehen sich auf die äußersten Stiftachsen in den lokalen Koordinaten der Lasche. Bei einem Mittelblech wird die tatsächliche Schlitzbreite von der Stabdicke abgezogen.
5. Produkt und Durchmesser, Bohrungen, gegebenenfalls Scheiben, Gewinde, Kopfdaten und Widerstände eintragen. Reihen über ihre erste Stiftachse (u, v), Stiftzahl und Längsteilung anordnen. Ein eigener Anfang je Reihe ermöglicht einen Versatz. Bis zu 64 Eingabereihen und 256 Stifte je Gruppe sind möglich.
6. Bei automatischer Übernahme unter **Lasten** die Grundlasten zuordnen. G ist ständig. Bei Q sind Einwirkungsdauer und Fundstelle erforderlich. Die kürzeste tatsächlich enthaltene Einwirkungsdauer entscheidet pro Kombination. Bei manueller Eingabe gehören Fu, Fv, Mw und gegebenenfalls Schraubenzug zu einem gleichzeitigen, bereits gewichteten STR-Satz am Gruppenschwerpunkt.
7. Lastpfad und Montage dokumentieren. Jede Holzseite braucht Angaben zu den Schnittquerkräften neben der Gruppe und zu benachbarten Anschlüssen. Bei größeren Querkräften als der übertragenen Komponente ist je Holzteil der größere Betrag einzugeben. Ein leerer Nachbarabstand setzt eine isolierte Gruppe voraus.
8. Anschlussdaten für den Systemstand bestätigen. Eine Änderung am System oder am Anschluss macht die Bestätigung ungültig. Im Reiter mit den Rechenwerten einen Fall auswählen und in der Zeichnung einen Stift anklicken. Die Ansicht zeigt die maßgebenden Abstände, Reihen, Einzelmodi und Kraftkomponenten.

Mehrere Anschlüsse desselben Stabendes sind als getrennte Varianten möglich. Jeder automatische Nachweis verwendet die vollständigen Endkräfte. Für einen Lastabtrag über mehrere Gruppen muss die Verteilung mit ihrer Steifigkeit und Exzentrizität begründet werden. Die zugehörigen Kräfte lassen sich als getrennte manuelle Sätze eingeben.

## Rechenweg

### Endkräfte und Stiftgruppe

Der lineare FEM-Lauf liefert N, Vy, Vz, Mt, My und Mz aus **demselben** Schnitt und **derselben** Kombination. Am Anfang wird die Gegenkraft des positiven Schnittufers verwendet, am Ende die Kraft des positiven Schnittufers. Nach der Transformation in u, v, w folgt mit dem Vektor vom Schwerpunkt zum Achspunkt das Gruppenmoment

`Mw,S = Mw,Achse + Δu · Fv − Δv · Fu`.

Für eine starre, gleich steife Gruppe mit n Verbindungsmitteln gilt im Schwerpunkt

`J = Σ(Δuᵢ² + Δvᵢ²)`

`Fuᵢ = Fu/n − Mw,S · Δvᵢ/J`

`Fvᵢ = Fv/n + Mw,S · Δuᵢ/J`.

Die Berechnung nutzt kN und mm und rechnet kNm in kNmm um. Eine unabhängige Summenkontrolle vergleicht beide Kraftresultierenden und das Moment. Auf die Lasche wirkt die Gegenkraft in deren eigener Faserrichtung. Eine einzelne Stiftachse kann kein Moment aufnehmen. Verbleibende Momente um u oder v, Druck in Stiftachse und nicht abgedeckte Zuganteile sperren den betreffenden Satz. Für reine Zug-Druck-Wechsel langer oder mittlerer Dauer werden die beiden Gegenrichtungen nach 8.1.5 zusätzlich mit dem halben Gegenwert untersucht. Wechsel mit Momenten oder Querkräften bedürfen einer eigenen Beurteilung.

### Tragfähigkeit je Stift und Scherfuge

| Aufbau | EC5 | Bemessungsmodell |
|---|---|---|
| Eine Holzlasche | 8.6 a bis f | Lasche als Teil 1, Hauptholz als Teil 2 |
| Zwei gleiche Holzlaschen | 8.7 g, h, j, k | Symmetrischer Aufbau mit Hauptholz in der Mitte |
| Ein äußeres Stahlblech | 8.9 und 8.10 | Dünnes und dickes Blech |
| Eingeschlitztes Mittelblech | 8.11 | Zwei gleiche Holzseiten mit abgezogener Schlitzbreite |
| Zwei äußere Stahlbleche | 8.12 und 8.13 | Zwei gleich dicke Bleche am Hauptholz |

Jeder Johansen-Modus wird separat ermittelt. Zwischen 0,5 d und d Blechdicke wird zwischen den Minima der beiden Blechklassen interpoliert. Für den Dickblechanteil muss das Lochspiel kleiner als 0,1 d sein. Die Holz-Lochleibungsfestigkeit hängt von der charakteristischen Rohdichte, dem wirksamen Durchmesser und dem tatsächlichen Kraft-Faser-Winkel ab. Für Bolzen, Passbolzen und Stabdübel folgt das Fließmoment aus 8.30. Schrauben benötigen den passenden Produktwert.

Die Seilwirkung ist optional. Sie beträgt höchstens ein Viertel des charakteristischen axialen Widerstands und ist auf 25 % des Johansen-Anteils für Bolzen und 100 % für Schrauben begrenzt. Bei Stabdübeln und Passbolzen bleibt der Zuschlag in diesem Verfahren null. Bolzenzug, wirksame Scheibenringfläche und bei Stahlblechen die wirksame Auflagerfläche begrenzen die Verankerung. Ein äußerer Schraubenzug schließt einen zusätzlichen Ansatz der Seilwirkung im selben Lastsatz aus.

Für vorgebohrte Schrauben nach EN 14592 umfasst der Rechenweg einschnittige Gruppen mit mindestens zwei Schrauben, d von 6 bis 12 mm, Kerndurchmesser von 0,60 d bis 0,75 d und mindestens 6 d wirksamer Gewindeeinbindung. Der wirksame Durchmesser folgt aus dem glatten Schaft und dessen Einbindung oder aus dem 1,1-fachen Kerndurchmesser. Für die Abstände und die wirksame Anzahl zählt der Außendurchmesser. Ausziehen, Schaftzug, Kopfdurchziehen oder Kopfabriss und die wirksame Zahl n^0,9 begrenzen den axialen Widerstand. Bei gleichzeitiger Scherung und Zug wird die Summe der quadrierten Ausnutzungen nach 8.28 geprüft. Axiales Blockscheren einer Stahlblech-Schraubengruppe verlangt einen gesonderten Bemessungswiderstand mit Beleg.

### Abstände, Querriss und Nettoquerschnitt

Die Reihen werden nach Projektion auf die jeweilige Holzseite neu gebildet. Je Stift entscheiden Kraftrichtung, Durchmesser und Verbindungsmittel über belastete und unbelastete Ränder nach Tabellen 8.2, 8.4, 8.5 und 8.6. Auch diagonal versetzte Scheiben und Köpfe werden auf Überschneidung geprüft. Die wirksame Anzahl folgt aus 8.17 oder 8.34 und 8.35. Bei ungleichen Teilungen dient der kleinste Abstand als Grundlage. Für Bolzen und Stabdübel wird zwischen Längs- und Querrichtung interpoliert. Die Summe der absoluten Längskräfte wird zusätzlich pro Reihe geprüft.

Der einspaltige Querzugnachweis nach 8.1.4 verwendet Gleichung 8.4. Bei mehreren Spalten in Deutschland folgen wirksame Anschlusstiefe, Gruppenbreite, Lage der Reihen, Nachbarabstand und Verstärkungsgrenzen aus den nationalen Ergänzungen zu 8.1.4. Für Stahlbleche mit Schrauben wird im mehrspaltigen Fall bei erforderlichem Nachweis ein eigener Produktnachweis verlangt. Bei gegenläufigen Querkräften aus einem Moment werden beide Ränder getrennt ausgewertet. Für die räumliche Rissbildung ist dann eine zusätzliche fachliche Beurteilung nötig.

Für Zug parallel zur Faser wandert ein Fenster der Breite a₁,min längs durch die Gruppe. Der ungünstigste gemeinsame Abzug nach 5.2(4) bestimmt die Nettofläche. Bei Schrauben wird konservativ der Außendurchmesser über die gesamte Holzdicke abgezogen. Für symmetrische Zuganschlüsse werden einseitig beanspruchte Holzteile nach deutscher NCI NA.8.1.6 mit 2/3 der Zugtragfähigkeit angesetzt, bei Stabdübeln ohne zusätzliche Ausziehsicherung mit 40 %. Die Spannungsinteraktion mit Biegung und Schub ist gesondert nachzuweisen. Bei regelmäßig angeordneten Stahlblechgruppen wird der Ausbruch im Holz nach Anhang A je Holzteil untersucht. Ein versetzter Randverlauf am belasteten Hirnholz verlangt einen separaten Nachweis und sperrt das Gesamtergebnis.

## Länder, Projektwerte und Grenzen

**Deutschland.** Basis sind die [Grundnorm DIN EN 1995-1-1:2010-12](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf) mit Abschnitten 2 bis 3, 5.2, 6.1.2, 8, 10.4 und Anhang A sowie [Änderung A2:2014-07 und DIN EN 1995-1-1/NA:2013-08](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf). Für die ständige und vorübergehende Bemessungssituation gilt hier γM = 1,3. Für Wind wird der Mittelwert aus kurz und sehr kurz verwendet. Der gemeinsame kmod zweier Holzpartner ist das geometrische Mittel. Die deutsche Ausnahme für einen einzelnen Bolzen, Passbolzen oder Stabdübel wird mit halbem Widerstand berücksichtigt. Sonst sind bei diesen Verbindungsmitteln mindestens vier Scherflächen erforderlich.

**Österreich.** Die Kataloge zur [ÖNORM EN 1995-1-1:2019-06-01](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-1-2019-06-01~p2476193) und [ÖNORM B 1995-1-1:2023-08-15](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-1-2023-08-15~p2670782) weisen die Ausgaben aus. Die vollständigen nationalen Festlegungen waren nicht öffentlich einsehbar. Das Programm verlangt deshalb projektspezifische Beiwerte, kmod je Holz, Anzahlen, Grenzen der Seilwirkung, Reihenfaktor, zusätzliche Abstände, Verfahrensbeleg und bei mehreren Spalten den belegten Querzugwiderstand je Holzteil. Die EN-Grundanforderungen bleiben bestehen. Die Eingaben können die fachliche Prüfung der österreichischen Anwendungsregeln nicht ersetzen.

**Material.** Die Klassenvorgaben orientieren sich an der [Bemessungshilfe der Hochschule Bielefeld](https://www.hsbi.de/media/fachbereiche/campus-minden/ueber-uns/labore-lehrgebiete/labore/labor-konstruktiver-ingenieurbau/leporello/leporello-1-bemessung-von-bauteilen-nach-ec5-2020-05-04.pdf) und der [Leistungserklärung für GL24h](https://shuttle-storage.s3.amazonaws.com/laminatedtimbersolutions/CERTIFICATEN/DoP%20glulam.pdf?1553089238=&h=0&w=0).

**Separate Prüfungen.** Der Stahlblechnachweis nach EC3, Holzverstärkungen, Anschlussnachgiebigkeit, Schlupf, räumliche Krafteinleitungen, Sicherung gegen Verkrümmung außerhalb der vereinfachten Fälle, Ermüdung, Brand und außergewöhnliche Situationen bleiben gesonderte Aufgaben. Bei einschnittigen Anschlüssen sind Zusatzmomente aus der Exzentrizität über die Dicke zu untersuchen. Nicht klassifizierte freie Kombinationen werden ausgewiesen. Schon ein gesperrter Satz verhindert die Angabe einer maßgebenden Gesamtausnutzung.

## Kontrollbeispiel und Bericht

H1 ist ein 6 m langer, einfach gelagerter C24-Träger mit 160 × 400 mm. Die beiden jeweils 70 mm dicken Holzlaschen sind über vier Passbolzen mit d = 12 mm und fu,k = 400 N/mm² angeschlossen. Die Stiftkoordinaten ergeben sich aus u = 125 und 245 mm und v = 130 und 270 mm. Der Achspunkt liegt im Schwerpunkt (185, 200) mm.

Bei 1,35 · 2 + 1,5 · 3 = 7,2 kN/m erhält jedes Ende 21,600 kN. Je Stift wirken 5,400 kN. Der maßgebende Modus 8.7 j ergibt 5,943 kN charakteristisch je Scherfuge. Mit kmod = 0,8 und γM = 1,3 folgen 7,315 kN Bemessungswiderstand pro Stift und η = 0,738. Für das Hauptholz ergeben sich he = 270 mm, tef = 144 mm, ks = 1,12, kr = 1,624 und F90,Rd = 42,325 kN. Das österreichische Prüfbeispiel verwendet absichtlich synthetische Parameter und ergibt mit den eingetragenen Testwerten η = 0,755. Beide Beispiele dienen dem Softwarevergleich.

Der integrierte Test `cargo test --locked holzanschluss` erzeugt auf Wunsch über `STRUCT_HOLZANSCHLUSS_ORDNER` in einem vorhandenen Verzeichnis die Entwürfe `Holzanschluss-DE.json` und `Holzanschluss-AT.json`, sofern die Zieldateien noch nicht existieren. Er liest beide Entwürfe erneut und vergleicht den vollständig neu gerechneten Berichtsteil `timberConnections` mit dem ursprünglichen Ergebnis. Das Schema `kionov.timber-joint-design/1` enthält pro Anschluss Eingaben, Systemstand, Geometrie, Lastsätze, Einzelwerte, Sperren, Überschreitungen und offene Prüfungen. Die Kennzeichnung `designApproved` bleibt falsch.
