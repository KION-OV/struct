# Stahlbetonstützen im Gesamtmodell

Unter **System und FEM → Stützen** für jedes Druckglied eine eigene Bemessung anlegen. Die lokalen Achsen am Stab prüfen. Die Stützenrechnung übernimmt Abmessungen, Lage und Schnittgrößen aus dem Tragwerk. Der Rechenweg entspricht dem Nennkrümmungsverfahren für symmetrisch bewehrte, ausgesteifte Rechteckstützen der ersten Eurocode-Generation. Er gilt für den Grenzzustand der Tragfähigkeit unter Normalkraft und zweiachsiger Biegung.

## Eine Stützenposition aus einer PLAN-Zeichnung übernehmen

Unter **Bauteile** die Linie oder den Kreis wählen. In **Stütze an einem PLAN-Punkt** den Linienanfang, das Linienende oder den Kreismittelpunkt ausdrücklich zuordnen. Damit werden beide XY-Koordinaten der Stabachse übernommen. Höhen für Fuß und Kopf, Breite, Höhe, Werkstoff, Lager und Gelenke festlegen. Einen Versatz von null angeben und die Annahmen begründen. Jede Änderung löscht die Bestätigung des FEM-Laufs. Die Zeichnungsreferenz allein beschreibt weder ein statisches System noch einen Betonquerschnitt.

Mit **Netz und Lauf** neu rechnen. Unter **Bemessung → Stahlbetonstützen** den Korb und die Bemessungsannahmen prüfen. Bei einem PLAN-Auftrag oder einer in der Datei hinterlegten Modellkennung steht im Bericht `columnDesign.planReference`. `planAnchor` im Stützenergebnis benennt Punkt, Lage, Begründung und Rechenstand. Eine verschobene Achse, ein vertauschtes Geschoss oder eine entfernte Quelle blockiert den gekoppelten Nachweis. Über **Punktbezug lösen** bleibt die Stabachse erhalten. Die Übergabe als Stütze aus einem Zeichnungspunkt ist dann gesperrt.

## Eingabe und Kontrolle

1. Stützenstab mit konstantem Rechteckquerschnitt und lokalem Achsensystem festlegen. Land, Bundesland, Baurechtsstand, Normenausgaben und Belege für Baustoffe und Konstruktionsregeln hinterlegen. Bei einem Modell mit Einwirkungskombinationen müssen Land, Region und Generation zusammenpassen.
2. Beton, Betonstahl und Bemessungswerte prüfen. Das deutsche Ortbetonprofil gilt in seinem angegebenen Bereich. In Österreich sind die projektspezifischen Parameter mit ihrer Quelle einzugeben. Die Auswahl des Landes belegt keine baurechtliche Gültigkeit.
3. Betondeckung bis zur Bügelaußenseite, Bügel, Längsstäbe je Seite einschließlich der Ecken, lichte Mindestabstände und Verdichtungsbereiche angeben. Eckstäbe zählen im Querschnitt einmal. Die Zeichnung zeigt die berechneten Staborte.
4. Je Achse die Knicklänge in m und die effektive Kriechzahl aus der System- und Dauerlastuntersuchung eintragen. Weitere ungünstige Exzentrizitäten in mm ergänzen. Das System muss ausgesteift sein. Imperfektion und Zweitordnungsanteil dürfen im übernommenen Moment nicht bereits enthalten sein.
5. Die Eingabe bestätigen. Unter **Netz und Lauf** das Gesamtmodell linear berechnen. Im Reiter **Stützen** werden die klassifizierten `ULS_STR`-Kombinationen ausgewertet. Für unabhängige Einzelschnitte den manuellen Modus verwenden und je Zeile die zusammengehörenden, bereits gewichteten N, My und Mz mit eindeutiger Herkunft eintragen. Druck ist hier positiv, Kräfte in kN, Momente in kNm.
6. Alle offenen Fälle und Hinweise prüfen. Eine Änderung am System oder an den Stützenannahmen entwertet die Bestätigung. Neue Ergebnisse erst nach erneuter Bestätigung verwenden.

## Rechenweg

- DIN EN 1992-1-1 der ersten Generation, Abschnitte 3.1.7, 3.2.7 und 6.1. Die Dehnungsebene wird bis zum Gleichgewicht mit der Bemessungsdruckkraft iteriert. Die Parabel-Rechteck-Linie mit 2 und 3,5 ‰ wird analytisch integriert. An den tatsächlichen Staborten ersetzt der Stahl den Beton. Die Stahlkennlinie hat ein horizontales Plateau bei einem Elastizitätsmodul von 200 GPa. Es gilt Normalbeton mit fck zwischen 12 und 50 MPa.
- Abschnitte 5.2 und 5.8.8. Je Achse wird mit dem Trägheitsradius der Längsbewehrung gerechnet. Die Berechnung verwendet die Nennkrümmung mit Kr, Kφ und c = 8. Sie berücksichtigt l₀/400 und die zusätzliche Exzentrizität in beiden ungünstigen Richtungen. Die Mindestexzentrizität beträgt mindestens 20 mm und mindestens ein Dreißigstel der jeweiligen Querschnittshöhe. Es gibt keine automatische Befreiung wegen geringer Schlankheit.
- Abschnitt 5.8.9, Gleichung (5.39). Die Interaktion verwendet die beiden einachsigen Widerstände bei derselben Normalkraft. Der Exponent wird für den Rechteckquerschnitt stückweise interpoliert. Die Auswertung trennt linke und rechte Schnittufer. Sie sucht auch im Inneren der Stabelemente nach der kritischen Kombination und weist eine obere Schranke separat aus. Die Einzelmaxima verschiedener Lastfälle werden nie zu einem fiktiven Schnitt zusammengebaut.
- Abschnitt 9.5 und nationale Ergänzungen. Die Geometrieprüfung erfasst unter anderem lichte Abstände, Längsbewehrungsgrenzen und Bügelabstände im Feld und an den Enden. Zwischenstäbe benötigen eine gesonderte Prüfung ihrer seitlichen Halterung.

## Ausgaben und Grenzen

`kionov-struct.exe --entwurf Stuetze.json` öffnet einen lokal angelegten Tragwerksentwurf. Bei einem PLAN-Entwurf wird zusätzlich die unveränderte Projektdatei benötigt. `--rechnen` erzeugt einen Bericht mit `columnDesign` und dem Bezug zum FEM-Lauf. Je Stab enthält er Eingaben und Ergebnisse oder eine konkrete Sperre. Geänderte Bewehrung ändert den Schlüssel des Einzelnachweises. Das globale elastische Steifigkeitsmodell bleibt unverändert.

Der Ansatz behandelt konstante Druckkraft innerhalb des Stabes und keine globale Stabilitätsumlagerung. Veränderliche Normalkraft, nichtlineare Läufe und ungeeignete Querschnitte führen bei der automatischen Auswertung zu einer offenen Position oder einer Sperre. Querkraft, Stöße, Anschlussbereiche, Erdbeben, Brand, Dauerhaftigkeit und Gebrauchstauglichkeit erfordern gesonderte Nachweise. `designApproved` bleibt falsch.

Für die projektspezifische Anwendung gelten die jeweils eingeführten Ausgaben und nationalen Ergänzungen. Zu den öffentlich zugänglichen Quellen gehören die [Grundnorm im niedersächsischen Anlagenband 37g](https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf) und der [Anlagenband mit den nationalen Ergänzungen](https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf). Für Österreich sind die [nationalen Anwendungsregeln](https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378) samt gültigem Änderungsstand gesondert zu prüfen.
