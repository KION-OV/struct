# Holzbrand am Rechteckstab

Die Ansicht **Holzbrand** ermittelt die Tragfähigkeit R eines geraden Stabs aus Nadelholz unter der Einheits-Temperaturzeitkurve. Im Zeitdiagramm lässt sich ablesen, wann Ausnutzung oder Abbrand kritisch werden. Ein Klick zeigt den Querschnitt und den zugehörigen maßgebenden Schnitt im Gebäude. Die Temperaturen sind Brandgastemperaturen. Eine Temperaturverteilung im Bauteil wird mit diesem Verfahren nicht bestimmt.

## Vom Gesamtmodell zur Brandbemessung

1. Im Tragwerk einen tragenden Rechteckstab mit Querschnitt, E-Modul und Schubmodul anlegen. Die Mittelwerte müssen zum Holzprodukt passen. Aussparungen, Krümmungen, nichtlineare Stäbe und Stahlprofile sind ausgeschlossen.
2. Unter **Lasten** Einwirkungen und einen außergewöhnlichen Lastfall Ad für den Brand definieren. Ein reiner Temperaturbrand benötigt einen eigenen Fall mit Begründung zur Behandlung thermischer Zwängungen. Die mechanischen Kräfte kommen dann vollständig aus den zugehörigen G- und Q-Einwirkungen. Bei einem mechanischen Ad sind die angesetzten Zusatzkräfte gesondert herzuleiten.
3. Unter **Holzbrand** die Brandereignisse, die Einwirkungsart Wind oder sonstige Q, das Verfahren, die Zielzeit und das Zeitraster festlegen. Werden mehrere Brandereignisse gemeinsam ausgewählt, gelten derselbe Schutzaufbau und dieselben Lagerbedingungen für alle Varianten. Im Bericht bleiben die einzelnen ULS_ACC-Kombinationen getrennt.
4. Vollholz oder Brettschichtholz mit Kennwerten, Klebefugen, Keilzinken und Produktnachweis prüfen. Die Vorlagen C24 und GL24h unterstützen die Eingabe. In Österreich braucht C24 zusätzlich den für das Projekt belegten Schubmodul G₀₅.
5. Die vier Seiten im lokalen Koordinatensystem zuordnen. Das Maß b gehört zur y-Richtung und h zur z-Richtung. Abgewandte Seiten benötigen eine Begründung für die ganze Dauer. Geschützte Flächen erhalten pro Seite eine eigene Bekleidung.
6. Beide Knicklängen, die Kipphalterung oder wirksame Kipplänge und den Feuerwiderstand der Aussteifung angeben. Bei Ausfall der Halterung ab einer bestimmten Minute die danach geltenden ungestützten Längen eintragen. Angaben zum Lastangriff und zu den Randbedingungen gehören in den Beleg.
7. Auflager und gegebenenfalls je einen Anschluss an A und B angeben. Angaben am aktuellen Systemstand bestätigen und den Gebäudelauf linear rechnen. Änderungen an Tragwerk oder Fachangaben entwerten die Bestätigung.

## Einwirkungen und Zeitverlauf

Die Bauteilberechnung nach EC5-1-2, 2.4.2 (1), verwendet für t = 0 die außergewöhnlichen Kombinationen des gesamten FEM-Modells. Ad muss mit dem Faktor 1 enthalten sein. Für Deutschland wird bei möglicher Wind-Leiteinwirkung die häufige Größe ψ₁ verlangt. Die gewählte Regel der österreichischen Bemessung muss mit den Projekteingaben übereinstimmen.

Die Einheits-Temperaturzeitkurve lautet `Θg = 20 + 345 · log10(8t + 1)` in °C, t in Minuten. Die eingestellte Dauer reicht von 0,1 bis 240 Minuten und das Raster von 1 bis 60 Sekunden. Zusätzlich zum Raster werden Minute 20, Beginn und Wechsel der Abbrandphasen, Ausfall der Aussteifung mit einem Punkt unmittelbar davor und die Zielzeit erfasst. Der Zeitpunkt, an dem die wirksame Höhe oder Breite auf null fällt, folgt aus der Nullstellensuche über den gesamten Zeitraum. Die erste angegebene Überschreitung der Beanspruchbarkeit ist der erste erfasste Zeitpunkt im gewählten Raster.

### Abbrand der Oberflächen

Für Nadelholz mit charakteristischer Rohdichte ab 290 kg/m³ beträgt der eindimensionale Abbrand in der deutschen Rechnung 0,65 mm/min. Die ideelle Abbrandrate einschließlich Riss- und Eckeinfluss beträgt bei Vollholz 0,8 und bei Brettschichtholz 0,7 mm/min. Für jede Bekleidung werden Abbrandbeginn tch, Versagen tf und Ende der beschleunigten Phase ta separat ermittelt.

| Schutzsystem | Rechenweg und notwendige Angaben |
|---|---|
| Gips A oder H | Eine oder zwei Lagen, Plattendicke, Fugen und Befestigung. Die zweite Lage geht mit 50 % ihrer Dicke ein. Der Schutz versagt bei tch. |
| Gips F | Eine oder zwei Lagen, innen 80 % wirksam. Im geschützten Intervall gilt k₂ nach 3.7. tf ist als Prüfwert nötig. |
| Holzbekleidung, Holzwerkstoff oder Sperrholz | Einlagige, verschraubte Bekleidung bis 20 mm. Rohdichte, Dicke und Befestigung nach 3.4.2, 3.4.3 und 7.2. |
| Steinwolle | Mindestens 20 mm, 26 kg/m³ und 1 000 °C Schmelzpunkt. tch nach 3.13, k₂ nach Tabelle 3.2, tf aus der Prüfung. |
| Geprüftes System | tch, tf und k₂ aus dem Nachweis für die vorliegende Montage. |

Bei zwei Gipslagen sind mindestens 60 mm Stoßversatz und ein inneres Befestigungsraster höchstens in der Größe des äußeren erforderlich. Bei einer offenen Fuge über 2 mm in einer einzelnen Gipslage A oder H wird der frühere Beginn nach 3.12 angesetzt. Für eine solche Fuge bei Gips F ist ein eigener Versuchsnachweis erforderlich. Die erforderliche Länge der Befestigung umfasst den Plattenaufbau, den eindimensionalen Abbrand bis zum früheren Zeitpunkt von Schutzversagen oder Zielzeit, mindestens 10 mm Verankerung und den projektspezifischen Eckzuschlag. Die Abbrandfront der Gegenseite wird bei der verfügbaren Holzbreite berücksichtigt.

Vor tch ist die Abbrandtiefe null. Bis tf gilt die reduzierte Rate. Danach wird nach 3.8 oder 3.9 zeitweise der doppelte Abbrand angesetzt. Nach ta gilt die reguläre Rate. Für die Verankerung wird die Zeitgrenze mit β₀, für die Querschnittsgeometrie mit βn ermittelt.

### Querschnitt und Stabilität

**Reduzierter Querschnitt nach 4.2.2.** Die wirksame Abtragstiefe setzt sich aus nominellem Abbrand und der nicht tragenden Schicht k₀ · d₀ zusammen. In Deutschland beträgt d₀ 7 mm. k₀ steigt linear bis zur Minute 20 oder bis zu einem späteren Abbrandbeginn. Die Festigkeits- und Steifigkeitswerte des verbliebenen Querschnitts werden mit kmod,fi = 1,0 ermittelt.

**Reduzierte Eigenschaften nach 4.2.3.** Diese Variante steht für drei oder vier direkt beflammte Seiten zur Verfügung. Aus Umfang der beflammten Restfläche und Restquerschnitt in Metern und Quadratmetern folgen getrennte Faktoren für Biegung, Druck sowie Zug und E-Modul nach 4.2 bis 4.4. Bis Minute 20 wird zwischen Anfang und dem bei Minute 20 berechneten Wert interpoliert. Fällt ein Materialfaktor auf null, ist die Methode gesperrt. Torsion im Restschwerpunkt sperrt diese Variante ebenfalls.

Bei asymmetrischem Abbrand wandert der Schwerpunkt. Die Momentenverschiebung folgt aus `Mneu = Malt − r × F` mit dem Vektor r von der ursprünglichen Achse zum Schwerpunkt des wirksamen Rechtecks. N, Vy und Vz bleiben erhalten. Für jeden einzelnen Zeitpunkt werden die gleichzeitigen Kräfte und Momente im Stab untersucht. Zwischen den Schnittufern liefern Polynomableitungen die Extremstellen der kombinierten Beanspruchungen. So werden unterschiedliche Orte und Lastkombinationen nicht vermischt.

Der Stabnachweis umfasst Zug und Druck mit zweiachsiger Biegung, Knicken in beiden Richtungen, Kippen und Kippen mit Druck. Im deutschen zweiachsigen Stabilitätsnachweis werden bei passendem Seitenverhältnis die Beziehungen NA.60 und NA.61 berücksichtigt. Bei fehlender Anwendbarkeit und fehlender seitlicher Halterung bleibt der Fall gesperrt. Die Variante mit reduziertem Querschnitt prüft zusätzlich Torsion und Schub. Bei reduzierten Eigenschaften entfällt der Querkraftnachweis für das Rechteck nach 4.3.1 (2). Für die Lagerung sind die jeweiligen effektiven Längen einschließlich des Einflusses der Lastangriffshöhe vorzugeben.

## Anschlüsse

Je Stabende ist eine zentrische Schergruppe mit zwei symmetrischen Scherfugen und Seitenhölzern wie im Hauptstab möglich. Die zugehörigen Kräfte werden aus den außergewöhnlichen Endschnittgrößen übernommen. Momente am Anschluss oder Kräfte senkrecht zur eingegebenen Scherebene sperren diese Prüfung. Für den Anschluss sind Produkt- und Kaltbemessungsdaten mit Bezug auf alle auftretenden Kraftrichtungen erforderlich.

- Die geometrische Prüfung nach 6.2.1 nutzt die Grunddauer nach Tabelle 6.1. Bei bündigen Nägeln, Schrauben oder Stabdübeln werden für erhöhte Anforderungen die vorhandenen Zuschläge zu Seitendicke, Seitenbreite, End- und Randabstand gegen 6.1 verglichen. Diese Erhöhung allein ist höchstens bis 30 Minuten anwendbar.
- Eine zusätzliche Schutzbekleidung wird nach 6.2.1.2 beurteilt. Sie muss die erforderliche Schutzdauer und die Anforderungen an ihre Verankerung erfüllen. Der ausgewiesene größte einheitliche Schraubenabstand ist konservativ auf 100 mm begrenzt. Die Sonderregel für Bolzenköpfe ist berücksichtigt.
- Bei ungeschützten Verbindungen mit belegtem charakteristischem Widerstand der gesamten Gruppe wird nach 6.2.2.1 je Verbindungsmitteltyp mit `exp(−k · t)` abgemindert. Die Eingabe Rk berücksichtigt bereits die wirksame Anzahl und beide Scherfugen, ohne kmod und Teilsicherheitsbeiwert. Für Stabdübel sind die zusätzlichen Bolzen getrennt einzugeben. Ihr Traganteil wird nur innerhalb ihrer eigenen Geltungszeit angesetzt. Die Gruppenwiderstände ergeben sich mit kfi und γM,fi nach 2.3.
- Innen liegende, nicht vorstehende Stahlbleche mit ungeschützten Rändern erfordern zusätzlich die Abmessungen nach Tabelle 6.2. Eine eingetragene Verschiebungssteifigkeit Ku wird für die Verbindung nach 4.3.4 umgerechnet. Das FEM-Modell wird dadurch nicht verändert.

Die Verbindungsregeln haben jeweils eigene Zeitgrenzen. Über 60 Minuten, bei anderen Anordnungen oder außerhalb der Gültigkeit nach Tabelle 6.3 ist ein gesondertes Verfahren nötig. Eine bestandene Stabprüfung ersetzt die Anschlussprüfung nicht. Lagerdetails, räumliche Verbindungskräfte, die örtliche Querschnittsschwächung durch Schlitze und Bohrungen sowie die Stahlteilbemessung bleiben gesonderte Aufgaben.

## Quellen und Anwendungsbereich

Die [deutsche Fassung des EC5 mit Nationalem Anhang für den Brandfall](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=276) ist die Grundlage für 2.3, 2.4.2, 3.4, 3.5, 4.2, 4.3, 6 und 7. Der [deutsche Nationale Anhang zu EC5-1-2](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=342) erlaubt beide vereinfachten Verfahren. Für die verwendete Ausgabe gelten in Deutschland γM,fi = 1,0 sowie die Umrechnungsfaktoren kfi = 1,25 für Vollholz und 1,15 für Brettschichtholz und Verbindungen mit Holzseitenteilen. Die mechanischen Stabnachweise folgen [EC5-1-1 Abschnitt 6](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf#page=65) mit [A2 und deutschem Anhang](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf). Die Einwirkungen folgen [EN 1991-1-2, 3.2.1 und 4.3.1](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=220) und dem [deutschen Anhang zu 4.3.1 (2)](https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf#page=28).

In Österreich wird ausschließlich die für das Projekt bestätigte erste Generation nach [ÖNORM EN 1995-1-2 vom 1. September 2011](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-2-2011-09-01~p1892187) mit [ÖNORM B 1995-1-2](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-2-2011-09-01~p1892559) verwendet. Die öffentlich zugänglichen Katalogeinträge enthalten keine vollständigen nationalen Bemessungsregeln. Die Eingabe verlangt insbesondere Teilsicherheits- und Umrechnungsbeiwerte, Abbrandparameter, Schub- und Stabilitätsfestlegungen, Begleitregel und Quellen zur Anwendbarkeit. Die [Ausgabe vom 15. Oktober 2026](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-2-2026-10-15~p5192618) ist ein eigener Normenstand und wird nicht mit der ersten Generation kombiniert.

Die Materialvorgaben sind in [Holzbau](Holzbau.md) dokumentiert. Die Prüfung umfasst die tragende Funktion unter Normbrandbeanspruchung. Raumabschluss E, Wärmedämmung I, Naturbrand, Hohlraumkonstruktionen, vollständige thermomechanische Nachrechnung des Gesamtsystems, Umverteilungen und zeitabhängige Auflagerverschiebungen sind separat zu untersuchen. Für ein reales Projekt ist die bauaufsichtliche Geltung im jeweiligen Bundesland zu klären. Der Bericht erteilt keine Freigabe.

## Rechenvergleich und Ausgabe

Der synthetische Einfeldträger H1 ist 6 m lang, aus C24, 180 × 360 mm, mit E = 11 GPa und G = 0,69 GPa. Das reine Temperaturereignis Ad trägt keine zusätzliche mechanische Last ein. Für G = 2 kN/m und Q = 3 kN/m mit ψ₂ = 0,3 ergeben sich 2,9 kN/m, 8,700 kN je Lager und 13,050 kNm in Feldmitte. Nach 30 Minuten beträgt die Brandgastemperatur 841,8 °C.

| Größe nach 30 Minuten | DE mit drei direkt beflammten Seiten | AT mit drei bekleideten Seiten und synthetischen Testparametern |
|---|---:|---:|
| Wirksamer Abtrag je beflammte Seite | 31,000 mm | 8,095 mm |
| Wirksames Rechteck | 118 × 329 mm | 163,810 × 351,905 mm |
| Schwerpunktverschiebung in z | 15,500 mm | 4,0475 mm |
| Kritische Biegespannung bei 5,4 m Kipplänge | 49,958 N/mm² | 80,749 N/mm² |
| kcrit | 0,978809 | 1,000000 |
| Maßgebende Stabausnutzung | 0,208770 | 0,137099 |
| Scherwiderstand der Bolzengruppe am Ende | 20,452 kN | 19,309 kN |

Der deutsche Vergleich berücksichtigt das Kippen des verbleibenden Trägers. Im österreichischen Test werden Gips F, 15 mm, rechnerischer Beginn bei 28 Minuten, Prüfannahme tf = 45 Minuten und eigene synthetische Parameter verwendet. Die Zahlen dienen dem Softwarevergleich.

`cargo test --locked holzbrand` prüft die Rechenbeispiele, Schutzphasen, Stabilität, Momentenübertragung, den Verlust des Querschnitts und das Verhalten bei fehlenden Angaben. Im integrierten Test kann `STRUCT_HOLZBRAND_ORDNER` auf ein vorhandenes Verzeichnis ohne gleichnamige Zieldateien gesetzt werden. Der Test speichert dann `Holzbrand-DE.json` und `Holzbrand-AT.json`, liest beide Entwürfe neu ein und vergleicht den erneut gerechneten Abschnitt `timberFireDesign`. Das Berichtsschema `kionov.timber-fire-design/1` enthält den Systemstand, Eingaben, Brandereignisse, Zeitreihe, Einzelnachweise zur Zielzeit, Anschlüsse und offene oder gesperrte Prüfungen. `designApproved` bleibt falsch.
