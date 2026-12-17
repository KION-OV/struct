# Fachstand · KIONOV.struct

Der ausführbare Gebäudelauf ist auf die synthetische Struktur in `base.structure` von P27 begrenzt. Die übrigen Einträge in `base.objects` sind modulübergreifende Katalogverweise. Es gibt keine Freigabe zur Bemessung.

## PLAN und lokale Bearbeitung

**STRUCT-01** bilanziert alle eingelesenen Zeichenobjekte aller Ebenen oder alle 111 P27-Strukturobjekte. Die Ansicht eines Geschosses begrenzt ausschließlich den Grundriss. Der Rechenweg prüft die Menge der Quellkennungen gegen die Stäbe und Schalen. Nur der P27-Referenzfall mit den vorgesehenen Varianten ist rechenbar. Bei offenen oder abweichenden Angaben erscheint „Entwurf“.

Die SQLite-Leseschicht bleibt schreibgeschützt. Format 2 verwendet für die bestehenden Zeichnungsfelder Meter. Der lokale Leser erkennt optional `lengthUnit` mit m oder mm und `modelId` im Projektkopf. Die Fachergänzung `structure` neben `item` ist ein lokaler Vorschlag für PLAN. Sie ist im Rust-Typ [Quelle](../src/bilanz.rs) definiert. Sie ergänzt die 2D-Punkte um Achse, Höhenbereich, Kontur, Aussparungen, Material, Anschluss, Rolle, Annahmen und Lastangaben. Für die Geometrie gilt die Längeneinheit des Projektkopfs. `exzentrizitaet_m` ist stets in Metern. Die Klassen COLUMN, BEAM, WALL, SLAB, ROOF, CORE, OPENING und FOUNDATION benötigen den vollständigen Format-2-Grunddatensatz. Andere konsistente Klassen bleiben unter ihrer Kennung sichtbar. Ungültige Datensätze stoppen den Import. Die produktive Lieferung dieser Erweiterungen, Transformationen und einer vollständigen Liste physischer IDs steht aus.

**STRUCT-02 und 03** verwenden lokale Regeln. Reine Zeichenlinien, Maße und Kreise mit offener Zuordnung können als nichttragend übernommen werden. Manuelle Anpassungen sind zunächst geschützt. Mit Strg+Z lassen sie sich zurücknehmen. Eine entsperrte Anpassung wird bei erneuter Anwendung durch die Regel oder den Quellwert ersetzt. Die beiden P27-Wandscheiben und die Fußlager sind vor der Rechnung zu bestätigen. Räumliche Achsenden mit bis zu 12 mm Spalt werden bei der Auswahl markiert. Es gibt keine automatische Überbrückung. Der Netzgraph prüft die Erreichbarkeit von Lagern. Mechanische Instabilität wird zusätzlich im Löser geprüft. Frei definierbare Gelenke, Federn, alternative Lastpfade und eine KI-Anbindung sind offen.

## Rechenprobe

**STRUCT-04** führt T1 und T2 mit globalen Richtungen. Faktoren lassen sich als nummerierte Paare im Entwurf speichern. Lastquellen und Eigengewicht sind pro Objekt vormerkbar. Eine doppelte Eigenlast wird gemeldet. P27 verwendet ausschließlich die eingebauten Testlasten ohne Eigengewicht. Der separate Lasttest verteilt 72 kN auf vier Ecken. Freie Lastaufträge und ein automatischer Ansatz aus Rohdichten fehlen.

**STRUCT-05 und 06** prüfen Rechteckgeometrie, nahe Knoten, Lagerpfade und das Matrixprofil. Bei mehr als 256 MiB Profilspeicher bricht die Rechnung vor dessen Reservierung ab. Ein Abbruch entfernt den Auftrag aus dem Ergebnisspeicher und unterbricht die Faktorisierung. Der Netzversuch mit rechteckiger Öffnung zeigt 88 Zellen und eine freie Innenkante. Die Öffnung ist kein Bestandteil des P27-Laufs. Allgemeine Aussparungen, Teilanschlüsse und verzerrte Schalen sind noch nicht unterstützt.

**STRUCT-07** zeigt globale Verschiebungen, Auflagerreaktionen, lokale Stabendkräfte und ungeglättete innere Knotenkräfte normal zur Schale. Das sind keine Spannungsnachweise. Der Sprung zur maßgebenden Einzellast bezieht sich auf den größten Betrag von uz im gewählten Objekt. Eine vollständige Hüllkurve aller Schnittgrößen fehlt. Der Referenzlauf FE-06 liefert an UZ-04 sechs Stäbe und sieben Knoten. Die Ausgabe `memberResult` enthält Achse, Querschnitt und Verschiebungen in m, lokale Kräfte in kN und Momente in kNm. Die Reihenfolge je Stabende ist N, Vy, Vz, Mt, My, Mz. Die Referenz bleibt ungeprüft mit `designApproved=false` und `release=null`. REBAR übernimmt die Umrechnung in mm.

**STRUCT-08** vergleicht die verfügbaren Netzstufen der Sitzung für gleiche Lager, Dicke und Faktoren. Die Änderung bezieht sich auf das vorherige verfügbare Maximum. Zusätzlich gibt es R-01 und den Vergleich mit den eingecheckten Referenzdaten. Eine unabhängige fachliche Validierung und ein Nachweis der Netzkonvergenz fehlen.

**STRUCT-09** vergleicht beim erneuten Öffnen im selben Projekt die eingelesenen Geometrien und Fachdaten je Kennung. Der neue Stand beginnt mit leerem Entwurf. Bei unveränderten Objekten wird auf Metadaten hingewiesen. Vor Astra-Übernahme und Entwurfsladen wird der gespeicherte Stand erneut geprüft. Bei Änderungen bleiben alte Entwürfe an die alte Revision gebunden. Automatische Migration, Auswirkungen realer Revisionen auf den Solver und der produktive Rückkanal sind offen.

## Übergabe

`--check` listet die Objektbilanz lokal. Die Ausgabe kann Projektdaten enthalten. `--vorschlag` verwendet ausschließlich den [P27-Auftrag](../beispiele/uebergabe.json) und schreibt `request` und `result` auf die Standardausgabe. Die Vorgangskennung bleibt als `undoRef` erhalten. Der Aufruf ändert weder PLAN noch den Fachentwurf. Die produktive Übergabe braucht die bestätigte Modellidentität, den gemeinsamen Snapshot und Berechtigungen gemäß [Koordination](Koordination.md). Ein SQLite-Revisionsprüfwert allein genügt dafür nicht.
