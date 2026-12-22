# KIONOV.plan und der KI-Agent in KIONOV.struct

## Im aktuellen Programm

Der lokale Leser öffnet einen gespeicherten Stand im SQLite-Format 2. Die Verbindung ist schreibgeschützt. Header, Schema, Revision und SHA-256-Prüfwerte der Daten werden geprüft. Die Objektverweise müssen mit den Ebenen und den zugehörigen Wänden übereinstimmen. Ein fremdes Format, eine unvollständige Zuordnung oder beschädigte Prüfdaten führen zu einer Fehlermeldung. Der bisher geöffnete Stand bleibt verfügbar.

Je Ebene zeigt die Fachansicht „Mögliche Tragachsen je Geschoss“. Grundlage sind die übernommenen Zeichenobjekte. Wandachsen, ohne Einstufung der Tragfunktion. Die Anzeige macht keine Annahmen zu unbekannten fachlichen Eigenschaften.

Der Arbeitsentwurf im Format `kionov.fach/1` enthält Modul, Projekt, Revision, Prüfwert und Bearbeitungszustand. Ein anderer Quellstand wird beim Laden abgewiesen. Speichern verwendet einen neuen Namen und prüft das Ergebnis durch Wiederlesen. Die Quelle bleibt unverändert. Zwischenstände sind lokal. Eine Serververbindung ist nicht erforderlich.

## Vorgeschlagene Übergabe

Die beiden eingecheckten JSON-Dateien enthalten ein synthetisches Modell und die erwartete Übergabe für dieses Modul. Sie sind Entwicklungsbeispiele und keine direkt in PLAN zu öffnenden Projektdateien.

- [Synthetischer Quellstand P27](../beispiele/PLAN-P27.json)
- [Auftrag und erwartetes Ergebnis](../beispiele/uebergabe.json)
- Modulkennung struct im Vertrag kionov.plan-handoff/1
- Fachaktion deriveSystem mit Fokus auf UZ-04

### Daten aus PLAN

Komplettes Bauwerk mit Geschossen, Achsen, Stützen, Trägern, Wänden, Decken, Dach, Kernen, Gründung, Aussparungen, Verbindungen und Materialhinweisen.

### Fachdaten ergänzen

Der KI-Agent schlägt das statische System vor. STRUCT führt Idealisierung, Lagerung, Gelenke, Lastannahmen, FE-Netz, Solverlauf und Rechenergebnisse. Die verantwortliche Fachperson prüft das Modell.

### Bei neuer Revision

Ändert sich ein lastabtragendes Teil, müssen abhängige Systemannahmen, Lasten und Netz geprüft werden. Der Gesamtzustand wird neu gelöst. Ein unveränderter Nachbar kann neue Schnittgrößen erhalten.

### Rückgabe an PLAN

Geprüfte Ergebnisreferenzen, erforderliche Querschnittsänderungen als Vorschlag und Prüfmarken mit Zuordnung zur PLAN-Geometrie.

## Integrierter Ablauf

Der [gemeinsame Adapter](../src/planauftrag.rs) liest nur nach expliziter Verknüpfung oder vor einer angeforderten Rückgabe das persönliche Register. Wer eine Datei ohne PLAN-Auftrag öffnet, kann lokal arbeiten. Für die Rückgabe muss die Quelle unverändert sein. Ein fehlender oder zurückgezogener Auftrag sperrt die Ausgabe für PLAN. Der Fachbericht bleibt lokal speicherbar.

Der [Fachstand](Fachstand.md) beschreibt die editierbare Vorschau aus lokalen Regeln, die optionale lokale Modellanbindung, Rechenprüfung und JSON-Ausgabe. Das Modul schreibt weder in PLAN noch in das Auftragsregister. Für die tatsächliche Übernahme, Konfliktbehandlung und Rücknahme einer übernommenen Operation ist PLAN zuständig.
