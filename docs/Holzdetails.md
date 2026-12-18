# Holzdetails im Gesamtmodell

Der Bereich ergänzt die Stabprüfung in **Holzbau**. Er berechnet Ausklinkungen an beiden Enden, runde und abgerundet rechteckige Durchbrüche sowie örtliche Querzugverstärkungen an konzentrierten Queranschlüssen. Die Rechnung ist für gerade, prismatische Rechteckträger aus Nadelvollholz und Brettschichtholz mit örtlichen Schwächungen ausgelegt. Der Schwerpunkt liegt in der lokalen x-z-Ebene.

## Arbeitsablauf

1. Im Tragwerk die tragende Stabachse, E und G, Auflager, Einwirkungen und nationale Kombinationsgrundlage erfassen. Den linearen Gebäudelauf erster Ordnung rechnen.
2. Unter **Holzbau** Material und Festigkeiten, Nutzungsklasse, Dauerklassen, Stabilität, Verformung und alle z-Kontakte festlegen. Jede Kontaktkraft benötigt eine eindeutige Druckrichtung. Bestätigte Eingaben liefern die Grundlage für die Detailrechnung.
3. Unter **Holzdetails** den Träger wählen, tatsächliche Holzüberstände ab A und B angeben und die Details hinzufügen. Die Überstände sind frei und unbelastet. Über die FEM-Achse hinausgehende Lasten erfordern eine entsprechend verlängerte Modellachse.
4. Maßgebende Normausgabe, örtliche Geltung, Bruttomodell und Kraftpfade belegen. Wo erforderlich die Zugfestigkeit quer zur Faser ft,90,k mit Materialquelle ergänzen. Der bereits im Holzbau erfasste Querdruckwert fc,90,k hat eine andere Bedeutung.
5. Die Maße im Längsschnitt und in den Detailausschnitten prüfen. Nach Bestätigung die Kombination, den einzelnen Nachweis und die Zwischenwerte öffnen.

A liegt bei x = 0. Die lokale z-Achse zeigt in der Zeichnung nach oben. Stationen im Eingabefeld sind in m, alle Detailmaße und Koordinaten mit Suffix `_mm` in mm. Kräfte und Momente beziehen sich auf das positive lokale x-Schnittufer. N ist bei Zug positiv. Negatives My erzeugt am unteren Rand Biegezug. Spannungen sind in N/mm² angegeben.

## Modell und Lasten

Die Detailprüfung ruft dieselbe Tragfähigkeitsrechnung auf wie **Holzbau**. Sie übernimmt γM, kmod der wirksamen Lasten, kcr für Vz, Festigkeiten, Kontaktkräfte, Auflagerdruck und Hinweise zum Bruttostab. Ein anderer System- oder Holzstand macht die Detailbestätigung ungültig. Auch eine Änderung einzelner Detailangaben erfordert eine neue Bestätigung.

Für jeden regulären ULS-STR-Fall werden N, Vy, Vz, Mt, My und Mz am selben Element und Ort geführt. Zwischen zwei Knoten verläuft die Querkraft linear und das Biegemoment quadratisch. Die Software untersucht Schnittufer, Abschnittsgrenzen und die inneren Extremstellen der Kombination aus Normalkraft und Biegung. An einem Durchbruch werden beide Ränder getrennt ausgewertet. Eine Last oder ein Moment mit einem Sprung in der Öffnung erfordert ein gesondertes Modell. Bei aus der Ebene wirkenden Anteilen meldet das Ergebnis die fehlende räumliche Restquerschnittsprüfung.

Die FEM-Steifigkeit entspricht weiterhin dem Bruttostab. Die Eignung dieser Schnittgrößen ist für das Tragwerk zu belegen. Stabilität und Verformung unter Berücksichtigung der Schwächungen, örtliche Anschlusskräfte, Schlupf, Brand und Dauerhaftigkeit bedürfen einer eigenen Beurteilung. Die Software erteilt keine Freigabe. Ein fehlender Teilnachweis bleibt auch bei kleiner Ausnutzung offen.

## Ausklinkungen

Die Eingabe x bezeichnet den Abstand von der Auflagerkraft zur Ausklinkungsecke. Der daraus berechnete Absatz muss außerhalb der Kontaktfläche liegen. Für eine rechtwinklige Ausklinkung ist i = 0. Die Voute hat die Länge i · (h − hef). Die Lage des belasteten Rands folgt der Auflagerkraft im lokalen Koordinatensystem.

DIN EN 1995-1-1 Abschnitt 6.5.2 liefert die Schubprüfung am Restquerschnitt nach (6.60) und den Beiwert kv nach (6.61) bis (6.63). Bei Ausklinkung auf der Lagerseite geht kn mit 5 für Nadelvollholz und 6,5 für Brettschichtholz ein. Gegenüber dem Lager gilt kv = 1. In Deutschland lässt sich bei x < hef der alternative Beiwert nach (NA.62) aktivieren. Zusätzlich wird am geschwächten Abschnitt konservativ die Breite mit kcr reduziert. Der normale Schubnachweis wird auch bei Verstärkung angezeigt, eine Erhöhung von kv durch diese Verstärkung wird nicht angesetzt.

Bei Biegezug in einer steileren Kerbe als 1 zu 10 ist ein belegter Spannungskonzentrationsfaktor erforderlich. Bis zu dessen Eingabe bleibt der Nachweis nach 6.5.1 offen. Für die geneigte Flanke wird der Faseranschnitt nach 6.4.2 (6.37) bis (6.40) getrennt für Zug und Druck erfasst. Der deutsche NCI begrenzt den Winkel auf 24°. Die Voute wird konservativ mit kleinster Höhe und beiden Grenzlagen der Nettoachse untersucht. Der lineare Interaktionsansatz begrenzt auch die Kombination aus Druck und Biegung.

Die Verstärkung einer rechtwinkligen, auflagerseitigen Ausklinkung erhält nach (NA.77) die volle rechnerische Querzugkraft. Die Bemessung der Verstärkung berücksichtigt keinen zusätzlichen Traganteil des Holzes. In Deutschland ist die unverstärkte Ausklinkung in Nutzungsklasse 3 ausgeschlossen.

## Öffnungen und Queranschlüsse in Deutschland

Für lichte Maße über 50 mm greifen die deutschen Ergänzungen. Bei Rechtecken ist die Diagonale maßgebend. Bis 50 mm weist der Bericht die Nettoquerschnittsprüfung und die verbleibende örtliche Beurteilung aus.

| Geometrie | Ohne Verstärkung | Innere Verstärkung | Aufgeklebte Platten |
| --- | --- | --- | --- |
| Abstand zum Holzende | ≥ h | ≥ h | ≥ h |
| Licht zwischen Öffnungen | ≥ max(1,5 h, 300 mm) | ≥ max(h, 300 mm) | ≥ max(h, 300 mm) |
| Abstand zur Lagerachse | ≥ h/2 | ≥ h/2 | ≥ h/2 |
| Restgurt je Seite | ≥ 0,35 h | ≥ 0,25 h | ≥ 0,25 h |
| Öffnungslänge | ≤ 0,4 h | ≤ min(h, 2,5 hd) | ≤ min(h, 2,5 hd) |
| Öffnungshöhe | ≤ 0,15 h | ≤ 0,30 h | ≤ 0,40 h |

Bei Rechtecken wird ein Eckradius von mindestens 15 mm verlangt. Unverstärkte Durchbrüche sind hier nur im Brettschichtholz der Nutzungsklassen 1 und 2 ohne planmäßigen Querzug zugelassen. Neben den Grenzmaßen werden Überschneidungen der Details einschließlich ihres Einbauraums und der angrenzenden Lagerflächen geprüft.

Die Querzugkraft ergibt sich am jeweiligen Rand aus den Beiträgen der dort zusammenwirkenden Querkraft und Biegung nach (NA.66) bis (NA.68). Bei Rundöffnungen ist für den Querkraftanteil eine Reduktion der Höhe auf 70 % wählbar. Bei unverstärkten Durchbrüchen gehen Bezugslänge, Höhenfaktor, Trägerbreite und Querzugfestigkeit in den Widerstand nach (NA.63) bis (NA.65) ein. Im verstärkten Fall wird auf beiden Seiten mit voller zugehöriger Randkraft gerechnet. Die Anordnung ist für die gefährdeten Bereiche oben und unten einschließlich des Zusatzbereichs gemäß Bild NA.11 vorgesehen.

Der Querschnittsabzug berücksichtigt Schwerpunktverschiebung und Trägheitsmoment der Restgurte an der größten Öffnungshöhe. Für den Biegemomentenbezug gilt My,netto = My − N · zS mit einheitlichen Längeneinheiten. Der einfache Schubbezug 1,5 |Vz| / (kcr · b · ΣhGurt) dient als Bezugsgröße für einen projektspezifischen Faktor. Für Gurtbiegung und erhöhte lokale Schubspannungen, insbesondere nach NA.6.8.4 (NA.4), müssen die Zuschläge auf diese Nennspannungen nachgewiesen sein. Fehlen sie, bleibt das im Ergebnis sichtbar.

Bei konzentrierten Queranschlüssen ist ein innerer FEM-Knoten erforderlich. Die Kraft ergibt sich aus Vz links minus Vz rechts. Die vorgegebene Richtung muss für jede Kombination stimmen. Mehrere gleichzeitig einwirkende Kräfte am selben Knoten sind nur mit belegter eindeutiger Zuordnung zulässig. Aus he ab dem belasteten Rand und der Höhe h folgt der Kraftanteil nach (NA.69). Die Verbindungsmittel des eigentlichen Anschlusses sind separat in **Holzanschlüsse** zu prüfen.

## Innere und äußere Verstärkungen

- Bei eingeklebten Gewindebolzen oder gerippten Betonstahlstäben wird die wirksame Kleblänge je Risslage ausgewertet. Für volle Stablänge wird die Trägerhöhe angesetzt. Bei Durchbrüchen muss für jede gefährdete Lage mindestens die doppelte entsprechende Ankerlänge verfügbar sein. Die Geometrieprüfung erfasst Durchmesser, Quer- und Randabstände sowie den Lochabzug. An der Stabreihe wird die Trägerbreite konservativ für die volle Höhe reduziert.
- Für eingeklebte Stäbe werden ergänzend die Nenndurchmesser und Mindestlängen nach NA.11.2.1 und (NA.156) sowie der axiale Widerstand nach (NA.155) geprüft. Metrische Gewindebolzen nach DIN 976-1 und gerippter Betonstahl nach DIN 488-1 werden über die Eingabe des Nenndurchmessers unterschieden. Bei maßgebender Klebfuge einer Gruppe muss die gleichmäßige Beanspruchung nachgewiesen sein. Im Unterschied zur besonderen Abstandsregel in NA.6.8.1 wird der zusätzliche Wert aus Tabelle NA.23 bei Unterschreitung als offener Prüfpunkt gemeldet. Für tragende Klebarbeiten ist die Eignung des ausführenden Betriebs nach NA.11 und DIN 1052-10 separat zu belegen.
- Für Vollgewindeschrauben sind der Ausziehwiderstand je wirksamem Millimeter und der größte nicht wirksame Anteil der Gewindelänge mit Produktbeleg einzugeben. Die Belastbarkeit des Spannungsquerschnitts und die Gruppenwirksamkeit gehen bei allen inneren Verstärkungen gesondert ein.
- Bei symmetrischen geklebten Platten werden Klebfuge und Plattenzug getrennt geprüft. Durchbrüche erhalten eine Verstärkung um die Öffnung, Queranschlüsse zwei Streifen je Seitenfläche. Für den Plattenzug gilt hier der Ansatz für ungleichmäßige Spannungsverteilung mit 2,0 an Ausklinkungen und Durchbrüchen bzw. 1,5 an Queranschlüssen.
- Tabelle NA.12 liefert die charakteristischen Klebfugenwerte bei nachgewiesener Eignung des Klebesystems. Die Eingabe verlangt den belegten kleinsten Quotienten fd/fk für alle beteiligten Dauerklassen und die Nutzungsklasse. Für den Stahl, die Platte und den Schraubenauszug sind entsprechend belegte untere Bemessungswerte anzugeben. Die generischen Abstandsprüfungen ersetzen keine strengeren ETA-Vorgaben.

## Österreich

Der bestätigte Holzbau liefert die projektspezifischen österreichischen Parameter. Der Ansatz für Ausklinkungen folgt der europäischen Grundregel 6.5 mit Beleg der nationalen Anwendbarkeit. Die deutsche Option (NA.62) ist in Österreich gesperrt.

Für die ergänzenden Durchbruchs- und Querzugregeln liegt die österreichische Ausgabe nur als bibliografischer Nachweis vor. Es ist kein automatischer Nachweis der österreichischen nationalen Ergänzungen implementiert. Die Eingabe ermöglicht stattdessen eine prüfbare projektspezifische Auswertung. Für eine Öffnung sind die tatsächlich nachgewiesenen geometrischen Grenzen und die Koeffizienten eines konservativen linearen Querzugmodells cV · |Vz| + cM · |My| je Rand einzutragen. Der Momentenfaktor hat die Einheit 1/m. Für den Queranschluss oder die Verstärkung der Ausklinkung ist ein belegter Kraftanteil anzusetzen. Es gilt der kleinste belegte Widerstand aller gefährdeten Bereiche und Kombinationen. Bauart, Bemessungsgrundlage und Platzbedarf externer Verstärkungen werden getrennt erfasst.

Dieses Projektmodell setzt voraus, dass die belegten Anforderungen mit dem gewählten Ansatz abgedeckt sind. Enthält die maßgebende Regel weitere Interaktionen oder örtliche Bedingungen, bleiben sie eigenständig zu prüfen. Die österreichischen Beispiele enthalten ausschließlich synthetische Vergleichsparameter.

## Rechenvergleich und Bericht

Die beiden Beispiele verwenden einen GL24h-Träger mit 180 × 600 mm, 6 m Spannweite, 2 kN/m ständiger Last und 3 kN/m veränderlicher Last sowie 4 kN Einzellast in Feldmitte. Im Vergleichsfall mit 1,35 G und 1,5 Q betragen die Auflagerkräfte je 24,6 kN. Am Queranschluss ist der Querkraftsprung −6 kN. Für die rechtwinklige Ausklinkung bei x = 150 mm und hef = 480 mm ergibt sich auf der Lagerseite kv = 0,477093. Die gegenüberliegende deutsche Ausklinkung nutzt optional (NA.62) mit kv = 1,171875. Beide Öffnungen werden jeweils an den beiden Rändern geprüft.

Der Prüfbericht verwendet `timberDetails` mit Schema `kionov.timber-details/1`. Darin stehen je Stab die Eingaben, die bestätigte Holzgrundlage, die wirksamen Lastfaktoren, sämtliche betrachteten STR-Kombinationen und die maßgebende Schnittordinate je Einzelprüfung. Fehler stehen unter `blocked`, offene Punkte unter `offen` und Überschreitungen unter `ueberschritten`. Der Kennwert `maximal` bezieht sich auf die Detailnachweise. Das Ergebnis des ungeschwächten Stabs wird je Kombination getrennt geführt. `designApproved` bleibt falsch.

Für die Erzeugung der beiden Beispiele im integrierten Testlauf kann `STRUCT_HOLZDETAILS_ORDNER` auf ein bestehendes absolutes Ausgabeverzeichnis zeigen. Die Prüfung verweigert das Überschreiben bereits vorhandener gleichnamiger Beispiele. Nach dem Speichern liest sie beide Projektstände neu und vergleicht den erneut berechneten Detailbericht mit dem ursprünglichen Ergebnis.

## Quellen

- [Amtliche Veröffentlichung der europäischen Grundnorm im Nds. MBl. 37 o/2012](https://www.niedersachsen.de/download/80857/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37o.pdf), DIN EN 1995-1-1:2010-12, insbesondere 5.2, 6.1.7, 6.2, 6.4.2 und 6.5.
- [Amtliche Veröffentlichung von A2 und deutschem Nationalem Anhang im Nds. MBl. 3 d/2019](https://www.niedersachsen.de/download/140011/Nds._MBl._Nr._3_2019_vom_24.01.2019_AB_4-Teil_1.pdf), DIN EN 1995-1-1/NA:2013-08, NCI zu 6.4.2 und 6.5, NA.6.7 bis NA.6.8.4, NA.11.1 bis NA.11.2.3, Bilder NA.7 bis NA.12 sowie Tabellen NA.12 und NA.23.
- [DIN Media zur deutschen Ausgabe des Nationalen Anhangs](https://www.dinmedia.de/de/norm/din-en-1995-1-1-na/188145635).
- [Austrian Standards zur ÖNORM EN 1995-1-1:2019-06-01](https://www.austrian-standards.at/de/shop/onorm-en-1995-1-1-2019-06-01~p2476193) und [ÖNORM B 1995-1-1:2023-08-15](https://www.austrian-standards.at/de/shop/onorm-b-1995-1-1-2023-08-15~p2670782). Die Produktseiten bestätigen den Ausgabestand und die gemeinsame Anwendung. Sie enthalten keine frei überprüfbaren vollständigen österreichischen Detailgleichungen.
