# Vom Raum zur Schnittgröße

Der Lastmanager ist Teil des Tragwerks. Du erreichst ihn mit **Q**, über die Suche oder beim Öffnen mit `--bereich lastmanager`. Die Fachdatei enthält die Eingaben, die übernommenen Lasten und die Zuordnung zum Gebäude. Eine geöffnete PLAN-Datei bleibt unverändert.

## Einen Gebäudelauf vorbereiten

In der **Übersicht** lassen sich PLAN-Räume und Schichtdicken suchen. STRUCT schlägt geeignete tragende Platten über die tatsächliche Überschneidung vor. Bei mehreren getrennten Empfängerflächen werden die einzelnen Teilflächen bilanziert. Vorschläge, fehlende Konturen und Konflikte zuerst prüfen. Bestehende Eingaben bleiben erhalten. Die Übernahme ins Lastbuch ist ein eigener Schritt.

Aus erfassten Materialien und Nutzungen kannst du ergänzende Regeln für Geschosse und Schichtaufbauten ableiten. Vor der Übernahme zeigt STRUCT die Zuordnung je Raum. Eine Regel ergänzt ausschließlich freie Eingabefelder. Eine vorhandene Raumzuordnung änderst du am einzelnen Raum. Bei vollständiger raumweiser Erfassung sind fehlende Nutzung und fehlender Aufbau zu ergänzen oder je Raum zu begründen.

Eine konzentrierte Nutzlast Qk lässt sich als Reihe einzelner alternativer Stellungen prüfen. Lage, Rasterabstand, Aufstandsfläche und die tatsächlich in Frage kommenden Empfänger kontrollieren. Der Vorschlag führt ausgeschiedene Stellungen gesondert. Ein Punkt auf einer Öffnung oder eine unvollständige Aufstandsfläche ist keine zulässige Position. Die Stellungen entstehen erst durch Übernahme. Änderungen der Geometrie oder Quelle verlangen eine neue Prüfung.

Über **Faktoren und Ausschlüsse vorbereiten** lassen sich die zugehörigen Einwirkungen aus der nachgewiesenen Kategorie ableiten. Prüfe die Ausschlüsse gegenüber der Flächenbelegung derselben Tragfläche, anderen Stellungen und bereits manuell eingegebenen Lasten. Ein endliches Raster garantiert kein Extremum zwischen den erfassten Positionen. Bei vielen Räumen nur fachlich sinnvolle, begründete Laststellungen aufnehmen und die Fallzahl beachten.

**Erdbeben** bietet die [gesonderte horizontale Ersatzkraftberechnung](Erdbeben.md). Im [Gebäudebericht](Bauwerkspruefung.md) bleiben Basisfälle, STR, einzelne GZG-Familien und seismische Fälle getrennt.

1. Prüfe, welche Körper tragen, ersetzt sind oder als nichttragende Teile zusätzliche Lasten verursachen. Ordne Geometrie, Material, Steifigkeit, Mittellage, Öffnungen und Endgelenke zu. Lege Lager und bei Bedarf Versatzarme an. Ein direkter Anschluss im Netz überträgt die im Modell gekoppelten Freiheitsgrade. Ein nachgiebiger, gleitender oder gelenkiger Bauanschluss muss dazu passen.
2. Öffne **Lastmanager → Übersicht** und lege ein Lastbuch an. Hinterlege unter **Lastbilanz** das Projektland, die maßgebenden Ausgaben und die Grundlage der Zuordnung. Prüfe bestehende G- und Q-Fälle aus PLAN. Für frei gesetzte Einzel-, Linien- und Flächenlasten öffne **Einzellasten**. Für zusammengehörige Nutz-, Wind- und Schneelasten siehe [Laststellungen, Wetter und Erdbeben](Lastbilder.md).
3. Unter **Eigengewicht** wählst du die betroffenen Teile aus. Die Rechnung verwendet die Wichte am Bauteil. Für gerade Stäbe zählt die Fläche des tatsächlich eingesetzten Querschnitts mal Länge, für Platten und Wände die Nettofläche mal Dicke. Gekrümmte Bauteile werden über ihre Segmente summiert. Ein eigenes Eigengewicht pro Bauteil darf nur einmal vorkommen. Fugen, Knotenüberdeckungen und über die Bauteilhöhe begrenzte Wandgewichte sind getrennt zu prüfen.
4. Lege unter **Aufbauten** die Schichten oberhalb der tragenden Decke an. Dicke in mm mal Wichte in kN/m³ geteilt durch 1000 ergibt den Beitrag in kN/m². Alternativ gibst du das Flächengewicht direkt an. Bei einer geneigten Decke muss feststehen, ob die Gewichtsangabe je Quadratmeter Grundriss oder je Quadratmeter geneigter Fläche gilt.
5. Lege unter **Nutzung** die Kategorie, den Basisfall, die charakteristische Flächenlast qk und gegebenenfalls die örtliche Einzellast Qk an. Erfasse Anwendungsbedingungen und Quellen. Eine Nutzung im PLAN-Raumbuch ist ein Hinweis. Die Lastkategorie wählt die bearbeitende Person.
6. Unter **Räume** lassen sich eindeutige Innenkonturen aus PLAN übernehmen, eigene Polygone eingeben oder Räume aus der gewählten Platte ableiten. Vergleiche Nummer, Ebene, Kontur und lastaufnehmende Fläche. Weise Aufbauten und Nutzung einzeln oder mehreren markierten Räumen zu. Zusätzliche Lasten können über die ganze Fläche, ein Teilpolygon, eine gedrehte Aufstandsfläche oder an einem Einzelpunkt wirken. Für eine andere Laststellung einen eigenen Basisfall vergeben.
7. Kontrolliere **Lastbilanz** und den räumlichen Lastansatz. Pauschale Lasten lassen sich einzeln zurückstellen und wieder einsetzen. Die bisherige Eingabe bleibt im Entwurf nachvollziehbar. Dokumentiere zusätzliche Flächenlasten, Abzüge, Aussparungen, Restflächen und begründete Ausnahmen. Übernimm die Lasten ausdrücklich.
8. Ordne unter **Kombinationen** die Einwirkungen, nationalen Werte und Verträglichkeiten zu. Automatisch vorgeschlagene G/Q-Zuordnungen und Ausschlüsse des Lastbuchs gelten erst nach Übernahme. Prüfe, welche Stellungen zusammen, unabhängig oder alternativ wirken. Ohne Klassifizierung bleiben Basisfälle und freie Kombinationen getrennt von den Bemessungsfamilien.
9. Unter **FEM** stehen die offenen Eingaben. Prüfe die Lagerwege, Netzqualität und tatsächliche Kopplung. Nach fachlicher Kontrolle und Eintrag der Prüfperson kannst du den Stand bestätigen und das Gesamtgebäude rechnen. Bei einer Änderung verliert der bisherige Lauf seine Gültigkeit. Ein Geschossfilter grenzt nur die Ansicht ein.
10. Unter **Ergebnisse** die Familie auswählen. Ein Klick auf Minimum oder Maximum zeigt das Bauteil, die Position und den wirklichen Fall in 3D. Bei Verformungen zwischen Stabenden sind die absolute Bewegung und der Abstand zur verschobenen Sehne getrennt ausgewiesen. Beim Sprung aus der Sehnentabelle stellt das Bild die absolute Verformung dar.

## Konstruktion aus PLAN übernehmen

**Aufbauten → Dicken aus PLAN übernehmen** liest bei einer Geschossplatte den Belag und Estrich sowie die restliche Dämmdicke aus der Gesamtaufbauhöhe. Bei eindeutigem BIM-12-Schichtaufbau berücksichtigt der Vorschlag die zusätzlichen Lagen außerhalb der Tragschicht. Unterschiedliche Schichtöffnungen, Gefälle, besondere Ränder und mehrere Tragschichten verlangen eine manuelle Zuordnung. Belege die Wichten oder direkte Gewichtsangaben. Andere Dicken und Empfänger erfordern eine Begründung. Nach einer Änderung in PLAN lässt sich die Quelle neu verknüpfen, eigene Gewichtswerte bleiben zur Kontrolle erhalten.

Liegt ein geschlossener Anbau außerhalb der PLAN-Geschossplatte, fehlt dem Raum zunächst ein Empfänger. Unter **Räume → Keine passende Platte vorhanden?** kann die Wandachse eine zusätzliche lokale Fläche vorschlagen. Vergleiche ihre Kontur, Höhenlage, Abmessungen, Material und Steifigkeit mit der tatsächlichen Konstruktion. Der Vorschlag ist gesperrt, wenn er eine vorhandene Platte überdeckt. Zusätzliche Öffnungen und Lager sind selbst zu modellieren. Die örtliche Ergänzung bleibt im Fachentwurf als solche erkennbar. Sie trägt eine offene Annahme bis zur ausdrücklichen Bearbeitung.

Mit `--3d raeume` startet die Raumansicht bildfüllend im Arbeitsbereich. Mit `--bereich lastmanager --3d raeume` öffnet sich die Fachmaske darunter. **Räume** wechselt zwischen der farbigen Nutzungskarte und den Basisfällen. Zunächst sind nur die belegten Platten sichtbar. **Kontext** blendet die übrige Konstruktion ein. Die Legende ordnet den Farben die Nutzungen zu. Über die Raumnummer und die Eigenschaften bleibt die Zuordnung auch bei gleichen Farben eindeutig. Einen Raum oder eine übernommene Last anklicken, um die zugehörigen Eingaben aufzurufen.

### Bisherige Lasten abgleichen

Nur nach unten gerichtete, gleichmäßig aufgebrachte Flächenansätze in globaler Z-Richtung lassen sich für einen Raumansatz zurückstellen. Bei einer schrägen Last müssen auch die anderen Komponenten beurteilt werden. Der Lastmanager fordert für die Umstellung eine Begründung und eine aktuelle Raumzuweisung zur Platte. In der Lastbilanz und im Druckbericht stehen die ersetzten Ansätze mit Originalfall, Quelle und dem Vergleichswert für die heutige volle Nettofläche. Die neuen Summen je Fall und Platte enthalten ausschließlich die Raumzuweisungen. Laststellungen können einander ausschließen. Eigengewicht, separate Lasten und Lagerreaktionen stehen in der Gesamtbilanz.

Bei einem direkt aus PLAN abgeleiteten Aufbau führt jede zugehörige Raumlast auf der Originalplatte die physische Quellenkennung mit. Auf anderen Empfängern bleibt der Aufbau eine begründungspflichtige Vorlage. Ein zweiter pauschaler Flächenansatz aus demselben separaten Aufbaukörper darf auf der ursprünglichen Platte nicht parallel aktiv bleiben.

## Von der Lastfläche ins Netz

Die Räume verwenden horizontale Konturen in Metern. Das Programm schneidet jede Fläche mit der Mittelfläche der gewählten Tragplatte und lässt deren Öffnungen aus. Für eine ebene Platte ist ein Neigungswinkel bis 60° zur Horizontalen zulässig. Zusammenhängende Räume können mehrere getrennte Empfänger haben. Überlappende Empfänger einer Fläche und doppelte Belegungen auf derselben Platte werden gesperrt.

Die Schnittpolygone der projizierten FE-Dreiecke werden in Teildreiecke zerlegt. Bei konstanter Last ist das Integral einer linearen Formfunktion gleich Fläche mal Funktionswert im Schwerpunkt. Diese Gewichte verteilen die Last auf die FE-Knoten. Die Summe der Gewichte und das erste Moment werden gegen eine gesondert berechnete Flächenbilanz geprüft. Flächenparalleles Gewicht wird mit dem Betrag der vertikalen Richtungskomponente der Flächennormalen auf den Grundriss umgerechnet. Die Schwerkraft zeigt in globaler Richtung −Z.

Eine Einzelkraft verlangt genau einen Empfänger und erzeugt einen Knoten im Gesamtmodell. Eine angegebene Kontaktfläche muss vollständig aufliegen. Der örtliche Spannungsverlauf an einer Punktlast, einem Lager oder unter einer sehr kleinen Kontaktfläche hängt von Netz und Idealisierung ab. Ein korrektes Gesamtmoment belegt weder die örtliche Tragfähigkeit noch die Konvergenz. Die Zielweite ist zu variieren und die relevante Größe mit dem feineren Netz zu vergleichen.

## Anwendungsbereich und Quellen

Für die deutschen Kategorien der ersten Normgeneration gelten die im [Einwirkungskatalog](Einwirkung.md) dokumentierten Einschränkungen. Die örtliche Prüflast Qk nach Tabelle 6.1DE, Fußnote e, wirkt im betreffenden Nachweis getrennt von qk. Das Lastbuch verwendet für diesen Tabellenansatz eine Kontaktfläche von 50 × 50 mm. Weitere reale Maschinen- oder Einzellasten sind getrennt einzugeben. Die zugehörigen Primärquellen sind der [veröffentlichte Normtext in Niedersachsen, Seite 177](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=177) und die [Änderung A1 bei DIN Media](https://www.dinmedia.de/de/norm/din-en-1991-1-1-na-a1/230111919). Die Geltung am Standort und die maßgebende Ausgabe sind im Projekt zu prüfen.

Für Österreich beschreibt [Austrian Standards die ÖNORM B 1991-1-1](https://www.austrian-standards.at/de/shop/onorm-b-1991-1-1-2020-12-01~p2557478). Die österreichischen Suchgruppen enthalten keine vorgegebenen deutschen Lastwerte. Hinterlege die projektbezogene Unterkategorie, Lasten, Aufstandsfläche und Fundstelle aus der maßgebenden österreichischen Grundlage. Die Lastfälle einer lokalen Qk-Prüfung sind von der Massenermittlung für [Erdbeben](Erdbeben.md) ausgeschlossen. Die [räumliche Spektralrechnung](Bebenraum.md) bleibt eine eigene Auswertung.

## Rechenstand und Ausgabe

Die besondere Lastverteilung wird bei jedem Vernetzen neu aufgebaut. Geänderte Konturen, Quellen, Empfänger oder übernommene Zeilen erfordern eine neue Lastbilanz. Eine andere PLAN-Revision erfordert zusätzlich den Raumabgleich. Das Programm darf eine offene Zuordnung weder als leere Last noch als unveränderte Belegung fortschreiben.

Im JSON-Bericht stehen `system.raumlasten` für die Originaleingaben, `loadManager` für die geprüfte Bilanz und `buildingResponse` für die Extrema je Familie. `loadIndices` verweist nullbasiert auf `system.lasten`. Kräfte und Momente im Gesamtmodell sind vorzeichenbehaftet. Die Gewichtsangaben im Lastbuch sind nach unten positiv. Der Druckbericht enthält die maßgebenden Zeilen mit Raum, Lastempfänger, Ansatz, Fall und Ort.

### Lastplan je Geschoss

`loadManager.floorPlans` enthält die Konturen der tatsächlich belasteten Platten mit den Öffnungen und Versätzen. Die nullbasierten Raum- und Zusatzlastindizes verweisen auf die Eingaben im Lastbuch. Bei einer PLAN-Zeichnung zeigt die positive Y-Achse nach unten, bei einer eigenständigen Eingabe nach oben. Der Planmaßstab gilt in der horizontalen Projektion.

Der Druckbericht färbt die aufliegenden Raumanteile nach Nutzung genau wie die 3D-Raumkarte. Graue Plattenanteile können Eigengewicht oder separat dokumentierte Lasten tragen. Rote Umrisse zeigen Teil- und Aufstandsflächen, rote Punkte die Kraftangriffspunkte oder die Mittelpunkte der Aufstandsflächen. Die Symbole sind zur Lesbarkeit vergrößert. Alternative Laststellungen erscheinen im selben Plan. Welche davon gleichzeitig wirken, steht bei den Faktoren der jeweiligen Kombination.

### Schnittgrößen und Verformungen

Stabkräfte folgen dem positiven x-Ufer. An Zwischenknoten bleiben die Grenzwerte beider Seiten erhalten. Bei linearen geraden Stäben werden belegbare innere Momentenextrema und Verformungen aus den Endkräften, den tatsächlichen Streckenlasten, den Steifigkeiten und den Knotenwegen ausgewertet. Für die Verformung werden außerdem die Nullstellen der Ableitungen der Komponenten und des quadrierten Betrags gesucht. Bei fehlender gültiger Rekonstruktion sind nur Endkräfte beziehungsweise Knotenwege verfügbar. Die Schalenwerte gelten in den lokalen Elementachsen, jeweils in der Elementmitte. Extremwerte unterschiedlicher Fälle, Stationen oder lokaler Achsen ergeben keinen gleichzeitigen Bemessungsvektor.

Für die lokalen Querkraftfelder stehen ergänzend die Eckwerte des affinen Felds und [Kontrollschnitte im Gesamtmodell](Bauwerkspruefung.md) zur Verfügung. Beim [Erdbeben](Erdbeben.md) bleibt die statische Lastfallrechnung von der statistischen Spektralüberlagerung getrennt.

Die Auswertung prüft die Antwort des angesetzten Modells. Die Tragwerksidealisierung, die Einwirkungen, Steifigkeitsannahmen, Rissbildung, Zeitabhängigkeit, Bauzustände und Materialnachweise sind gesondert zu beurteilen. Eine Bestätigung des Eingabestands erteilt keine Bemessungs- oder Ausführungsfreigabe.
