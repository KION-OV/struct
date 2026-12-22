# Örtliche Querkräfte und Anschlussbereiche

## Getrennte Abschnitte an Öffnungen

Eine Linie A–B kann durch mehrere voneinander getrennte Teile einer Schale verlaufen. STRUCT bestimmt je Schnittufer die Intervalle mit tatsächlich vorhandenem Material. Nur eine geometrische Lücke trennt zwei selbstständig bilanzierbare Abschnitte. Wenn die Auswahl in einer weiterlaufenden Schale endet, lässt sich die virtuelle Arbeit eines angeschnittenen Dreiecks diesem Teilstreifen nicht eindeutig zuweisen. Das Feldintegral bleibt verfügbar und die Knotenbilanz bleibt offen.

Für den diskreten Weg werden alle Dreiecke mit Knoten auf verschiedenen Seiten der Schnittebene berücksichtigt. Das gilt auch bei einem einzigen Knoten auf der Linie. Die Summe der negierten inneren Knotenwirkungen auf der unteren Seite liefert die Schnittwirkung am unteren Teil. Der Bezugspunkt ist die Mitte des jeweiligen Materialabschnitts. Bei verteilten Lasten wird der Unterschied zwischen tatsächlicher und auf Knoten verteilter Last im Halbraum abgezogen. Bei Streckenlasten verwendet die Korrektur dieselben eindeutigen Dreiecksintervalle wie die Lastaufbringung. Eine Last an einer gemeinsamen Kante geht einmal ein. Eine Einzelkraft genau auf der Schnittlinie verursacht einen Sprung zwischen den beiden Ufern.

`sectionBalance.lines[].spanReferences` und `cases[].spans[].balance` dokumentieren bei unterbrochenen Schnitten den einzelnen Abschnitt. `localAtCenter` und die zugehörige Bilanz verwenden dieselbe Mitte. Für die Summation werden die Momente mit dem Hebelarm der Kräfte zur Linienmitte transportiert. `spanResidualGlobal` vergleicht diese Summe mit dem gemeinsamen Freischnitt. Die bisherigen Werte `global` und `local` der Abschnittsintegrale behalten ihren Bezug zur Linienmitte.

Für die Wandachsen h = Z × n, Z nach oben, n positiv zur Plusseite ist die Reihenfolge der [Wandbilanz](Pruefmappe.md) Nv, Vh, Qv, Mv, Mt, Mplane. Die drei Kräfte sind auf +Z, +h und +n bezogen. Die drei Momente drehen um −h, +Z und +n. Bei einem horizontalen Hebel x ab der Abschnittsmitte ergibt sich Mt = ∫(Mhv − x Qv) dx. Der Hebel der vertikalen Kraft geht in Mplane ein. Im EC6-Eingabesatz gelten N = −Nv und Mw = −Mplane.

Das Gleichgewicht gilt für die diskrete FE-Lösung. Es belegt weder eine eindeutige Aufteilung lokaler Spitzen noch die Genauigkeit des Werkstoffmodells. Die Gegenrechnung mit dem Feldintegral, beide Schnittufer, die wirksame Breite und die Netzabhängigkeit bleiben sichtbar. Projektgrenzen unter den Kontrollschnitten mit ihrer Quelle festlegen.

Am Rücksprung einer Wand, an einer Öffnung oder direkt über einem Lager kann die höchste Querkraft eines einzelnen Dreiecks bei feinerem Netz weiter steigen. Die frühere Abweichung von [35,16 % am Wandfuß](Bauwerkspruefung.md) betraf zwei verschiedene Elementflächen. Zur Beurteilung einer Anschlusskraft braucht man feste physische Bezugsbereiche, dieselben Lastfälle und die Lasten der tatsächlichen Anschlussseite.

## Vom Gebäude zur einzelnen Stelle

1. Öffne den Fachentwurf zusammen mit seiner unveränderten PLAN-Datei. Prüfe Lasten, Bettung, Öffnungen und Anschlussachsen. Kläre vor allem, ob ein Punkt eine kraftschlüssige Verbindung, ein aufliegendes Bauteil oder ein nachgiebiges Lager beschreibt.
2. Unter **Netz und Lauf** aktiviert **Örtliche Schubkontrolle aller ebenen Schalen** den zweiten Auswerteweg bei unveränderter Steifigkeit. **Schalen mit inneren Rotationen** wechselt zusätzlich das Element im gesamten Gebäude und schaltet die Kontrolle mit ein. Die Einstellungen gehören zum bestätigten Modellstand. Ältere Entwürfe behalten das bisherige Element.
3. Lege unter **Gebäudeschnitte** eine Linie A–B auf der Mittelfläche an. Wähle das betrachtete Ufer. Für einen Anschluss muss die ganze betreffende Knotenreihe erfasst sein. Setze einen Messstreifen mit Breiten zu beiden Seiten und unter **Schubkontrolle** bis zu 63 Zwischenstationen in m ab A. Bestimme die Breiten aus der Geometrie und der konkreten Fachfrage. Feste Stationen ändern das Netz nicht. Eine ausdrücklich angeforderte Netzkante tut es.
4. Prüfe das Kontrollnetz mit halber Kantenlänge oder gezielter lokaler Verfeinerung. Belasse Lage, Belastung, Lager, Element und Auswerterichtung identisch. Für einen getrennten Lagervergleich ändere ausschließlich Lagerung B. Beide Lagerungen werden auf beiden Netzen gerechnet. Jede Änderung macht eine erneute fachliche Bestätigung erforderlich.
5. Prüfe je Kombination zuerst die Gleichgewichtsreste, danach die Verformungen im GZG, die übertragene Kraft und ihr Moment im GZT, die Abschnittswerte und das lokale Feld. Kontrolliere beim Netzvergleich den tatsächlich verfeinerten Anteil. Ein unveränderter Bereich liefert keine örtliche Konvergenzaussage. Das Wand- oder Geschossfilter beschränkt die Darstellung.
6. Vergleiche bei einer Abweichung die beiden Ufer, die anschließenden Bauteile sowie gleichzeitige Lasten, Momente, Auflager und starre Versätze. Für räumliche Resultierende gilt derselbe Bezugspunkt. Die im Projekt hinterlegten Differenzgrenzen sind numerische Prüfziele. Sie ersetzen weder eine Modellbegründung noch eine Bemessung.

### Drei Größen nebeneinander

| Anzeige | Einheit | Herkunft und Lesart |
|---|---|---|
| Q | kN/m oder integriert kN | Direkte transversale Resultierende des Schalenelements, vorzeichenbehaftet und ohne Knotenglättung |
| Q* | kN/m oder integriert kN | Aus Lasten, Elementkräften und Kantenbilanz rekonstruiertes Feld, mit eigener Projektion an Krafteinleitungen |
| Anschluss | kN und kNm | Wirkung der Elemente einer Seite auf die gemeinsame Knotenreihe. Am selben Ort werden weitere Bauteile, Lasten, Lager und Versätze getrennt bilanziert. |

Für die lokale Linienbasis ist die erste Achse die Schnittnormale in der Mittelfläche, die zweite weist von B nach A und die dritte ist die positive Schalennormale. Das Vorzeichen gilt für das in der Linie angegebene Ufer. An einem Lastsprung beide Grenzwerte vergleichen. Das Integral über einen freien Schnitt, die Kraft an einer einzelnen Kante und die Aktion des vollständigen Knotensterns beantworten unterschiedliche Fragen.

Die Messfenster schneiden die Linie und das zugehörige Band geometrisch zu. Eine Öffnung reduziert die erfasste Länge und Fläche. Ein leeres Fenster bleibt ohne Mittelwert. Das Programm integriert die drei Kräfte und Momente über das vorhandene Material, transportiert sie zur Fenstermitte und prüft nach Rücktransport die Summe gegen den Gesamtschnitt. Die örtlichen Verformungen in mm enthalten die Verschiebung und die Abweichung von der Sehne des jeweiligen durchgehenden Materialteils. Mittelwerte im Band werden mit der tatsächlich geschnittenen Fläche gewichtet.

Für eine Knotenreihe gibt es zusätzlich Stationen. Eine lineare Hutfunktion hat am Stationspunkt den Wert eins und fällt zu den Nachbarstationen auf null. Die Gewichte aller Stationen summieren sich an jedem Knoten zu eins. So erscheinen Kräfte an einer Abschnittsgrenze nur einmal, auch wenn die Netze an unterschiedlichen Stellen geteilt sind. Für den Vergleich mit dem Feld berücksichtigt die Auswertung die Flächenlastanteile des gewählten Ufers. Die Beiträge der Nachbarbauteile, der Auflager, der äußeren Lasten und der Versätze bleiben getrennt. Rücktransport und Summe müssen die ungeteilte Anschlussbilanz ergeben. Stationen mit zu wenigen Stützstellen, projizierte Einzellasten und Krafteinleitungen an Ecken sind gesondert zu beurteilen.

### Vom Knoten zur einzelnen Kante

Für eine Anschlusslinie weist `shearCheck.transfer` für jedes Ende und jeden inneren Knoten aus, wie sich die korrigierte FEM-Kraft des betrachteten Ufers zusammensetzt. Die Werte sind auf die positive Schalennormale bezogen.

- `sideKn` ist die innere Kraft des betrachteten Ufers nach Abzug der zugeordneten Flächenlasten.
- `traceKn` ist die rekonstruierte Normalspur auf der Messlinie. `branchKn` summiert die an den gleichen Knoten anschließenden weiteren Kanten des betrachteten Ufers. Die einzelnen Beiträge mit ihrem Richtungsbezug stehen unter `nodes[].branches`. Innere gegensinnige Beiträge können sich gegenseitig aufheben.
- `projectedKn` enthält zusätzliche projizierte Aktionen. Der Rest aus `sideKn − traceKn − branchKn − projectedKn` muss innerhalb der numerischen Genauigkeit verschwinden. Das gilt auch für das ganze Ufer und seine gewichteten Stationsanteile.
- Eine Zwischenstation kann in eine Kante fallen. Die FEM verteilt die Knotenbeiträge mit den Stationsgewichten. Die direkte Feldintegration verwendet die stetige Hutfunktion einschließlich des Knicks. Die Differenz ist in `weightedJoint[].transfer.interpolationKn` enthalten. Die Summe und das erste Moment dieser Umverteilung müssen null sein. Ein prüfbarer Rechenrest ist damit von einer anderen Lastverteilung und von einer abzweigenden Kante zu unterscheiden.

Mit **Strg+K** lassen sich die benannten Messlinien und Auflagerflächen direkt aufrufen. Prüfe zuerst die ganze Linie, dann einen festen Abschnitt und den zugehörigen Knotenstern in 3D. Unter **Um eine Messlinie verdichten** lässt sich ein räumlicher Streifen als Abstand von der Strecke festlegen. Bei **Alle Schalen im räumlichen Abstand erfassen** erfasst die Verfeinerung auch angrenzende Wände und Platten. Beide Netze enthalten weiterhin das gesamte Gebäude. Kontrolliere die tatsächlichen Kanten und die Ausdehnung des verfeinerten Bereichs.

### Geschlossener Anschlussraum

Direkt an einer Wandecke kann ein und dieselbe Knotenaktion an mehreren Nahtkanten auftreten. Die Kräfte aller mitwirkenden Bauteile an der Grenze eines festen Raums lassen sich ohne Aufteilung der Eckkraft ermitteln.

1. Öffne **Gebäudeschnitte, Verformung und Rechenziele → + Anschlussraum**. Wähle die Mitte über A oder B einer Messlinie oder gib globale Koordinaten ein. Die Mitte ist zugleich der Bezug aller Schnittmomente.
2. Gib die drei **Halbmaße** in m ein. Die Box reicht in jeder Richtung vom negativen bis zum positiven Halbmaß. Für ein gedrehtes System gib die erste Achse und eine Richtung für die zweite an. STRUCT projiziert die zweite Richtung senkrecht zur ersten und ergänzt ein rechtshändiges System. Die gezeigten Einheitsachsen sind verbindlich.
3. Begründe die Größe. Halte den Schnitt frei von einer genau auf der Begrenzung liegenden Schale. Das Netz muss mindestens einen inneren und einen äußeren Knoten enthalten. Für Knoten auf der Grenze gilt die eingestellte Zuordnung. Prüfe bei Streckenlasten oder Lagern genau auf der Grenze beide Zuordnungen. Stäbe nach Theorie II. Ordnung sind für diesen Freischnitt gesperrt.
4. Aktiviere die Schubkontrolle, prüfe die Schnittlage in der Netzansicht und vergleiche die Netzstufen unter sonst identischen Bedingungen. **Strg+K** findet den Raum über seinen Namen. Die orange Box gehört zur unverformten Bezugslage. Die farbigen Schnittstücke auf den Schalen folgen in der Verformungsansicht der jeweiligen FE-Verschiebung. Im Eigenschaftsbereich stehen die Werte für den ausgewählten Fall.
5. Prüfe das äußere Gleichgewicht und die **Einzelbeiträge**. Sind fast alle Kräfte im Kontrollraum innere Wechselwirkungen, kann die Summe nahe null sein, obwohl große Einzelkräfte fließen. Vergleiche je Bauteil Schnittlängen, die einzelnen durchquerten Seiten, Kräfte, Momente, Verformungen und die Resultierende in Richtung der positiven Schalennormalen. Untersuche mehrere Abstände zur Krafteinleitung.

Für den diskreten Freischnitt werden alle Knoten im Raum gemeinsam ausgewertet. Das Vorzeichen gilt für die Wirkung auf den inneren Teil. Zum Lastanteil auf den inneren Knoten kommt die Differenz zur geometrisch geschnittenen verteilten Last. Dazu werden die tatsächlichen belasteten Gebiete nacheinander an den sechs Seiten begrenzt. Das erfasst auch Dreiecke und Linien, deren Ecken oder beide Enden außerhalb liegen. Kontaktflächen werden im aktiven Teil geschnitten. Die Bettung des Untergrundes, Knotenfedern, Lagerlinien und Punktlasten verbleiben diskret. Bei zwei Durchtritten eines Stabs steht im Freischnitt die Summe beider Endwirkungen des inneren Abschnitts. Ein Querschnittsnachweis je Stabstation ist davon getrennt.

Für den Feldvergleich schneidet STRUCT die Bauteilmittelflächen geometrisch. Die Schnittnormale in der Mittelfläche zeigt aus dem Raum. Auf einer Netzkante liefert das innere Dreieck den Feldwert. Knotenlasten und Knotensummen werden dabei nicht zur Anpassung der Feldwerte benutzt. Die direkte Spur von N, M und Q wird abschnittsweise einschließlich des Moments der Kräfte integriert. Der zweite Feldweg ersetzt nur Q und dessen Hebelarm durch Q*. Die Abweichung vom Freischnitt sowie beide Feldreste bleiben sichtbar. Ein verbleibender Feldrest darf nicht als äußere Zusatzlast angesetzt werden. Bei diskreter Bettung und unklaren Anschlusslagen ist die Empfindlichkeit gegenüber der Grenzlage zu prüfen.

Die JSON-Daten stehen unter `sectionBalance.cuts[]` mit `plane.kasten`, `boundary` und `cases[].boundaryField`. In `members` stehen die drei Resultierenden `balance`, `raw` und, bei vorhandener Rekonstruktion, `recovered` in globalem XYZ. Die Felder `balanceShearKn`, `rawShearKn` und `recoveredShearKn` sind deren Kraftanteile senkrecht zur Schale. `sides` schlüsselt nach den lokalen Seiten des Raums auf. `meanUMm` ist das längengewichtete Wegmittel, `peakUMm` der vollständige Wegvektor am größten Betrag. Ein Weg in der Mitte erscheint nur bei einem tatsächlichen FE-Knoten. `meshStudy.sectionBalance` enthält dieselben Angaben des Kontrollnetzes. Die Zielauswertung vergleicht auch die einzelnen Bauteilbeiträge und die Querkräfte der Seiten. Bei unterschiedlicher Schnittgeometrie unterbleibt der Netzvergleich.

### Tatsächliche Auflösung am Schnittrand

Eine Verfeinerung um eine Messlinie erfasst nicht automatisch den Rand eines größeren Freischnitts. Bei einem Radius von 60 cm um den Wandfuß liegen bereits Teile des 54-cm-Kastens weiter entfernt. Ein entlang der beiden Querrichtungen jeweils 54 cm entfernter Punkt hat rund 76 cm Abstand von der Linie.

Mit **Netz und Lauf → Lokal verdichten → Anschlussraum verdichten** lässt sich ein bestimmter Kasten oder die Gruppe aller noch fehlenden Kästen auswählen. Alternativ im 3D-Ausschnitt unter **Kontrollraum ändern → Alle Schalen im Raum verdichten** aktivieren. Jetzt die Halbierungen für Grundnetz und Kontrolle getrennt einstellen, insgesamt höchstens vier. Für den unmittelbaren Vergleich unter sonst gleichen Bedingungen die Grundteilung und die Zielweite beibehalten. Die räumliche Verdichtung erreicht alle betroffenen Schalen im gesamten Kasten. Auch eine Schale, die den Kasten ohne einen einzigen innen liegenden Eckknoten durchquert, wird erfasst. Öffnungen bleiben frei. Überlappungen zählen einmal je Stufe. Die Verfeinerung erzeugt keine zusätzliche tragende Verbindung.

Die **Zugabe je Seite** vergrößert ausschließlich den Bereich der Verdichtung, in Richtung der drei lokalen Kastenachsen. Bei positiver Zugabe begrenzt in der Netzansicht des gewählten Raums der innere Rahmen den Freischnitt und der äußere den verdichteten Bereich. Die Auswahl kann beide Rahmen in derselben Farbe hervorheben. Die Zuordnung folgt dem benannten Raum. Wird er entfernt, verwechselt oder umbenannt und ist die Zuordnung nicht mehr eindeutig, muss sie neu gewählt werden. Lage, Abmessungen, Zugabe und Stufen gehören zur aktuellen Rechnung. Nach einer Änderung ist eine erneute fachliche Bestätigung erforderlich.

In **Auflösung je Schale und Seite** steht die tatsächlich feiner erfasste Länge. Für jedes Schnittstück werden alle drei Ecken des gesamten zugehörigen Dreiecks auf die Tangente der Schnittlinie und die dazu senkrechte Richtung in der Schalenebene projiziert. Der Abstand der beiden extremen Projektionen ist die jeweilige Elementbreite. Ein kurzes Schnittstück an einer Dreiecksspitze belegt für sich keine verbesserte Auflösung. Der Vergleich überlagert die tatsächlichen Materialintervalle auf derselben Seite derselben Schale. Durch Öffnungen getrennte Abschnitte werden getrennt erfasst.

Als feiner zählt ein Abschnitt nur, wenn beide Breiten um mehr als 10⁻⁸ m abnehmen. Gleiche Breiten innerhalb dieser Toleranz sind gesondert ausgewiesen. Eine Verbesserung nur in einer Richtung, eine Vergrößerung oder eine sonstige Änderung zählen als sonstiger Abschnitt. Bei unvollständiger Abdeckung bleibt der Vergleich offen. Für die Stelle mit dem größten Verhältnis aus neuer und alter Breite können beide Elemente und der gemeinsame Abschnitt über **Schnittstück in 3D zeigen** verfolgt werden. `meshStudy.sectionBalance.cuts[].boundary.meshResolution` liefert je Bauteil und lokaler Kastenseite die Teilstrecken in Metern, den feineren Anteil, die Zahl der Stücke, den kritischen Ort, die beiden Elementnummern ab null und die Breiten in der Reihenfolge längs und quer. Eine vollständige Abdeckung ersetzt den eigentlichen Vergleich von Kräften, Momenten und Verformungen nicht.

### 3D und Bericht

| Option nach `--3d` | Dargestellte Größe |
|---|---|
| `qx`, `qy`, `qabs`, `qeck` | Direkte lokale Komponenten und Beträge in der Mitte bzw. größter Betrag an einer Ecke |
| `qgleich`, `qgleichx`, `qgleichy` | Größter Betrag von Q* im Dreieck bzw. vorzeichenbehaftete lokale Komponenten in der Mitte |
| `qrest`, `qrestmax` | Flächengewichteter quadratischer Mittelwert mit Wurzel bzw. Maximum von ‖Q* − Q‖ im Element |
| `qdelta`, `udelta` | Feldabweichung des direkten Q und räumliche Wegdifferenz zum Kontrollnetz |
| `mrand` | Größter absoluter Hauptmomentenwert an den Kantenmitten bei inneren Rotationen |
| `reaktion` | Reaktionen mit dem Druckverlauf wirksamer Rechtecklager |
| `uz`, `u` | Vertikale bzw. gesamte Verschiebung des gekoppelten Gebäudes |

Mit `--fall` bleibt die gesamte Ansicht in einem Lastfall. Die Hüllkurve zeigt je Ort den zugehörigen maßgebenden Fall. Komponenten an verschiedenen Punkten oder aus unterschiedlichen Fällen dürfen nicht als simultaner Vektor verwendet werden.

```powershell
.\kionov-struct.exe Haus.kplan --entwurf Haus-Anschluss-Plus.json --3d qgleich --fall ULS_STR-008
.\kionov-struct.exe Haus.kplan --rechnen Haus-Anschluss-Plus.json --pruefbericht Lauf.html --rechendaten Lauf.json
```

Beide Ausgaben stammen aus einem Lauf. Verwende neue Dateinamen. Die JSON-Datei wird beim Schreiben und nach dem Wiederlesen über SHA-256 verglichen. Ohne beide Ausgabeoptionen bleibt die bisherige Ausgabe auf der Konsole erhalten.

Im JSON stehen die Stations- und Fensterwerte unter `sectionBalance.lines[].cases[].shearCheck`. `sectionBalance.shearRecovery` enthält die bauteilbezogenen Feld- und Lastbilanzen, die Fundorte und Hinweise. `sectionBalance.pads` enthält die Auflager. `meshStudy.sectionBalance` referenziert das Kontrollnetz. `meshStudy.supportSensitivity` trennt die geänderte Lagerung mit eigenen Laufbezügen, `variantLines`, `variantShearRecovery` und gegebenenfalls `variantPads`. Der Bericht weist `designApproved=false` aus.

### Welche Schubwerte verglichen werden

Q und Q* können auf zwei Seiten einer Elementkante unterschiedliche Grenzwerte haben. Eine nominell gemeinsame Linie allein ist keine gemeinsame Fläche. Vor der Berechnung von Spitzen und Integralen prüft STRUCT die Kanten der beiden Dreiecke in der gemeinsamen Schalenebene. Gibt es eine trennende Kante, an der kein Punkt des anderen Dreiecks mehr als 2 nm nach innen reicht, zählt das Paar als Randberührung. Das FE-Netz speichert jede Koordinate im 1-nm-Raster. Die Schwelle berücksichtigt die Rundung auf beiden Seiten. Sie ist keine Vorgabe für einen tatsächlichen Fugenabstand.

Ein vollständig enthaltenes Dreieck wird als Ganzes integriert. Bei tatsächlichen Überschneidungen entstehen die Teilflächen durch geometrischen Zuschnitt. Die Kontrolle der belegten Fläche bleibt für beide Ausgangsdreiecke aktiv. Das Verfahren ändert weder die Koordinaten noch das System, die Lasten oder die gelösten Kräfte und Wege.

Ein Regressionstest verwendet die Kante der synthetischen EG-Platte E.03 zwischen (15,5 / 2,3) und (14,857142857 / 2) m. Ihre Mitte liegt bei X = 15,1785714285 m. Durch die Speicherung als 15,178571429 m erschien am benachbarten Dreieck ein rechnerischer Streifen mit fast verschwindender Fläche. Eine Abfrage des Maximums kann dort trotz richtigem Flächenmittel zwei fremde Grenzwerte paaren. Der Test prüft die Trennung in beiden Zuordnungsrichtungen und behält bei einer Verschiebung des Mittelpunkts um 1 µm die echte Überschneidung.

### Verformung am selben Ort

Im Netzvergleich zeigt **Verformung über die gesamte Fläche** für jede Wand und Platte den vollen Unterschied der Verschiebungsvektoren in globalem XYZ. Zwei gleich große, entgegengesetzte Bewegungen würden beim Vergleich der Beträge dieselbe Zahl ergeben. Der Vektorvergleich erfasst die Richtungsänderung. Die 3D-Karte zeigt den jeweils größten Betrag der Vektordifferenz im Ausgangselement.

Für beide Netze werden die Dreiecke jedes Bauteils geometrisch überlagert. Einander schneidende Kanten liefern weitere Auswerteorte. Über jeder Schnittzelle ist `d = u(Kontrollnetz) − u(Grundnetz)` affin. Das Maximum von `|d|` liegt deshalb an einer ihrer Ecken. Pro Zelle mit Fläche A und drei Eckwerten dᵢ ist das Integral von `|d|²` gleich `A · (Σ |dᵢ|² + |Σ dᵢ|²) / 12`. Der flächenbezogene quadratische Mittelwert RMS ist die Wurzel aus der Summe dieser Integrale geteilt durch die gesamte Materialfläche. Aussparungen bleiben ausgespart. Achsen, Wege und Fundstellen werden in `meshStudy.cases[].displacementFields` je Bauteil ausgewiesen.

Für den Vergleich des Maximums gilt die absolute Wegvorgabe plus dem relativen Anteil am größeren der beiden Maximalbeträge der Schale. Für RMS gilt die entsprechende Vorgabe mit den beiden quadratischen Mittelwerten. Ohne Projektziel bleibt die Bewertung offen. Die Kontrollen je Wegkomponente, die relativen Wege und der Abstand zur Verbindungsgeraden der wirklichen Auflager sind gesondert zu prüfen. Bei örtlicher Verfeinerung ist die Abdeckung zu beachten. Ein unverändert triangulierter Bereich kann über das gekoppelte System dennoch andere Wege erhalten.

## Auflagerflächen

Wähle die tragende, ebene, waagrechte Platte, die tatsächliche Z-Höhe der Mittelfläche, die Mitte des Rechtecks, Länge, Breite, Drehung um +Z und den Flächenmodul in MN/m³. Gib für Geometrie, Steifigkeit und Zugübertragung eine projektbezogene Begründung an. **Vertikales Punktlager ausdrücklich ersetzen** übernimmt die Lage und entfernt die Z-Bindung. Seitliche Haltungen bleiben bestehen. Die Rechteckmitte muss gegebenenfalls eingerückt werden. Das Programm übernimmt keine erfundene Größe oder Steifigkeit. Eine geänderte PLAN-Revision erfordert eine erneute Beurteilung.

STRUCT schneidet die Dreiecke am Rechteckrand. Die gesamte Rechteckfläche und ihr Schwerpunkt müssen vom Plattenmaterial erfasst sein. Öffnungen, Überstand, Doppelbettung und mehrfach belegte vertikale Einflussknoten sperren die Rechnung. Bei zwei eng benachbarten Lagern kann deshalb eine örtliche Verfeinerung erforderlich sein. Es gibt keine neuen Zwangsknoten. Die Formfunktionen der vorhandenen Platte tragen die Lasten. Ein Dreieck kann teilweise belastet sein.

Mit einem positiven Weg nach oben gilt für das lineare Zug- und Drucklager `p = −kₛ u_z`. Die konsistente Steifigkeit ist `Kᵢⱼ = kₛ ∫ Nᵢ Nⱼ dA`. Alle Nebendiagonalen bleiben erhalten. Im Druckkontakt gilt `p = kₛ max(0, −u_z)`. Die Lastschritte müssen aktiv sein. Die aktuelle Nullgerade der linearen Verschiebung schneidet die belasteten Dreiecke erneut. Die Tangente enthält nur die Kontaktfläche. Auf der wandernden Grenze verschwindet p. Ein Wechsel zwischen vollständigem Kontaktverlust und Kontakt eines Teils erzwingt einen weiteren Schritt zur Kontrolle der neuen Steifigkeit. Bei einer singulären Tangente, fehlender Konvergenz oder abweichender Lastbilanz wird kein erfolgreicher Lauf gemeldet.

Im Bericht stehen Druck- und Zuganteile, abgehobene Fläche, größtes Abheben, Extremdrücke und Angriffspunkt bei ausreichender Resultierender. Um die Lagermitte werden `Rz = ∫p dA`, `Mx = ∫p Δy dA` und `My = −∫p Δx dA` gebildet. Bei Druck und Zug kann die rechnerische Resultierende außerhalb der Aufstandsfläche liegen. Dann sind die Teilkräfte und das Moment maßgebend für die weitere Klärung. Ein räumlicher Schnitt durch ein Lager trennt die tatsächliche Druckfläche mit Hebelarmen. Für eine Fundamentreaktion müssen alle Einflussknoten gemeinsam übernommen werden. Ein Anteil aus der Formfunktion ist keine einzeln bemessbare Auflagerkraft.

Die Rechnung idealisiert unabhängige Vertikalfedern auf festem Untergrund. Eine starre Fußplatte, mitwirkende Unterbauten, Rotation eines Endquerschnitts, Reibung, Lagerbemessung, Zuganker und Durchstanzen sind gesondert zu modellieren bzw. nachzuweisen. Die Abmessungen einer realen Krafteinleitung dürfen nicht allein so gewählt werden, dass ein Grenzwert eingehalten wird. Zur Einordnung siehe [Singular Loads](https://doc.comsol.com/6.3/doc/com.comsol.help.sme/sme_ug_modeling.05.071.html) und [Spring Foundation](https://doc.comsol.com/6.3/doc/com.comsol.help.sme/sme_ug_shell_plate.08.54.html).

Im 3D-Ergebnis **Lagerreaktionen** stehen die Resultierenden ganzer Auflagerflächen getrennt von den Einzelwerten der Lagerknoten. Rz ist die integrierte Vertikalkraft. Mx und My beziehen sich auf die Flächenmitte. Der Ausschnitt wählt die dargestellten Lager über deren Mitten aus. Er schneidet die jeweilige Resultierende nicht ab. Ein Klick öffnet das zugehörige Auflager. Über **Min / Max** lassen sich die ganzen Auflagerflächen für den gewählten Fall, eine Fallfamilie oder alle Fälle vergleichen. Der Sprung zum Extremwert öffnet den zugehörigen vollständigen Fall. Die farbige Knotenhülle zeigt weiterhin die einzelnen FE-Anteile der Auflager. Diese Anteile dürfen nicht zur Resultierenden addiert werden.

## Drehungen am Linienlager

Verschiebungen und Drehungen sind unabhängig. Ein reines Weglager lässt die Rotationen frei. Die Einspannung einer räumlichen Kante bindet alle drei Wege und alle drei Drehungen. Eine einzelne gehaltene oder gefederte Drehachse muss in der Schalenebene liegen. Eine Bohrdrehung um die Schalennormale hat für eine einzelne ebene Schale keine eigene Steifigkeit. Bei einer schrägen Achse, die sich mit den globalen Freiheitsgraden nicht einzeln beschreiben lässt, bleibt eine geeignete Anschlussmodellierung erforderlich.

Eine verteilte Drehfeder in kNm/(rad·m) wird am Knoten mit der halben Länge beider angrenzender Lagersegmente multipliziert. Eine Einzelreaktion in kNm ist das Negative dieser Knotensteifigkeit mal der ermittelten Drehung in rad. Diese diskrete Federung ist längengewichtet. Bei veränderlichen Verdrehungen ist der Einfluss der Unterteilung zu prüfen. Am gemeinsamen Eckknoten werden Federbeiträge addiert. Eine gemeinsame feste Reaktion wird nur einmal gezählt. Widersprüchliche Bindungen sperren die Rechnung.

`lineSupports` nutzt bei Drehbindungen `kionov.line-supports/2` mit Achsen 0 bis 2 für X, Y, Z und 3 bis 5 für φx, φy, φz. Entwürfe ohne Drehbindung behalten die erste Version. `drehanteile_knm` enthält die reinen Reaktionsmomente, `moment_je_linie_um_null_knm` zusätzlich die Momente aus den Hebelarmen der Kräfte. Die jeweilige Gesamtsumme umfasst auch `gemeinsam_gehalten`. Punkt- und Flächenlager gehören in die Bilanz des Gesamtsystems.

Als Handkontrolle dient ein 3 m langer, 2 m breiter Kragstreifen mit 10 kN/m am freien Rand. Das Reaktionsmoment um Y beträgt −60 kNm. Eine Drehfeder von 10 000 kNm/(rad·m) liefert im längengewichteten Mittel +0,003 rad. Eine feste Einspannung liefert null bei gleichem Gesamtmoment.

## Rechenweg der ebenen Schale

Die Variante für isotrope Dreiecksschalen folgt der ebenen Form des [MITC3+-Ansatzes von Lee, Lee und Bathe, 2014](https://web.mit.edu/kjb/www/Principal_Publications/The_MITC3%2B_shell_element_and_its_performance.pdf), insbesondere Tabelle 1 und Gleichungen 13 bis 17. Sie verwendet zwei innere Drehanteile βᵦ je Dreieck mit `B = 27 N₀ N₁ N₂`. Diese verschwinden an den Außenkanten und werden statisch kondensiert. Das globale System enthält weiterhin dieselben Knotenfreiheiten. Es gibt keine künstliche Drillfeder. Die Membran bleibt linear. Gekrümmte, segmentweise orientierte und orthotrope Elemente sind für diesen Wechsel gesperrt.

- Die beiden lokalen Komponenten der Neigung sind `β = (θy, −θx) + B βᵦ`. An den Bindungspunkten A, B und C gilt B = 1/2. An D, E und F hebt sich der jeweilige Zusatz in den Differenzen auf. Der lineare Schubanteil um den Schwerpunkt erhält den Faktor `6 δ` mit `δ = 1/10000`.
- Die mittlere Ableitung von B ist null. Für die zusätzliche Biegesteifigkeit je Fläche wird das zweite Moment der Ableitung aus `⟨∇B ⊗ ∇B⟩ = 729/180 Σᵢ ∇Nᵢ ⊗ ∇Nᵢ` ermittelt. Es liefert die symmetrische 2×2-Matrix Kᵦ nach Multiplikation mit dem Biegegesetz.
- Mit der Schubsteifigkeit `S = 5 E t / (12 (1 + ν))` und dem mittleren ursprünglichen Schubwinkel γ gilt `Q̄ = S Kᵦ (Kᵦ + S I/4)⁻¹ γ`. Die innere Gleichgewichtszeile lautet `Kᵦ βᵦ + Q̄/2 = 0`. Damit ist das vollständige Feld aus dem gelösten Zustand wiederherstellbar.
- Die Membrankräfte sind je Dreieck konstant. Q ist affin. Die zusätzlichen Biegemomente verlaufen quadratisch und verschwinden im Schwerpunkt und an den drei Ecken. Für die einzelnen Momentenkomponenten liegen die Extrema auf dem ganzen Dreieck an Kantenmitten oder Ecken. Für beliebig geschnittene Strecken werden zusätzlich die Teilstückmitten verwendet. Das Linienintegral ist mit der Simpson-Regel einschließlich Momententransport exakt für diesen Ansatz.
- `results[].mitte` bleibt das Feld im Schwerpunkt. `surfaceMembers.formulation` erklärt die Änderung. Die automatische Weiterverwendung für Querschnittsnachweise, die ein konstantes Dreiecksmoment voraussetzen, ist gesperrt. Die Mauerwerkslinien werden direkt im jeweiligen Feld integriert.

## Gleichgewichtskontrolle für Q*

Die Kontrollgröße verwendet den [Brezzi–Douglas–Marini-Raum vom Grad 1](https://defelement.org/elements/brezzi-douglas-marini.html) je Dreieck. Ihre sechs Freiheitsgrade sind die beiden linearen Momente der Normalspur auf jeder der drei Kanten. Für jedes Element T und jeden seiner Knoten i gelten folgende Beziehungen.

- Die Arbeit der direkten Elementquerkraft `gᵢ = ∫∇Nᵢ · Q dA` muss die innere FEM-Kraft in Richtung der Schalennormalen reproduzieren. Der Beitrag `pᵢ` umfasst Lasten auf der tatsächlichen Fläche, diskrete Bodenbettung und den konsistenten Anteil etwaiger Auflagerflächen.
- Die beiden zum Knoten gehörenden Kantenmomente summieren sich zu `gᵢ − pᵢ`. Über eine gemeinsame Kante sind die nach außen gerichteten Momente entgegengesetzt, sofern keine Einleitung vorliegt. Eine vollständig kantenkonforme Streckenlast erhält ihre beiden tatsächlichen Lastmomente. Der Verlauf wird gegen die Lastaufteilung des Gesamtmodells geprüft.
- Weitere Knotenaktionen werden nach Länge auf vorhandene Nahtkanten und in Querrichtung wirksame Lagerlinien verteilt. Ein daneben liegender freier Rand erhält dabei keinen Anteil. Fehlt eine solche Bindung, tragen offene Randkanten den verbleibenden Randanteil. Bei einem inneren Knoten ohne diese Kanten wird die verbleibende Kraft den benachbarten Dreiecken nach Flächenanteil zugewiesen. Diese Projektion sowie mehrdeutige Einleitungen an Ecken werden markiert. Nicht kantenkonforme Linien, konzentrierte Kräfte und weitere Speziallasten können nur in dieser diskreten Form eingehen.
- In einem geschlossenen Knotenstern bleibt ein freier Umlauf. STRUCT minimiert die Summe der quadrierten Abweichungen zur direkten Kantenspur, gewichtet mit dem Kehrwert der jeweiligen Kantenlänge. Aus den resultierenden Momenten folgt mit der inversen linearen Kantenmassenmatrix die Normalspur an den Enden. Zwei unabhängige Kantennormalen bestimmen dann den Vektor an der Ecke.
- Kontrolliert werden die Elementarbeit, der Knotenstern, die Normalspur, die gesamte Elementbilanz sowie die Bauteilsumme. Der Feldvergleich integriert die quadrierte Vektordifferenz im tatsächlichen Überlappungsgebiet der Netze. Die angezeigten Abstände sind Diagnosewerte. Es gibt keinen garantierten Fehlerbereich. Eine eindeutige physische Lastaufteilung an einer Ecke lässt sich aus den Knotengleichungen allein nicht ableiten.

Die örtliche Rekonstruktion ist eine eigene Anwendung des Gleichgewichtsprinzips auf die transversale Schalenbilanz. Zur Abgrenzung siehe die [Grundlagen der Flussrekonstruktion auf Knotensternen](https://ecoles-cea-edf-inria.fr/files/2022/07/TP1.pdf#page=8) für ein skalares Modellproblem. Die dortigen Fehleraussagen werden nicht auf die Schale übertragen.

## Mit zwei bekannten Anschlüssen gegenrechnen

### Kragdecke und Wand

`Wandecke.json` enthält eine 3 m hohe Wand mit festem Fuß. Die Decke kragt 2 m aus. Beide Bauteile sind 2 m breit und 20 cm dick. Am freien Ende greifen gleichmäßig +8 kN/m in X und −12 kN/m in Z an. Im synthetischen Material gilt E = 30 GPa und ν = 0. Die freien Seiten und die gleichmäßige Belastung erlauben die Rechnung pro Meter Breite. Es gibt keine Eigengewichtslast.

Die Last am Deckenende ergibt über beide Meter 16 kN in X und −24 kN in Z. Die 24 kN gelangen als Querkraft der Decke und als Druckkraft der Wand zum Fuß. Die 16 kN wirken in der Decke längs und in der Wand quer. Der Betrag des Biegemoments ist am Anschluss 24 · 2 = 48 kNm und am Fuß 48 + 16 · 3 = 96 kNm. In STRUCT ist das reine Reaktionsmoment um Y am Fuß deshalb −96 kNm. Ein Moment um den globalen Ursprung enthält außerdem den Hebelarm der Auflagerkräfte. Im 50-cm-Kontrollraum wechseln die Vorzeichen der Schnittwirkungen entsprechend der jeweils freigeschnittenen Seite.

Mit H = 3 m, L = 2 m, Dicke t und Lasten X = 8, Z = −12 in kN/m gilt für den ein Meter breiten Streifen

- B = E t³ / 12, S = 5 E t / 12 und A = E t bei E in kN/m².
- Drehung am Wandkopf φ = (X H² / 2 − Z L H) / B.
- Endweg ux = (X H³ / 3 − Z L H² / 2) / B + X H / S + X L / A.
- Endweg uz = Z H / A − L φ + Z (L³ / (3 B) + L / S).

Bei zweifacher Teilung liefert die FEM für die Mittelwerte über die Breite 0,005400 rad, +9,0093 und −12,4138 mm. Die Handrechnung ergibt 0,005400 rad, +9,0123 und −12,4156 mm. Auf beiden Anschlusslinien und je 50 cm davon entfernt stimmen die integrierten Q* mit 24 bzw. 16 kN bis auf weniger als 0,00001 kN überein. Die separat ladbare Probe enthält die feineren Teilungen 4 und 8.

Zur Gegenrechnung aus der geladenen Datei bei Teilung 4 die Knoten bei X = 2 m und Z = 0 nach Y sortieren. Für jedes Intervall die halbe Summe der beiden Verschiebungen mit seiner Länge multiplizieren, über den Rand addieren und durch 2 m Breite teilen. Das ergibt +9,0115 und −12,4151 mm. Die Summe der reinen Lagerdrehmomente um Y beträgt −96,0000 kNm. Die resultierende Reaktion um den Ursprung beträgt dort −48,0000 kNm. Der Unterschied folgt aus dem Hebelarm der horizontalen Auflagerkraft am Fuß in Z = −3 m.

### Räumlicher Torsionsversuch

`Z-Traeger.json` und `Z-Traeger-Folge.json` nutzen den linearen Vergleichsfall [NAFEMS LE5, Auswertung und Zielgröße](https://docs.software.vt.edu/abaqusv2025/English/SIMACAEBMKRefMap/simabmk-c-le5.htm) mit [Geometrie und Lasten](https://www.esrd.com/wp-content/uploads/dlm_uploads/Benchmarks-Guide-Standard-NAFEMS-Benchmarks-Linear-Elastic-Tests.pdf#page=16) und [Materialwerten](https://help.altair.com/2022/hwsolvers/os/topics/solvers/os/nafems_test_problem_le5_r.htm). Der 10 m lange offene Querschnitt besteht aus drei 100 mm dicken Schalen. Die gegenläufigen Lasten von je 600 kN tragen am freien Ende ein Torsionsmoment von 1.200 kNm ein. Der Querschnitt am anderen Ende ist fest eingespannt. E = 210 GPa, ν = 0,30.

In A bei (2,5, −1, −1) m werden die beiden Längsspannungen an der Mittelfläche aus den angrenzenden Elementen getrennt ermittelt. Es gilt σx in MPa = Nx in kN/m geteilt durch 100. Der veröffentlichte Vergleichswert beträgt −108 MPa. Die Abweichung bezieht sich auf das arithmetische Mittel. Die letzte Spalte zeigt, wie weit die beiden einseitigen Werte noch auseinanderliegen.

| Dreiecke | Seite 1 MPa | Seite 2 MPa | Mittel MPa | Abweichung | Unterschied MPa |
|---:|---:|---:|---:|---:|---:|
| 4.064 | −109,603 | −88,985 | −99,294 | 8,06 % | 20,618 |
| 16.256 | −110,855 | −100,294 | −105,575 | 2,25 % | 10,561 |
| 65.024 | −111,153 | −105,832 | −108,493 | 0,46 % | 5,321 |

Mit der Verfeinerung nähern sich die beiden Seiten an. Selbst im letzten Netz ist ihr Unterschied größer als die Differenz des Mittels zum Referenzwert. Diese Probe prüft die Längsspannung unter räumlicher Torsion. Die Querkraft am Wandanschluss hat einen eigenen Vergleich.

## Prüffälle aus der Anwendung starten

Mit `Strg+K` nach einer Messlinie, einer Auflagerfläche oder einem Anschlussraum suchen. In der 3D-Ansicht lässt sich der gewählte Raum über **Ausschnitt einpassen** mit seiner Umgebung und über **Ganzes Modell** wieder im Zusammenhang anzeigen. Die Zeichengrenze liegt etwas außerhalb des ausgewerteten Raums. Der orange Rahmen kennzeichnet die tatsächliche Grenze im unverformten Bezug. Eine Änderung der Grenzen für die Rechnung erfordert eine neue Bestätigung.

Aus dem Beispielverzeichnis in PowerShell mit dem Programm eine Ebene höher

```powershell
& ..\KIONOV.struct.exe --entwurf Wandecke.json --3d qgleich --fall Randlast --anschlussraum "Wand und Decke · je 50 cm"
& ..\KIONOV.struct.exe Haus.kplan --entwurf Haus-Anschlussraum.json --3d qgleich --fall ULS_STR-008 --anschlussraum "Wandfuß A · 54 cm"
& ..\KIONOV.struct.exe Haus.kplan --rechnen Haus-Anschlussraum.json --pruefbericht Neu.html --rechendaten Neu.json
```

`--anschlussraum` nimmt den genauen Namen des gespeicherten Kontrollraums. Er benötigt den Entwurf und eine Ansicht von Netz, Schalen oder Wegen. Andere Schnittfilter, eine Hüllkurve oder die Isolation eines Einzelteils sind getrennt aufzurufen. Die Berechnung nutzt nur einen bereits bestätigten Rechenstand. Für neue Berichte freie Dateinamen wählen.

## Was im Anschlussraum geprüft wird

**Bilanz und Feld · alle Fälle** wechselt den vollständigen Lastfall. Die Zahlen zählen je Netz die Komponenten außerhalb der im Projekt gesetzten numerischen Ziele. Die Details zeigen für jede geschnittene Schale die Differenz der Schnittwirkung aus dem Feld zur Bilanz der Schale, die zulässige numerische Differenz und die betroffenen Komponenten. Beim direkten Feld kommen N, M und Q aus dem Element. Beim zweiten Weg wird ausschließlich Q samt Hebelarm durch Q* ersetzt.

Im Datenbericht liegt der Vergleich in `sectionBalance.cuts[].cases[].boundaryField.pathComparison` und im Kontrollnetz unter `meshStudy.sectionBalance`. Ein Eintrag enthält

- `member` für die Bauteilkennung und `recovered` für die Verwendung von Q*.
- `balance`, `field` und `difference` für die Schnittwirkung aus der Bilanz, die integrierte Feldwirkung und die Differenz Feld minus Bilanz in der Reihenfolge Fx, Fy, Fz in kN, Mx, My, Mz in kNm. Bezug ist die Mitte des Anschlussraums.
- `limits` für den jeweiligen absoluten Anteil plus den relativen Anteil mal den größeren Absolutwert der beiden Zahlen. `shearDifferenceKn` und `shearLimitKn` gelten zusätzlich für Q entlang der Bauteilnormalen. Q ist eine Projektion derselben Kraft. Die Anzahl ist keine Zahl unabhängiger Nachweise.
- `exceeded` für die Namen der überschrittenen Komponenten. `null` bedeutet offene Bewertung, etwa ohne numerische Ziele oder mit ausschließlich diskreter Lastgrenze. Ein leeres Array gilt nur für die berechneten Differenzen des betreffenden Eintrags.

Bei mehreren Schalen gibt es zusätzlich Einträge mit `member = null`. In diese Summe gehen die drei globalen Kräfte und die drei Momente ein. Die einzelnen Q haben unterschiedliche Achsen und werden deshalb nicht addiert. Gegenläufige Fehler können die Summe verkleinern. Die Kontrolle der einzelnen Bauteile bleibt erforderlich.

Der Freischnitt prüft die Kräfte an der Grenze des Raums. Der Abstand zur Ecke bestimmt, welche Anteile darin liegen. Ein größerer Raum kann zusätzliche Einwirkungen oder einen weiteren Anschluss enthalten. Die integrierte Feldwirkung ist im Allgemeinen nur näherungsweise im Gleichgewicht, selbst bei sehr kleinem Rest der Knotengleichungen. Projektziele, Netzvergleich und Vergleich der Auswertewege sind unabhängige Fragen.

### Woher kommt der Unterschied bei Q?

Im 3D-Arbeitsplatz einen Anschlussraum anwählen, am betreffenden Bauteil **Woher kommt der Unterschied bei Q?** öffnen und unter **Stärkste Beiträge** eine Kante auswählen. **Kante in 3D zeigen** hebt die Sichtfilter auf und passt den Ausschnitt an. Die blaue Linie liegt in der unverformten Bezugslage. Auch beim Kontrollnetz dienen die tatsächlichen Endpunkte als Ort der Markierung. Die Knotennummern werden nicht auf das Grundnetz übertragen. Über **Markierung lösen** oder einen Fallwechsel lässt sich die Markierung entfernen.

Unter jedem geschnittenen Bauteil lässt sich der Unterschied zwischen der über den Rand integrierten Querkraft und dem Freischnitt aufschlüsseln. Die Angaben sind in kN je Bauteil und Fall. Zum Vorzeichen gehört immer die positive Schalennormale.

Für ein Dreieck T ist χᵢ gleich eins an einem zum Raum gehörenden Knoten und sonst null. χₕ ist die lineare Interpolation der drei Werte. α ist der Flächenanteil von T im Raum. Ω bezeichnet das offene Volumen des Kontrollraums. ℓ ist eine ursprüngliche Netzkante. Auf jeder Seite einer Kante zeigt n aus dem betreffenden Dreieck. Bei einer Kante auf der Raumgrenze wird die innere Feldspur genau einmal gezählt.

- **Schale am Knoten** ist die negative Summe der mit χᵢ gewichteten inneren FE-Querkräfte. Ihr Unterschied zum gesamten diskreten Bauteilbeitrag wird als weiterer Anteil ausgewiesen, etwa wenn auch ein Versatzarm beiträgt.
- **Kanten** summiert über alle betroffenen Dreiecke und Kanten die Differenz `∫ℓ χₕ Q·n ds − ∫(ℓ ∩ Ω) Q·n ds`. Der erste Term entspricht der linearen Knotengewichtung, der zweite dem tatsächlich im offenen Raum liegenden Stück. Beide Gegenseiten einer durchlaufenden Netzkante werden zusammengefasst. Stimmen die Normalspuren überein, verschwindet dieser Beitrag. An einer Lastlinie oder einem Anschluss kann ein Sprung verbleiben.
- **Fläche** ist `Σ (χᵢ − α) pᵢ` mit den angesetzten verteilten Knotenanteilen pᵢ aus Flächenlast, Bettung und Auflagerdruck. **Projektion** verwendet dieselben Gewichte für die zusätzlich auf den Knotenstern verteilten Kräfte rᵢ. Beide Anteile treten nur bei Q* auf.
- **Lastgrenze** ist der diskrete Bauteilbeitrag abzüglich des um die tatsächlichen verteilten Lasten korrigierten Werts. Ist die geometrische Erfassung offen, zählt nur die diskrete Bilanz. Dann ist auch der Vergleich mit den Projektzielen offen.

Die direkte Querkraft ist im Dreieck divergenzfrei. Bei Q* gilt `Fläche(T) · div Q* = −Σ(pᵢ + rᵢ)`. Aus der Flussbilanz folgt für das direkte Feld `ΔQ = Kanten + Lastgrenze + weitere Anteile`. Für `ΔQ*` kommen Fläche und Projektion hinzu. STRUCT bildet die Differenz auf der linken Seite durch direkte Randintegration und die Summe auf der rechten Seite aus den ursprünglichen FE-Kanten und Lastanteilen. Ein unzulässiger Rechenrest stoppt die Auswertung. Ein kleiner Rechenrest kann auch bei einer erheblichen Differenz ΔQ auftreten.

`boundaryField.members[id].shearBalance` enthält die beiden Differenzen, die Beiträge und die Rechenreste. Unter `largestEdges` stehen bis zu vier Kanten mit dem größten absoluten Beitrag zu ΔQ* und bis zu vier weitere mit dem größten verbleibenden Beitrag zu ΔQ. Die Summe aller übrigen Beiträge ist separat enthalten. Beim Netzwechsel sind die Endpunkte im Gebäude entscheidend. Knotennummern gelten jeweils nur innerhalb eines Netzes.

Eine Rechenprobe erfasst auf einer 2 m breiten Kragplatte einen 84 cm langen Streifen mit 6 kN/m². Seine obere Grenze fällt mit einer Streckenlast von 2 bis 4 kN/m zusammen. Das integrierte innere Feld ergibt für die Flächenlast 10,08 kN. Die Bilanz verändert sich beim Einschluss der Linienlast um genau 6 kN. Die Kantenanteile weisen den entsprechenden Sprung aus. Dieser Unterschied ist kein Netzfehler.

## Gegenrechnung des Beispielhauses

Das Programm [Anschlussvergleich.py](../Werkzeuge/Anschlussvergleich.py) benötigt Python ab 3.10 mit NumPy ab 1.24. Es wertet ausschließlich die beschriebenen synthetischen Testprojekte aus. Das Prüfprogramm ist keine Laufzeitabhängigkeit von STRUCT. Für ein anderes Gebäude sind eigene unabhängige Last-, Lager- und Geometrieannahmen zu prüfen.

Aus dem Repository mit einem Ordner bereits erzeugter Rechendaten

```powershell
$env:STRUCT_GEGENRECHNUNG = "Haus-Anschlussraum"
$env:STRUCT_FOLGENETZ = "0"
python Werkzeuge/Anschlussvergleich.py "Pfad zum Beispielordner"
$env:STRUCT_FOLGENETZ = "1"
python Werkzeuge/Anschlussvergleich.py "Pfad zum Beispielordner"
```

Die Dateien müssen nach dem Muster `Haus-Anschlussraum-Rechendaten.json` vorliegen. Weitere mögliche Namen sind `Haus-Anschluss-Plus`, `Haus-Anschluss-Standard`, `Haus-Wandfuss`, `Haus-Anschluss-Folge` und `Haus-Punkt-Folge` sowie `Haus-Raumgrenze` und `Haus-Raumfolge`. Ohne Angabe eines Namens werden alle acht Hausfälle im Ordner erwartet. Die feinste Stufe hat 75.904 Dreiecke. Für die Textdateien und die Lösung muss ausreichend Arbeitsspeicher verfügbar sein.

Die Kontrolle baut aus Geometrie, Material, Lasten und Lagern eigene Gleichungen für G, Q und QN auf. Die Kombinationen verwenden die dokumentierten Faktoren desselben synthetischen Projekts. Für die innere Rotation werden die zusätzlichen Unbekannten, die sechs Bindungspunkte und eine Quadratur bis zum vierten Grad explizit ausgewertet. Das reguläre feinere Netz wird durch eine eigene Halbierung erzeugt. Für die lokale Verdichtung dient der exportierte Netzstand als gemeinsame Geometrie. Das lokale Vergleichsprogramm übernimmt keine Steifigkeitsmatrix und keine Verschiebungen aus der FEM.

[Schubspur.py](../Werkzeuge/Schubspur.py) löst die Knotensterne über ein gewichtetes Ausgleichsproblem mit Nebenbedingungen. [Raumkontrolle.py](../Werkzeuge/Raumkontrolle.py) integriert die Lasten der Platten, die Bettung und die rechteckigen Lagerflächen und bestimmt die Schnittgeraden der sechs Testvolumen aus den Ebenengleichungen. Zur Kontrolle der Kantenanteile unterteilt es die Kanten an allen Grenzübertritten und verwendet pro Abschnitt zwei Gaußpunkte. [Wegvergleich.py](../Werkzeuge/Wegvergleich.py) bestimmt die stückweise linearen Durchbiegungen zwischen den wirklichen Abschnittsenden sowie Relativwege, Geschossverschiebungen und Drehanteile der Bezugsplatte.

Für den direkten Vergleich beider Netze aus derselben Datei dient [Wegfelder.py](../Werkzeuge/Wegfelder.py). Es rechnet beide Netze erneut und prüft je Schale, Fall und Ort die Verschiebungsvektoren, Q und Q*. Es verwendet für die Integrale der Quadratwerte die drei Kantenmitten der gemeinsamen Teilflächen und kontrolliert die Vektoren am Ort der größten Differenz. Die Zahlen in den Ausgaben sind die absoluten Unterschiede zur Anwendung. `STRUCT_FOLGENETZ` wird in diesem Aufruf nicht benötigt.

```powershell
$env:STRUCT_GEGENRECHNUNG = "Haus-Anschlussraum"
python Werkzeuge/Wegfelder.py "Pfad zum Beispielordner"
```

Beide Implementierungen verwenden dasselbe mechanische Modell. Die Gegenrechnung kann Rechen- und Übertragungsfehler entdecken. Sie entscheidet nicht, ob die reale Gründung, die Nachgiebigkeit der Anschlüsse, die Rissbildung, die Lastkombinationen oder die Bauzustände zutreffend modelliert sind.

### Die ursprüngliche Abweichung direkt aus den Kraftanteilen prüfen

Die Ausgangsuntersuchung verwendet den synthetischen PLAN-Stand zusammen mit `Haus-Netzvergleich.json`. Der gesonderte Regressionstest `schub_am_wandfuss` berechnet vier vollständige Netze mit den Zielweiten 0,75, 0,60, 0,50 und 0,42 m. Sein Ausgabeordner muss neu oder leer sein. Für den Test `STRUCT_HAUS_PROBE` auf den Ordner mit `Haus.kplan` und dem ursprünglichen Entwurf setzen, `STRUCT_PROBE_AUSGABE` auf den Ausgabeordner und `STRUCT_HAUS_NEU` für diesen Aufruf frei lassen. Die vier Dateien `Haus-0.75.json` bis `Haus-0.42.json` enthalten die Elementkräfte der Wand im Fall `ULS_STR-008` und die tiefste Stelle im Fall `SLS_CHAR-019`.

```powershell
python Werkzeuge/Wandspitze.py "Ordner der vier Ausgaben"
```

[Wandspitze.py](../Werkzeuge/Wandspitze.py) berechnet die Querkraft je Dreieck aus der virtuellen Arbeit an den beiden linearen Verschiebungsfeldern X und Z der Wand. Die mittlere Querkraft ergibt sich komponentenweise aus `Σ xᵢ Fᵢ / A` bzw. `Σ zᵢ Fᵢ / A`. Die Summe der drei Normalkräfte senkrecht zur Elementebene muss dazu null sein. Das Prüfprogramm gleicht die Werte mit der FEM ab und prüft unabhängig die Summen an den Knoten des Wandfußes. Es schneidet die festen 0,144 m² mit jedem Dreieck, integriert den affinen Verlauf anhand der Drehungen und bildet erst nach dem Mitteln den Betrag. Eine konstante Verwendung der Elementmittelwerte gäbe bei 0,60 m Zielweite 454,401 statt 453,349 kN/m.

Im ersten Verfeinerungsschritt ändern sich die Kraft des maßgebenden Dreiecks am Eckknoten um −3,95 %, die Länge seiner gegenüberliegenden Kante um −24,65 % und der Betrag des mittleren Schubvektors der festen Fläche um −17,90 %. Am ganzen Wandfuß beträgt die Änderung +6,51 %. Die +35,16 % betreffen ausschließlich die Spitze an wechselnden Elementmitten.

### Einen Freischnitt in neun Netzen vergleichen

In `Haus-Anschluss-Plus` und `Haus-Anschluss-Folge` stehen dieselben sechs Kontrollräume wie in `Haus-Anschlussraum`. Die ersten beiden Entwürfe folgen einer gleichmäßigen Netzreihe mit 4.744, 18.976 und 75.904 Dreiecken. Der dritte verdichtet die Schalen um die Wandfußlinie auf insgesamt 8.320 und 17.218 Dreiecke. Alle fünf Netze verwenden dieselbe Schalenformulierung mit innerer Rotation und dieselben beiden rechnerisch zugfesten Auflagerflächen am Anbau. Der zusätzliche Vergleich mit starren Punkten im ersten Entwurf bleibt gesondert.

```powershell
python Werkzeuge/Raumnetze.py "Pfad zum Beispielordner" "neue-Tabelle.csv"
python Werkzeuge/Schnittweite.py "Pfad zum Beispielordner" "neue-Aufloesung.csv"
```

[Raumnetze.py](../Werkzeuge/Raumnetze.py) wertet diese drei Rechenausgaben sowie `Haus-Raumgrenze` und `Haus-Raumfolge` aus. Bei den beiden ergänzenden Entwürfen werden auch die Volumen beider 72-cm-Räume mit 18 cm Zugabe auf jeder Seite verfeinert. Die 18 cm sind eine frei gewählte Prüfannahme. Im zweiten dieser Entwürfe wird das übrige Gebäude ebenfalls halbiert. Dafür fällt je eine örtliche Stufe weg. Die angestrebte absolute Teilung in den beiden Ecken bleibt damit gleich. Die CSV-Datei ist optional. Das Programm prüft Quelle, Modell, Fallliste, Faktoren, Lage und Bezugsachsen. Die zweimal gerechnete gemeinsame Netzstufe muss die gleichen Schnittwirkungen liefern. Die Tabelle enthält neun Paare mit allen 27 Lastzuständen, sechs Räumen, je drei Schalen und drei Auswertungen. Q ist die Projektion der Kraft auf die Schalennormale, also kein zusätzlicher unabhängiger Freiheitsgrad. Neben den drei Netzschritten steht der Vergleich zwischen gleichmäßiger und örtlicher Verfeinerung. Aus diesem Vergleich lässt sich keine Konvergenzordnung ableiten. Die Dreieckszahl im gesamten Haus allein sagt wenig über die Kantenlängen am gewählten Anschluss aus.

[Schnittweite.py](../Werkzeuge/Schnittweite.py) bildet aus den beiden Dreiecksnetzen je Schale die Geraden mit jeder Kastenseite und wertet die Flächenkoordinaten aus. Die aus der tatsächlichen Geometrie ermittelten Intervalle werden paarweise verschnitten. Die Schnittstücke oder Elementpaare von STRUCT gehen nicht in die Ermittlung ein. Erst der anschließende Abgleich liest die Längen und kritischen Fundstellen aus der Ausgabe.

Der Vergleich ergibt bei `Haus-Anschlussraum` 22 von 42 vollständig feiner erfassten Seiten. Gezählt wird jede tatsächlich geschnittene Kombination aus Schale, Raum und lokaler Kastenseite. Die Anteile nach Länge sind davon getrennt. Bei 36 cm werden an beiden Wandenden 100 % feiner, bei 54 cm noch 86,28 % an A und 92,31 % an B. Bei 72 cm sind es 34,10 % an A und 41,40 % an B. In `Haus-Raumgrenze` und `Haus-Raumfolge` werden alle 42 Seiten auf der ganzen Länge feiner. Das größte Verhältnis der projizierten Elementbreiten Kontrollnetz zu Grundnetz ist dort jeweils rund 0,500000. Die CSV-Spalte **Seite** enthält beispielsweise „Seite +X“ in der lokalen Kastenbasis.

### Welche Bereiche im synthetischen Haus offen bleiben

Im Entwurf `Haus-Anschlussraum` umfasst das feiner aufgelöste Netz 17.218 Dreiecke. Für `ULS_STR-008` mit 1,35 G und 1,50 Q hat die korrigierte Knotenbilanz der sechs Räume je Kraftkomponente weniger als 0,001 kN Rest. Die nachstehende Gegenüberstellung prüft eine andere Frage. Wie gut stimmen die Feldintegrale auf den tatsächlichen Raumgrenzen mit den Kräften und Momenten der Knotenbilanz überein?

| Wandende | Abstand ab Ecke | Q* der Wand minus Knotenbilanz | Über dem Vergleichsziel |
| --- | ---: | ---: | ---: |
| A | 36 cm | +7,709 kN | 4 von 54 |
| A | 54 cm | +6,061 kN | 4 von 54 |
| A | 72 cm | +8,045 kN | 19 von 54 |
| B | 36 cm | +1,087 kN | 0 von 54 |
| B | 54 cm | +1,314 kN | 0 von 54 |
| B | 72 cm | +2,411 kN | 8 von 54 |

Die dritte Spalte betrifft nur die Wand A–B mit der Endkennung `8f09`. Die letzte Spalte zählt die Vergleiche des gesamten jeweiligen Raums. 35 von 324 liegen über den im Beispiel gewählten Zielen. Die Zahlen beziehen sich ausschließlich auf diese Kombination und diese Netzstufe. Aus den beiden Nullen folgt keine Freigabe.

Im Raum A mit 72 cm liefert die Wand −93,079 kN aus der Knotenbilanz, −83,305 kN aus dem direkten Feld und −85,033 kN aus Q*. Die Differenz von +8,045 kN zwischen Q* und Knotenbilanz entfällt hier vollständig auf die andere Gewichtung der angeschnittenen Kanten. Die Projektion und die Lastanteile tragen in diesem Fall zusammen weniger als 0,001 kN bei. Der Rest der Zerlegung liegt unter 0,001 kN. Die Werte sind bereits gewichtet. Die Differenz ist keine zusätzliche Last.

### Welche Abweichungen nach der zusätzlichen Verdichtung bleiben

Die kombinierte Belastung `ULS_STR-008` bleibt gleich. Die nachstehende Querkraft ist die über die geschnittenen Teile der **Wand 8f09** übertragene Kraft in ihrer lokalen Normalenrichtung am Freischnitt A mit 72 cm Halbmaß. Angegeben ist jeweils das Kontrollnetz. Die letzte Spalte zählt für alle sechs Freischnitte gemeinsam, wie oft eine Feldgröße von der jeweiligen Bilanz um mehr als das gesetzte Ziel abweicht.

| Verdichtung | Dreiecke Grundnetz → Kontrolle | Bilanz kN | Q direkt kN | Q* kN | Q* − Bilanz kN | Über Ziel |
|---|---:|---:|---:|---:|---:|---:|
| Fußlinie | 8.320 → 17.218 | −93,079 | −83,305 | −85,033 | +8,045 | 35 / 324 |
| Beide Anschlussräume zusätzlich | 9.872 → 23.352 | −86,265 | −82,402 | −81,633 | +4,632 | 19 / 324 |
| Auch das restliche Haus feiner | 24.544 → 39.488 | −86,276 | −82,335 | −81,566 | +4,709 | 19 / 324 |

Die Differenzen beruhen auf ungerundeten Werten. Nach der zusätzlichen Verdichtung ändern sich die Kraft aus der Knotenbilanz am 72-cm-Rand um −0,0103 kN und Q* um +0,0668 kN, wenn das Netz im übrigen Gebäude feiner wird. Das ist eine Aussage über diese eine Stelle. Im selben Schritt ändert sich der tiefste Punkt des gesamten Gebäudes in `SLS_CHAR-019` von −8,294 auf −8,418 mm. Für die Verformung des ganzen Gebäudes bleiben die gleichmäßig verfeinerten Netze wichtig.

Im Vergleich **innerhalb** jedes Kontrollnetzes gibt es 27 Lastzustände × 6 Räume × 3 Schalen × 2 Auswertungen = 972 Prüfungen der Schubresultierenden. Verglichen wird jeweils die Differenz zur Knotenbilanz mit 2 kN zuzüglich 5 % des größeren Betrags. Bei ausschließlicher Verdichtung um die Fußlinie liegen 56 darüber. Bei den beiden ergänzenden Varianten liegt keine darüber. Das Verhältnis von Abweichung zu Ziel erreicht dort 0,876 bzw. 0,877, jeweils bei `ULS_STR-008` an Wand 8f09 im 36-cm-Raum A. Der Vergleich betrifft eine Kraft auf einer definierten Schnittlinie. Er liefert keine Schranke für die lokale Spannung und keinen Nachweis der Netzkonvergenz.

Die 19 offenen Vergleiche je ergänzender Variante in `ULS_STR-008` liegen alle am Wandende A. Neun betreffen die globalen Summen, acht die Querwand 8f08 und zwei das Moment My der Wand 8f09. Im 36-cm-Raum weicht beispielsweise die direkte Summe Fz bei `Haus-Raumgrenze` um 7,691 kN vom Bilanzwert −37,857 kN ab. Das Ziel dafür beträgt 3,893 kN. Die Schubrekonstruktion ersetzt nur die Querkraftanteile. Sie verändert die in der Schalenebene wirkenden Kräfte nicht. Daher können dieselben Komponenten in beiden Auswertungen offen bleiben. Über alle 27 Lastzustände bleiben 246 bzw. 248 von je 7.776 Vergleichen der globalen Kräfte und Momente über Ziel. Die Zählung umfasst je Raum die sechs Komponenten für drei Bauteile sowie deren Summe für beide Auswertungen. Mehrere Einträge können auf dieselbe physische Ursache zurückgehen.

### Wie stark die Netzverteilung selbst wirkt

Im Vergleich **zwischen** je zwei Netzen werden für die 27 Lastzustände, sechs Räume und drei Schalen die drei Verfahren einzeln verfolgt. Es gibt also pro Netzpaar 486 Werte je Verfahren, zusammen 1.458. Die folgende Tabelle nennt die Zahl der Unterschiede in Q über dem numerischen Vergleichsziel. Sie lässt sich mit `Raumnetze.py` aus den Rechendaten reproduzieren.

| Dreiecke beider Netze | Knotenbilanz | Direkte Integration | Integration mit Q* |
|---|---:|---:|---:|
| 18.976 → 75.904 gleichmäßig | 155 | 225 | 52 |
| 9.872 → 23.352 mit Raumverdichtung | 0 | 0 | 0 |
| 24.544 → 39.488 mit feinerem Haus | 0 | 0 | 0 |
| 23.352 → 39.488 bei gleicher örtlicher Zielteilung | 0 | 0 | 0 |
| 75.904 gleichmäßig → 39.488 örtlich | 100 | 91 | 0 |

Der letzte Vergleich verwendet unterschiedliche Netzverteilungen. Obwohl das erste Netz insgesamt mehr Dreiecke hat, ist es an den Anschlüssen gröber. Die größte absolute Änderung von Q* beträgt 3,020 kN. Die direkten Schubkräfte ändern sich um bis zu 17,613 kN und die Knotenbilanzen um bis zu 13,973 kN. Die Maxima liegen nicht zwingend am selben Ort. Bei keinem der 486 Q*-Vergleiche ist in diesem Netzpaar das Ziel überschritten. Der Unterschied zu den anderen Ansätzen bleibt als Befund erhalten. Ein einzelnes Verfahren oder die Wahl des günstigeren Werts ersetzt die fachliche Prüfung der Lastabtragung nicht.

### Wie beide Seiten einer Kante getrennt bleiben

Die Koordinaten der FE-Knoten liegen auf einem Nanometerraster. Beim Halbieren einer Kante kann ein Punkt nach Rundung um einen halben Rasterschritt je Koordinate von der ursprünglichen Geraden abweichen. Schubkräfte benachbarter Dreiecke dürfen an einer Kante verschieden sein. Wird ein Rundungsstreifen als Überlappungsfläche gewertet, kann ein völlig anderes Paar die größte Änderung bestimmen, selbst wenn der Flächenmittelwert praktisch unverändert bleibt.

Die Anwendung prüft daher die Trennkanten beider Dreiecke mit 2 nm Abstandstoleranz und kontrolliert die Flächendeckung je Element auf beiden Netzen. Die getrennte Rechnung in `Wegfelder.py` verwendet die Projektion auf alle sechs Kantennormalen mit der aus der Rasterung folgenden maximalen relativen Lageabweichung von √3 nm. Eine echte Überdeckung von 1 µm bleibt im Prüffall erhalten. Die Dreiecksnummern können voneinander abweichen. Die Gegenrechnung ordnet jede Fläche über ihre Bauteilkennung und alle drei Eckpunkte eindeutig zu. Sie prüft beide Elementkennungen sowie die beiden Vektoren an der tatsächlichen Fundstelle.

Für die synthetische EG-Platte `E.03` im Eigenlastfall G von `Haus-Anschluss-Standard` ergeben sich 664 Teilflächen und 103,599 kN/m als größte Änderung von Q bei (15,75 / 2,15 / −0,22) m. Das Elementpaar 4742 und 18969 ist ab null gezählt. Der frühere Wert von 149,091 kN/m verglich die falschen Ufer. Diese Korrektur betrifft die Auswertung zweier Netze. Die ursprüngliche Änderung von 35,16 % am Wandfuß hat eine andere Ursache und bleibt reproduzierbar.
