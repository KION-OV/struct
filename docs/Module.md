# Ein STRUCT-Projekt für Tragwerk und Ausführung

Öffne ein PLAN-Modell oder lege in STRUCT ein eigenes Tragwerk an. Die linke Navigation gliedert sich wie in KIONOV.plan in Projekt, Planung und Ergebnisse. Über die Gruppe und das Werkzeug wählst du den Arbeitsschritt. In der Suche findest du beispielsweise „Bügel“, „Abbund“, „Stützenfuß“ oder „Grundwasser“. Ein Klick auf eine Geometrie zeigt ihre Herkunft. Du kannst direkt mit dem zugehörigen Werkzeug weiterarbeiten.

| Bereich | Arbeit im Projekt |
|---|---|
| Tragwerk | Physische Objekte zuordnen, Achsen und Schalen eingeben, Lasten und Lager prüfen, das gesamte Gebäude rechnen und die Ergebnisse ansehen. |
| Massivbau | Stützen, Träger, Wände, Spannbeton, Stabwerk, Mauerwerk und Brandfall bearbeiten. |
| Bewehrung | Bügel und Längsstäbe, Platten und Wände mit Anschlüssen, Stützenkörbe, Fundamente, Pfahlköpfe, Spannglieder und Zugbänder planen. |
| Holzbau | Holzstäbe, Verbindungen, Öffnungen, Decken, Tafeln und Brettsperrholz prüfen. In der Holzwerkplanung folgen Einbaulage, Zuschnitt, Bearbeitungen, Stifte und Werkzeugwege. |
| Stahlbau | Stäbe, Anschlüsse, Fußplatten, Bleche, Kaltprofile, Ermüdung, Brand, Verbund und Aluminium bearbeiten. |
| Geotechnik | Gründungen, Setzungen, Grundwasser, Pfahlgruppen und Stützwände mit den zugehörigen Rechenfällen untersuchen. |
| Ausführung | Montage in 3D prüfen, Fachpläne und Listen erstellen und die Maschinenprüfung öffnen. |
| Dokumentation | Zum Rechenbericht oder bearbeiteten Nachweis springen, 3D-Pakete prüfen und frühere Fachentwürfe vergleichen. |

## Vom Detail zur Eingabe

Öffne mit **Strg+K** die Projektsuche. Suche nach der Kennung eines Stifts, einer Bohrung oder eines Werkteils. Du kannst auch einen Bewehrungsbereich, einen Anschluss, eine Bodenschicht, einen Wasserstand, den Lastfall einer Stützwand oder einen einzelnen Pfahl wählen. Beim Grundwasser wechselt die 3D-Ansicht zur gewählten Wassersituation. Bei einem Pfahl öffnet sich die Eingabe direkt an der passenden Stelle der Gruppe. Bei mehreren Treffern enthält die Zeile den jeweiligen Zusammenhang. Die Auswahl im Modell und das Werkzeug zeigen dasselbe Detail. Eine Öffnung im Rohteil lässt sich auch auf der gebohrten Innenfläche anklicken. Ein Plattenanschluss kann von der beteiligten Decke oder von der Wand aus gewählt werden.

Beim ersten Öffnen einer vorhandenen Bewehrungsplanung erscheint der passende Teilbereich zur Auswahl. Wenn noch kein Objekt gewählt wurde, öffnet sich der erste belegte Teilbereich. Eine geladene Wand lässt sich so direkt bearbeiten.

Alle Fachbereiche gehören zur selben Windows-Anwendung. Das Symbol mit dem K und dem Stahlprofil ist im Programm und im Fenster enthalten. Die Bilddateien stammen aus der gemeinsamen Zuordnung vom 21.12.2026, Version 1.0.

## Übernahme aus der Rechnung

1. Bestätige das vollständige Rechenmodell und berechne es unter **Netz und Lauf**. Die Auswahl eines Geschosses, einer Baugruppe oder eines Bauteils verändert nur die Ansicht. Eine Bestätigung der Ergebnisprüfung bleibt eine eigene Handlung.
2. Öffne **Bewehrung**, lege den Fachentwurf an und wähle das passende Werkzeug. **Gesamtberechnung zuordnen …** bereitet die aktuellen Werte im Arbeitsspeicher auf. Dafür musst du keinen Bericht zwischen zwei Programmen hin- und herschieben.
3. Vergleiche Lauf, Lage, Querschnitt und Annahmen im Werkzeug. Übernimm nur zutreffende Vorgaben. Bei Trägern ergänze die Achslage im Querschnitt, wenn der Ursprung fehlt. Eine Last oder ein Nachweis ohne belastbare Zuordnung bleibt offen. Der Stützenvergleich kann einen verlegten Korb aus demselben Projekt erneut mit den Schnittgrößen prüfen.
4. Bearbeite die Verlegung im Fachwerkzeug. Unter **Ausführung** findest du die Ausgaben für den gewählten Bereich. Die einzelnen Fachprüfungen, Bestätigungen und Formatgrenzen gelten auch dort. Der gemeinsame Berechnungsbericht führt die Laufbezüge und Werkteile auf. Fachpläne und Maschinenunterlagen bleiben eigene Ausgaben.

Bei geändertem FEM-Stand sind alte Laufbezüge gesperrt. Ändert sich bei gleichem FEM-Lauf eine Bemessung, vergleiche die neue Vorlage mit der Verlegung. Fortschreiben erfordert die Kontrolle der tatsächlich geänderten Angaben. Ein dokumentierter Fachvergleich ersetzt keine Berechnung. Für eingelesene Altstände beginnt die Beobachtung der zugehörigen Bemessung bei der Übernahme. Prüfe deshalb insbesondere bei alten Berichten die Herkunft.

## Holzwerkplanung

Wähle einen geraden Rechteckstab oder eine ebene Tafel und öffne **Holzbau → Holzwerkplanung**. Lege die Werkplanung an. Prüfe im Vorschlag Rohmaße, Faserrichtung, Stabachsen und Versatz. Beim Einfügen rechnet STRUCT die Meter des Tragwerks in Millimeter der Werkplanung um. Die Achse verläuft zunächst durch die Querschnittsmitte. Material, Faser, Einbaulage und Fertigungsmaße sind zu prüfen. Für eigene Teile ohne Tragwerksachse nutze die manuelle Eingabe im Editor.

Für eine Holztafel mit konstanter Dicke nutze **Fläche als Holztafel**. Die X-Achse des Werkstücks läuft durch die Dicke. Y und Z spannen die Zuschnittsebene auf. STRUCT übernimmt die versetzte Mittelfläche und zeigt die Außenkontur, etwa eine geneigte Wand mit abgeschrägtem Kopf. Rechteckige Öffnungen mit gemeinsamen Richtungen werden zu durchgehenden Ausschnitten. Die Nettofläche und der Rückweg jeder Ecke in die Gebäudekoordinaten werden geprüft. Eine Öffnung mit schiefen Kanten, gegeneinander gedrehte Innenränder oder mehrere Mittelflächen verhindern die automatische Übernahme. Die Vorlage enthält den Gesamtquerschnitt. Lamellen, Abmessungen, Faser und Maschinenachsen sind gesondert zu prüfen.

Die 3D-Vorschau zeigt das Rohteil vor der Übernahme im Gebäude. Mit **Esc** kannst du sie schließen. Eine Vorschau gehört noch nicht zum gesicherten Entwurf. Beim Aktualisieren bleiben die lokalen Bohrungen erhalten. Der Plattenabgleich ersetzt die Kontur und alle Ausschnitte mit dem neuen Zuschnitt. Der vorherige Zustand bleibt zum Vergleich erhalten. Beim Rechteckstab bleiben Profil, Stirnschnitte und Abträge bestehen.

Bearbeite die Baugruppe im Werkeditor. Die Ansicht zeigt die wirkliche Einbaulage mit Profilen, Stirnschnitten, Abträgen und Bohrungen. Zu Stiften gehören die beteiligten Werkteile und der Befund des Anschlusses. Prüfe die Aufspannungen und Werkzeugwege vor einer Ausgabe. Nach einer Änderung des Tragwerks lassen sich die Rohteilmaße vergleichen und ausdrücklich aktualisieren. Dabei bleiben frühere Bearbeitungen zur Kontrolle erhalten. Bestätigungen für geänderte Lagen und Aufspannungen müssen erneuert werden. Die Werkstattprüfung erteilt keine Maschinenfreigabe.

## Modell und Detail

**D** öffnet die große Ansicht. Sehr schräg liegende Einzelwände und Riegel zeigen beim ersten Öffnen ihre breite Seite. **Sicht → Breitseite** richtet den Blick auf die gewählte Wand oder den Träger aus. Bereits gespeicherte Kameras bleiben erhalten. Das Menü **Details** steuert die aktuelle Fachansicht. Blende unter **Montage** einzelne Bauteile aus oder schneide durch den Aufbau. Die Kamera, die Bauteilauswahl und der Entwurfsverlauf gehören zum selben Arbeitsplatz. Ein Klick auf ein Detail öffnet den fachlichen Bezug. Bei mehreren Quellobjekten zeigt die 3D-Paketvorschau die beteiligten Bauteile zur Auswahl.

Runde Bohrungen werden für die Ansicht polygonal angenähert. Große Bewehrungsmodelle wechseln auf Stabachsen. Bei fehlender Lage oder überschrittenem Darstellungsumfang nennt die Ansicht die Einschränkung. Geotechnische Schichten werden nur im Bereich des zugeordneten Fundamentumrisses dargestellt. Die 3D-Anzeige berechnet weder eine Geländeinterpolation noch einen Anschlussnachweis. Details erzeugen keine zusätzliche Steifigkeit oder Eigenlast im globalen Rechenmodell.

## Sichern und aktualisieren

Mit **Strg+S** schreibst du einen neuen STRUCT-Entwurf mit den aktiven Fachbereichen und archivierten Ständen. Öffne einen PLAN-Entwurf wieder mit der passenden unveränderten `.kplan`. Das Programm liest die Quelle schreibgeschützt. Bei einer neuen PLAN-Revision desselben Projekts stehen die bisherigen Entwürfe im Archiv. **Abgleich vorbereiten** prüft zuordenbare Teile. Sonderdetails ohne eindeutige Fortschreibung verbleiben im Archiv und müssen neu zugeordnet werden.

Für bisherige Projekte stehen die Formate `kionov.fach/1` mit Modulkennung `rebar` und `timber` sowie `kionov.rebar/1` zur Verfügung. Selbständige Altprojekte lassen sich in ein lokales Tragwerk einbetten. Ein mit PLAN verknüpfter Altstand erfordert dieselbe Projektkennung, Revision und denselben Prüfwert. Zum Ersetzen eines belegten Bereichs verwende **Bisherige Entwürfe und Datenaustausch**. Der alte Stand bleibt im Archiv. Eine Kopie im bisherigen Werkformat enthält keine STRUCT-Achsbindung. Nutze für die vollständige weitere Bearbeitung den gemeinsamen Entwurf.

```text
kionov-struct.exe Wand.kplan --entwurf Tragwerk.json --bewehrung Bewehrung.json --bereich bewehrung
kionov-struct.exe --entwurf EigenerEntwurf.json --bereich holzwerk
kionov-struct.exe --entwurf EigenerEntwurf.json --3d montage
kionov-struct.exe Haus.kplan --entwurf Tragwerk.json --3d geotechnik
```

`--bewehrung` öffnet bearbeitbare Eingaben. `--rebar` behält seine bisherige Bedeutung als zusätzlicher Anzeigeplan zum Vergleich. Die [3D-Anleitung](Raum.md) beschreibt Schnitte, Ebenen, Ergebnisse und den Bildexport. Der [KI-Agent](Agent.md) ist optional. Der [Rechenbereich](Fachstand.md) und die jeweiligen nationalen Grundlagen der Nachweise gelten unverändert.

## Herkunft der integrierten Fachwerkzeuge

Die eigenen KIONOV-Quellen für die Bewehrungsplanung und die Holzwerkplanung basieren auf den lokalen Ständen `KION-OV/rebar 1ffb344` und `KION-OV/timber 258148a`. Die Fachdialoge, der Bezug zum Gesamtlauf und die Werkgeometrie wurden im STRUCT-Quellbaum angepasst. Die Bibliotheken `module/bewehrung` und `module/holzwerk` verwenden den gemeinsamen Rahmen, die Schriften und den Agentenzugang von STRUCT. Die früheren eigenständigen Programmfenster werden hier nicht gestartet. Änderungen an den früheren Programmen wirken sich nicht automatisch auf STRUCT aus.

Für die Übernahme der gemeinsamen 3D-Ansicht siehe [Quellstand, Schnittstelle und Prüfszene](../module/ansicht3d/README.md). Kamera, Ebenenumschaltung, Rasterung, Tiefenprüfung und die Zuordnung zur Quelle sind gemeinsam verwendbar. Die Fachmodule behalten die Berechnung, die Erzeugung der Geometrie, die Rechteprüfung und den Umgang mit offenen Angaben.
