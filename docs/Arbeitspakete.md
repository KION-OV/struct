# Arbeitspakete für KIONOV.struct

Die folgenden Pakete beschreiben den geplanten Ausbau. Ein Paket bleibt offen, bis sein Abnahmekriterium an der integrierten Anwendung geprüft wurde.

Der [Fachstand](Fachstand.md) trennt den ausführbaren Umfang von den offenen Abnahmepunkten.

## Erstes Entwicklungsziel

Einen typisierten Übergabevertrag für alle tragenden Bauteile ergänzen. Pro Bauteil Herkunft, Exzentrizitäten, Material, Verbindungen und ungeklärte Annahmen zeigen. Bei einer offenen Zuordnung die Berechnung sperren.

## STRUCT-01 · PLAN-Gesamtmodell und Bilanz der Objekte

Alle Gebäudeteile einschließlich Untergeschossen, Tragwänden, Decken, Dach und Gründung einlesen. Geometrie in m normalisieren und jede physische ID als tragend, nichttragend, offen oder ersetzt klassifizieren.

**Abnahme**

Kein Objekt verschwindet. Ein nicht behandelter tragender Körper verhindert die Bezeichnung „Gesamtmodell“. Ein Geschossfilter ändert nur die Anzeige, niemals die Rechenmenge.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-02 · Der KI-Agent schlägt das statische System vor

Stabachsen, Mittelflächen, Knoten, Lager, biegesteife oder gelenkige Anschlüsse, Versätze und Deckenwirkung aus dem Modell vorschlagen. Quelle und Begründung je Annahme mit alternativer Interpretation zeigen.

**Abnahme**

Für den Pilot erscheinen zwei Wandscheiben und die Fußlager als offene Entscheidungen. Ein 12-mm-Spalt wird markiert und ohne Bestätigung nicht überbrückt. Eine manuelle Sperre bleibt beim neuen Vorschlag erhalten.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-03 · Verbindungen, Material und Lastpfade

Freiheitsgrade, Querschnitte, lokale Achsen, Baustoffe und Auflagersteifigkeiten prüfen. Lastpfad bis zu den Auflagern verfolgen. Nichttragende Teile bei Bedarf als Lastquelle behalten.

**Abnahme**

Eine frei schwebende Decke, ein Mechanismus und eine fehlende Materialzuordnung erzeugen unterschiedliche lokalisierte Befunde. Keine versteckte Feder repariert eine Instabilität.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-04 · Einwirkungen und Kombinationen

Einzel-, Linien- und Flächenlasten mit Koordinatensystem und Einheiten führen. Automatisches Eigengewicht je Körper kontrollieren. Kombinationen und Faktoren explizit versionieren.

**Abnahme**

3 kN/m² auf 24 m² ergeben 72 kN. Die Resultierende muss nach der Verteilung erhalten bleiben. Doppeltes Eigengewicht blockiert den Lauf. Das Flächenbeispiel ist ein separater Lasttest.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-05 · Gemeinsames FE-Netz

Stäbe, Platten und Wände mit kompatiblen Übergängen vernetzen. Aussparungen als freie Ränder berücksichtigen. Verzerrung, Doppelknoten, Kopplungen und unzulässige Freiheitsgrade prüfen.

**Abnahme**

Ein Modell mit Öffnung hat keine Elemente über dem Loch. Eine bewusst getrennte Wandkante meldet den fehlenden Anschluss. Jeder Ergebniswert führt zurück zu einem PLAN-Objekt.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-06 · Globaler FEM-Löser

Globale Steifigkeit, Randbedingungen und Lastvektoren aufbauen. Alle freigegebenen Lastfälle und Kombinationen in einem Auftrag rechnen. Abbruch, Speichergrenzen, Singularitäten und Protokolle behandeln.

**Abnahme**

Der Gesamtfall enthält beide Geschosse und das Dach. Im Test FE-06 sind 1.120 Knoten, 557 Stab- und 864 Schalenelemente gekoppelt. Eine fehlende Geschossebene, ein mechanisch unzulässiger Zustand oder ein abgebrochener Lauf darf keinen vollständigen Ergebnisstand erzeugen.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-07 · Ergebnis und Rücksprung

Verformungen, Lagerreaktionen, Stabschnittgrößen und Flächenergebnisse mit Achsen, Vorzeichen und Einheiten ausgeben. Von der Hüllkurve zum maßgebenden Lastfall springen.

**Abnahme**

Die Auswahl UZ-04 liefert im Test FE-06 sieben Knoten und sechs Stabelemente aus demselben Lauf. Die Mitte hat rund −0,110 mm in z. Beim Auswählen wird kein neuer Rechenauftrag erzeugt.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-08 · Gegenrechnung und Netzstudie

Analytische Einzelfälle, unabhängige Modellrechnung, Kraft- und Momentenbilanz sowie Netzverfeinerung dokumentieren. Lokale Spitzen und Glättung getrennt anzeigen.

**Abnahme**

R-01 liefert bei 6 m Spannweite und 20 kN/m Gleichlast je 60 kN und 90 kNm in Feldmitte. Der Gebäudetest zeigt noch rund 7,4 % Änderung des maximalen Knotenbetrags. Gleichgewicht allein erteilt keine Netzfreigabe.

**Datenbezug**

PLAN · wholeBuilding

## STRUCT-09 · Änderungen aus PLAN

Bei einer neuen Revision Querschnitte, Lage, Verbindungen und Lastflächen abgleichen. Alte Resultate als überholt markieren. Nach Klärung eine globale Neuberechnung auslösen.

**Abnahme**

Wird eine Stütze verschoben, aktualisieren sich auch Ergebnisse anderer betroffener Elemente. Eine reine Umbenennung ohne fachliche Auswirkung löst nur eine Metadatenänderung aus.

**Datenbezug**

PLAN · wholeBuilding
