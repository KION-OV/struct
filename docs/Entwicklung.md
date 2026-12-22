# Entwicklung von KIONOV.struct

Der eigenständige Einstieg liegt im Wurzelverzeichnis. Änderungen am Vorgängerprojekt sind für den Build nicht erforderlich.

## Herkunft

Aus [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan/tree/main/Plan-Rust) (ursprünglicher Stand `bf3fb6e`) wurden die nativen Marken- und Navigationselemente, die Grundlage der SQLite-Leseschicht, eingebettete Schriften und Symbole sowie der optionale Zig-Adapter übernommen und angepasst. Die Arbeitsfläche, die Fachlogik, der Entwurfsspeicher und die anwendungsspezifischen Tests liegen in diesem Repository. Maßgeblich für neue Oberflächen ist [KIONOV Apps 1.1](../KIONOV-Design/Standard.md).

## Code lesen

| Datei | Aufgabe |
|---|---|
| [main.rs](../src/main.rs) | Programmstart, Kommandozeile, lokale Sichtprobe |
| [app.rs](../src/app.rs) | Arbeitsbereich, Suche, KI-Agent, Tastatur, Verlauf und Wechsel des Modells |
| [design.rs](../src/design.rs) und [anzeige.rs](../src/anzeige.rs) | Schriften, Menü, Symbole, Farben, Kennzahlen und Zeichenflächen |
| [profil.rs](../src/profil.rs) | Identität und Einstiegstexte von KIONOV.struct |
| [system.rs](../src/system.rs) | Variable Modelle, Ableitung, Raster, Einwirkungen und Revisionen |
| [arbeit.rs](../src/arbeit.rs) | Fachdialoge, Ergebnisansicht und Bericht |
| [agent.rs](../src/agent.rs) und [Agentenverbindung](../module/agent/src/lib.rs) | Kontrollierte Vorschläge und persönliche Anbieterauswahl |
| [module.rs](../src/module.rs) und [Bedienung](../src/app/module.rs) | Gemeinsamer Fachentwurf, Bezug zum Lauf, Revision, Archiv und Ausgabe |
| [Bewehrung](../module/bewehrung/src/lib.rs) | Fachlogik und Editor auf Grundlage des bisherigen Bewehrungsprojekts, Ausgangsstand 1ffb344 |
| [Holzwerk](../module/holzwerk/src/lib.rs) | Baugruppen, Bearbeitung und Werkzeugprüfung des Holzbauprojekts, Ausgangsstand 258148a |
| [3D-Ansicht](../module/ansicht3d/README.md) und [STRUCT-Adapter](../src/raum/paket.rs) | Wiederverwendbare Anzeigegeometrie, Auswahl und Messungen |
| [planauftrag.rs](../src/planauftrag.rs) | Gemeinsamer PLAN-Adapter |
| [fach.rs](../src/fach.rs) | Fachzustand, Eingabeprüfung, lokaler Vorschlag und Arbeitsfläche |
| [auswertung.rs](../src/auswertung.rs) | Mögliche Tragachsen je Geschoss |
| [kplan.rs](../src/kplan.rs) und [plan.rs](../src/plan.rs) | SQLite-Leser, Inhaltsprüfung, Typzuordnung und Ebenen |
| [ansicht.rs](../src/ansicht.rs) | Grundriss, Objektliste, Filter, Zoom und Auswahl |
| [entwurf.rs](../src/entwurf.rs) | Eigenes JSON-Format mit Versions- und Projektbindung |
| [fem/](../src/fem/) | Vernetzung, Elemente, Gleichungssystem und Referenztests |

## Windows

Mit vollständigem Rust- und C-Werkzeugsatz funktionieren die Cargo-Befehle aus der [Startanleitung](../README.md). Alternativ reicht in PowerShell `./Bauen.ps1 test`, anschließend `./Bauen.ps1 start`. Der Schalter `-Offline` setzt einen vorbereiteten Cargo-Cache voraus.

Ein vorhandener Satz Windows-GNU-Werkzeuge kann über `-Werkzeuge` oder die Prozessvariable `KIONOV_RUST_TOOLS` angegeben werden. Dazu gehören die Toolchain `stable-x86_64-pc-windows-gnu`, die Binutils in `ucrt64/bin`, Zig in `zig/ziglang/zig.exe` und die Adapter `kplan-cc.exe` und `kplan-ar.exe` im Werkzeugverzeichnis. Beide Adapter verwenden den Quelltext [zig.rs](../Werkzeuge/zig.rs). Das Skript setzt die benötigten Prozessvariablen für einen Aufruf und stellt sie anschließend zurück. Dieser Weg ist optional.

## Lokale Tests

Die Tests legen eine kleine synthetische SQLite-Datei für den Import an und prüfen auch Fehlerfälle. Dazu kommen die fachliche Rechen- oder Eingabeprobe, die Gruppierung nach Geschoss, der Entwurfswechsel, die Suche sowie die Navigation mit mehreren Fensterbreiten. Ein Entwurf wird nach dem Schreiben neu eingelesen. Eine fremde Revision darf ihn nicht übernehmen.

Zum Prüfen im Fenster das Menü wechseln, eine leere Suche testen, eine Kennung wählen, eine Notiz ändern und einen Projektwechsel abbrechen. Die Änderung muss erhalten bleiben. Entwurf als neue Datei speichern, erneut öffnen und das Originalprojekt auf identischen Inhalt prüfen. Die Statuszeile unterscheidet Beispiel und schreibgeschützte Quelle.

Die Sichtprobe in diesem Repository stammt aus der nativen Windows-Anwendung. Die Layouttests arbeiten zusätzlich mit virtuellen Eingaben. Ein Cross-Check für Linux ersetzt keinen Start auf dem Zielgerät. Eine vollständige Abnahme in Grat, auf Touchgeräten, mit Screenreader und in weiteren Sprachen steht aus.

## Grenzen des aktuellen Stands

P27 bleibt der feste Regressionstest. Für eigene Modelle gelten die [Rechengrenzen](Fachstand.md). Der synthetische Test `geneigter_fluegel_mit_oeffnung` verbindet eine Wand mit einer L-förmigen Decke. Die Decke hat 20 m² Bruttofläche und eine Öffnung von 1 m². Bei 3 kN/m² ergeben sich 57 kN Reaktion. Der Test vergleicht die fünf gemeinsamen Knoten, den Reaktionsvektor und die Verschiebungen vor und nach einer räumlichen Drehung. Die Prüfung umfasst auch eine verwundene Kontur, einen Zellenschnitt und eine Überlappung. Eine Bemessungsfreigabe gibt es dafür nicht.

Das Programm verwendet keine Telemetrie und benötigt für die lokalen Beispiele keinen Netzzugriff. Aus Quellstand und Nutzertexten können vertrauliche Daten in einem selbst gespeicherten Entwurf entstehen. Nur synthetische Testfälle in dieses Repository aufnehmen. Das betrifft auch Bildschirmfotos und Ausgaben der Kommandozeile.

## Gemeinsame 3D-Ansicht

Die Kamera, Rasterung und Objektauswahl stammen aus [KIONOV.ansicht3d](https://github.com/KION-OV/ansicht3d). Der [Versionsnachweis](../module/ansicht3d.json) gehört zur mitgelieferten [Bibliothek](../module/ansicht3d/). Damit funktioniert der Build ohne benachbarten Checkout. Änderungen am allgemeinen 3D-Kern bitte zentral einreichen. Eine neue geprüfte Version wird mit der Anleitung im Engine-Repository übernommen.

Die fachliche Quelle für Aufträge und Rückgaben ist [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan/blob/main/Plan-Rust/Test/BAU-01/Fachmodule.md). Teste Änderungen mit synthetischen Modellen und prüfe dabei Revision, Objektbezug und Auswahl.
