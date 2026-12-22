# KIONOV.struct · Tragwerksplanung und FEM

[Start](../README.md) · [PLAN und KI-Agent](Anbindung.md) · [Ansichten](Design.md) · [Übergabe](../beispiele/uebergabe.json) · [Arbeitspakete](Arbeitspakete.md) · [Vertiefung](Vertiefung.md)

Interner Entwicklungsentwurf · 17.12.2026 · Die Bilder zeigen beabsichtigte Arbeitsschritte mit Beispieldaten.

> Dieses Dokument beschreibt das Produktziel. Den heute ausführbaren Umfang und die Grenzen der Entwicklungsversion zeigt die [Startanleitung](../README.md).

## Ziel und Nutzer

Ein Befehl für das vollständige Gebäude aus KIONOV.plan. Der KI-Agent schlägt ein räumliches statisches System vor. Nach fachlicher Prüfung werden alle tragenden Teile in einem gekoppelten Finite-Elemente-Modell gelöst. Ein Klick auf eine Stütze, Platte oder einen Unterzug filtert das globale Ergebnis, ohne eine Ersatzrechnung am freigeschnittenen Teil auszulösen.

Die Tragwerksplanung prüft den vom KI-Agenten vorgeschlagenen Lastabtrag und die mechanischen Annahmen. Die Prüfrolle verfolgt Eingaben, Netz, Lastfall und Ergebnisse. Andere Fachplanende erhalten nur die freigegebenen Referenzen.

## Entwurfsansicht

![Räumliches Finite-Elemente-Modell des ganzen Schulbaus mit zwei Geschossen, Dach, farbigen Verschiebungen und markiertem Maximum.](Bilder/KIONOV.struct.webp)

## Erste fachlich nutzbare Version

Bereits die erste fachlich nutzbare Version braucht 3D-Stäbe, Platten- und Schalenelemente, Tragwände, Öffnungen, Dach, Gründungsbezug, Gelenke, Kopplung, Lastfälle, lineare Kombinationen, Netzstudie und gemeinsamen Gebäudelauf. Einstieg mit kleinen Verschiebungen und linear-elastischem Material. Nicht abgebildete tragende Objekte sperren den Gesamtlauf. Der isolierte Einfeldträger R-01 dient ausschließlich als analytischer Softwaretest.

## Daten aus KIONOV.plan

### Übernehmen

Komplettes Bauwerk mit Geschossen, Achsen, Stützen, Trägern, Wänden, Decken, Dach, Kernen, Gründung, Aussparungen, Verbindungen und Materialhinweisen.

### Fachdaten ergänzen

Der KI-Agent schlägt das statische System vor. STRUCT führt Idealisierung, Lagerung, Gelenke, Lastannahmen, FE-Netz, Solverlauf und Rechenergebnisse. Die verantwortliche Fachperson prüft das Modell.

### Neue PLAN-Revision prüfen

Ändert sich ein lastabtragendes Teil, müssen abhängige Systemannahmen, Lasten und Netz geprüft werden. Der Gesamtzustand wird neu gelöst. Ein unveränderter Nachbar kann neue Schnittgrößen erhalten.

### An PLAN zurückgeben

Geprüfte Ergebnisreferenzen, erforderliche Querschnittsänderungen als Vorschlag und Prüfmarken mit Zuordnung zur PLAN-Geometrie.

Der Einstieg bindet wholeBuilding an die PLAN-Revision. Die aktive Auswahl (UZ-04) ist der Startpunkt der Ansicht. Den inhaltlichen Umfang legt der Fachauftrag fest. Der Quelldatensatz bleibt unverändert. Eine bestätigte Rückgabe erzeugt eine eigene PLAN-Operation.

## Fachliche Gliederung

Die Bewehrungsplanung und die Holzwerkplanung einschließlich Abbund gehören zu KIONOV.struct. Stahlbau und Geotechnik sind Fachbereiche im selben Projekt. Die [gemeinsame Arbeitsfläche](Module.md) verbindet Eingabe, Modell, Ergebnis, Ausführung und Dokumentation. Bestehende Austauschformate bleiben für frühere Projekte lesbar.

## Gemeinsame Arbeit mit dem KI-Agenten

> Berechne das ganze Tragwerk und zeige mir, wo sich das Gebäude am stärksten verformt.

Der KI-Agent liest alle Geschosse, erkennt mögliche Lastpfade und schlägt Achsen, Mittelflächen, Scheibenwirkung, Lager und Gelenke vor. Er trennt aus PLAN übernommene Daten von Hypothesen und führt eine Liste nicht zugeordneter Tragteile. Bei unklarer Tragfunktion zeigt er alternative Systeme. Nach Bestätigung startet er Vernetzung und Gesamtlauf mit dem Fachkern, vergleicht Netzstufen und setzt Prüfmarken direkt am Modell.

### Korrektur im laufenden Auftrag

Die Ingenieurin sperrt einen Anschluss als Gelenk und ändert eine Wand in PLAN. Der KI-Agent erhält die Sperre, zeigt den Widerspruch am Anschluss und ermittelt alle Abhängigkeiten. Bei erneuter Freigabe wird das Gesamtsystem neu gelöst. Eine gezielte Rücknahme der Wandidealisierung erhält unabhängige Lasten und Anmerkungen.

### Arbeitsstände und Entscheidungsrechte

PLAN-Schnappschuss → Systemvorschlag → Annahmen geklärt → fachlich bestätigter Rechenstand → Netz und Lasten geprüft → global gelöst → Ergebnisprüfung → freigegebene Ausgabe. Singularität, unvollständiges System oder ungeklärte Lastübertragung blockieren die fachliche Weitergabe. Ein alter Lauf bleibt reproduzierbar.

Auswahl und Vorschau funktionieren auch per Tastatur und ohne Sprachdienst. Der KI-Agent meldet den Abschluss erst nach Rückgabe des Fachwerkzeugs. Abbruch, Konflikt, Fehler und gesperrte Ausgabe sind getrennte Zustände. Für Rechte, Freigaben, Rücknahme und Modellwechsel gilt der [gemeinsame Vertrag](Anbindung.md).

## Fachobjekte und Schnittstellen

| Objekt | Vorgeschlagene Felder |
|---|---|
| StructuralSource | projectId, planRevision, objectId, geometryHash, materialRef, sourceEvidence, structuralRole |
| Idealisation | id, physicalIds, kind, axisOrMidSurface, offsets, releases, links, assumptions, lock, reviewer |
| Support | target, restrainedDofs, stiffness, orientation, foundationRef, evidence |
| Action | id, caseId, sourceRefs, distribution, frame, vector, units, range, selfWeightFlag |
| Combination | id, terms, factors, basis, approvedBy, revision |
| Mesh | id, nodes, dofs, beamElements, shellElements, couplings, objectMap, checks, hash |
| Run | snapshot, systemHash, meshHash, actionsHash, solverVersion, status, residuals, units |
| ResultRef | runId, objectId, elementIds, station, quantity, component, axes, sign, units |

deriveSystem(planSnapshot) → mappings, choices, omissions. validateSystem → meshWholeBuilding → solveGlobal(cases, combinations) → checkEquilibrium → compareMeshes. inspectMember(runId, planObjectId) liest ausschließlich die Ergebnisse des benannten Gesamtlaufs. PLAN erhält Änderungsentwürfe. Die Bereiche Bewehrung und Holzwerkplanung nutzen dieselben Quellstände wie das Tragwerk. Der Rechenstand und die Ausführungsprüfung behalten getrennte Bestätigungen.

## Umsetzungsreihenfolge und Abnahme

### STRUCT-01 · PLAN-Gesamtmodell und Bilanz der Objekte

Alle Gebäudeteile einschließlich Untergeschossen, Tragwänden, Decken, Dach und Gründung einlesen. Geometrie in m normalisieren und jede physische ID als tragend, nichttragend, offen oder ersetzt klassifizieren.

**Abnahmetest**

Kein Objekt verschwindet. Ein nicht behandelter tragender Körper verhindert die Bezeichnung „Gesamtmodell“. Ein Geschossfilter ändert nur die Anzeige, niemals die Rechenmenge.

### STRUCT-02 · Der KI-Agent schlägt das statische System vor

Stabachsen, Mittelflächen, Knoten, Lager, biegesteife oder gelenkige Anschlüsse, Versätze und Deckenwirkung aus dem Modell vorschlagen. Quelle und Begründung je Annahme mit alternativer Interpretation zeigen.

**Abnahmetest**

Für den Pilot erscheinen zwei Wandscheiben und die Fußlager als offene Entscheidungen. Ein 12-mm-Spalt wird markiert und ohne Bestätigung nicht überbrückt. Eine manuelle Sperre bleibt beim neuen Vorschlag erhalten.

### STRUCT-03 · Verbindungen, Material und Lastpfade

Freiheitsgrade, Querschnitte, lokale Achsen, Baustoffe und Auflagersteifigkeiten prüfen. Lastpfad bis zu den Auflagern verfolgen. Nichttragende Teile bei Bedarf als Lastquelle behalten.

**Abnahmetest**

Eine frei schwebende Decke, ein Mechanismus und eine fehlende Materialzuordnung erzeugen unterschiedliche lokalisierte Befunde. Keine versteckte Feder repariert eine Instabilität.

### STRUCT-04 · Einwirkungen und Kombinationen

Einzel-, Linien- und Flächenlasten mit Koordinatensystem und Einheiten führen. Automatisches Eigengewicht je Körper kontrollieren. Kombinationen und Faktoren explizit versionieren.

**Abnahmetest**

3 kN/m² auf 24 m² ergeben 72 kN. Die Resultierende muss nach der Verteilung erhalten bleiben. Doppeltes Eigengewicht blockiert den Lauf. Das Flächenbeispiel ist ein separater Lasttest.

### STRUCT-05 · Gemeinsames FE-Netz

Stäbe, Platten und Wände mit kompatiblen Übergängen vernetzen. Aussparungen als freie Ränder berücksichtigen. Verzerrung, Doppelknoten, Kopplungen und unzulässige Freiheitsgrade prüfen.

**Abnahmetest**

Ein Modell mit Öffnung hat keine Elemente über dem Loch. Eine bewusst getrennte Wandkante meldet den fehlenden Anschluss. Jeder Ergebniswert führt zurück zu einem PLAN-Objekt.

### STRUCT-06 · Globaler FEM-Löser

Globale Steifigkeit, Randbedingungen und Lastvektoren aufbauen. Alle freigegebenen Lastfälle und Kombinationen in einem Auftrag rechnen. Abbruch, Speichergrenzen, Singularitäten und Protokolle behandeln.

**Abnahmetest**

Der Gesamtfall enthält beide Geschosse und das Dach. Im Test FE-06 sind 1.120 Knoten, 557 Stab- und 864 Schalenelemente gekoppelt. Eine fehlende Geschossebene, ein mechanisch unzulässiger Zustand oder ein abgebrochener Lauf darf keinen vollständigen Ergebnisstand erzeugen.

### STRUCT-07 · Ergebnis und Rücksprung

Verformungen, Lagerreaktionen, Stabschnittgrößen und Flächenergebnisse mit Achsen, Vorzeichen und Einheiten ausgeben. Von der Hüllkurve zum maßgebenden Lastfall springen.

**Abnahmetest**

Die Auswahl UZ-04 liefert im Test FE-06 sieben Knoten und sechs Stabelemente aus demselben Lauf. Die Mitte hat rund −0,110 mm in z. Beim Auswählen wird kein neuer Rechenauftrag erzeugt.

### STRUCT-08 · Gegenrechnung und Netzstudie

Analytische Einzelfälle, unabhängige Modellrechnung, Kraft- und Momentenbilanz sowie Netzverfeinerung dokumentieren. Lokale Spitzen und Glättung getrennt anzeigen.

**Abnahmetest**

R-01 liefert bei 6 m Spannweite und 20 kN/m Gleichlast je 60 kN und 90 kNm in Feldmitte. Der Gebäudetest zeigt noch rund 7,4 % Änderung des maximalen Knotenbetrags. Gleichgewicht allein erteilt keine Netzfreigabe.

### STRUCT-09 · Änderungen aus PLAN

Bei einer neuen Revision Querschnitte, Lage, Verbindungen und Lastflächen abgleichen. Alte Resultate als überholt markieren. Nach Klärung eine globale Neuberechnung auslösen.

**Abnahmetest**

Wird eine Stütze verschoben, aktualisieren sich auch Ergebnisse anderer betroffener Elemente. Eine reine Umbenennung ohne fachliche Auswirkung löst nur eine Metadatenänderung aus.

## Ansichten und Agentenaufträge

Die Bilder sind Zielbilder. Der erste Lieferumfang ist oben abgegrenzt. Auch spätere Funktionen sind hier visualisiert.

### [Gesamt-FEM](Bilder/KIONOV.struct.webp)

**Gesamtverschiebung** · Lindenhof · FE-06 · Testlauf

> Berechne das ganze Tragwerk und zeige mir, wo sich das Gebäude am stärksten verformt.

Ich habe beide Geschosse und das Dach gemeinsam gerechnet. Der größte Knotenwert liegt auf Decke 1. Er ist 7,4 % höher als im vorigen Netz. Bitte prüfe die Netzabhängigkeit.

Nächste Handlung im Entwurf ist „Netzvergleich öffnen“.

### [Systemvorschlag](Bilder/KIONOV.struct-system.webp)

**Statisches System** · PLAN · Gesamtmodell P27 · Vorschlag

> Schlage für das ganze Gebäude ein statisches System vor. Zeig mir die Annahmen.

Ich habe die Achsen von Stützen und Trägern abgeleitet und die Decken als Schalen angesetzt. Bitte prüfe die beiden aussteifenden Wände und die Lagerung am Fuß.

Nächste Handlung im Entwurf ist „Annahmen prüfen“.

### [FE-Netz](Bilder/KIONOV.struct-netz.webp)

**Gesamtsystem** · Lindenhof · FE-06 · Testmodell

> Vernetze beide Decken, die Wände und das Dach zusammen. Prüfe die Kopplungen.

Ich habe die Bauteile über gemeinsame Knoten verbunden. Beide Geschosse und das Dach liegen im selben FE-System. Die Prüfungen zum Netz stehen im Protokoll.

Nächste Handlung im Entwurf ist „Kopplungen prüfen“.

### [Netzvergleich](Bilder/KIONOV.struct-kontrolle.webp)

**Gesamtlauf FE-06** · Lindenhof · T1 + T2 · Prüfen

> Prüfe das Gleichgewicht des Gebäudes und vergleiche die drei Netzstufen.

Die globalen Kräfte und Momente gleichen sich aus. Das Maximum wächst von 0,349 auf 0,375 mm. Ich habe die betroffenen Felder markiert. Die Netzprüfung bleibt offen.

Nächste Handlung im Entwurf ist „Feld untersuchen“.

### [Bauteilergebnis](Bilder/KIONOV.struct-bauteil.webp)

**Unterzug UZ-04** · Decke 1 · Achse C / 3–4 · Testlauf

> Zeig mir UZ-04 im Gebäude und den Verlauf entlang des Trägers. Nutze den letzten Gesamtlauf.

Ich habe die sieben Knoten von UZ-04 aus dem gelösten Gesamtmodell gelesen. Die Feldmitte liegt 0,110 mm unter ihrer Ausgangslage. Die Kopplung im Testmodell bleibt erhalten.

Nächste Handlung im Entwurf ist „Knotenwerte öffnen“.

### [Referenzträger](Bilder/KIONOV.struct-referenz.webp)

**Referenz R-01** · Vom Gesamtmodell gelöst · Variante B

> Rechne mit 20 statt 18 kN/m. Lass den Ausgangsfall stehen.

Ich habe B als Variante gerechnet. Das maximale Feldmoment steigt von 81 auf 90 kNm. Die beiden Auflagerkräfte betragen jeweils 60 kN.

Nächste Handlung im Entwurf ist „Rechenweg ansehen“.

### [Stabwerk in 3D](Bilder/KIONOV.struct-modell.webp)

**Knoten K-24** · Dach · Achse 4 / B · Prüfen

> Finde unverbundene Stäbe am Dach. Ändere das System noch nicht.

Ich habe zwei Stabenden mit 12 mm Abstand gefunden und die Stelle markiert. Sollen die Enden verbunden werden oder bleibt die Fuge bestehen?

Nächste Handlung im Entwurf ist „Knoten untersuchen“.

### [Flächenlasten](Bilder/KIONOV.struct-lasten.webp)

**Lastfläche Q-02** · Decke EG · Feld 02 · Entwurf

> Lege 3 kN/m² auf Feld 02. Lass die anderen Felder unverändert.

Ich habe die Last auf 24 m² im Feld 02 angesetzt. Das ergibt 72 kN nach unten. Eigengewicht und Nachbarfelder bleiben unverändert.

Nächste Handlung im Entwurf ist „Lastansatz prüfen“.

### [Platte mit Öffnung](Bilder/KIONOV.struct-platte.webp)

**Schnitt S-02** · Platte P-01 · LF-03 · Studie

> Verfeinere das Netz an der Öffnung und lege einen Auswertungsschnitt daneben.

Ich habe den Rand von D-17 feiner unterteilt und S-02 daneben gelegt. Vergleiche den Schnitt mit dem vorigen Netz, bevor du den Verlauf bewertest.

Nächste Handlung im Entwurf ist „Schnitt vergleichen“.

### [Verformung](Bilder/KIONOV.struct-form.webp)

**Rahmen R-03** · Achse 3 · horizontale Last · Studie

> Zeige die seitliche Verschiebung und lege die Ausgangsform dahinter.

Ich habe die Verschiebung 120-fach dargestellt. Am Dachknoten rechts beträgt sie im Beispiel 18 mm. Die gestrichelte Linie zeigt die Ausgangslage.

Nächste Handlung im Entwurf ist „Knotenwerte öffnen“.

### [Rechenweg](Bilder/KIONOV.struct-bericht.webp)

**Rechenblatt 01** · R-01 · Variante B · Entwurf

> Stelle mir den Rechenweg für R-01 mit einer Gleichgewichtsprüfung zusammen.

Ich habe die beiden Auflagerkräfte und das Feldmoment mit ihrem Ansatz ins Blatt gesetzt. Das Eigengewicht ist im Testfall ausgeschaltet.

Nächste Handlung im Entwurf ist „Eingaben ansehen“.

## Pilot und Ausbau

**Im Pilot messen**

Vollständige Zuordnung aller PLAN-Objekte, Bilanzfehler, netzabhängige Änderung an festen Messorten, Unterschiede zu unabhängigen Referenzen, Rechenzeit und Speicher je Modellgröße. Grenzwerte je Referenzfall vor der Freigabe festlegen.

**Grenzen**

Der mitgelieferte Rechenversuch verwendet synthetische Geometrie und Testlasten. Er ersetzt weder die produktive PLAN-Anbindung noch ein validiertes FEM-System oder einen Standsicherheitsnachweis. Die Fachperson entscheidet über Lastannahmen, System und Freigabe.

**Weitere Entwicklung**

Nach den unabhängigen linearen Referenzfällen folgen geometrische Nichtlinearität, Stabilität, Materialmodelle, Bauzustände, Dynamik, Erdbeben, Bodenkopplung und materialspezifische Bemessung mit eigenen Gültigkeitsgrenzen und fachlicher Validierung.
