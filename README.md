# KIONOV.struct

**Tragwerksplanung und FEM** · Entwicklungsstand 0.1.0

Gesamtsystem aus 107 Stabachsen und vier Flächen bilden, Lager und Deckendicke ändern, beide Testlasten gemeinsam lösen und das Ergebnis drehen.

[Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und Astra](docs/Anbindung.md)

![Laufende Windows-Anwendung KIONOV.struct mit dem synthetischen Teststand](docs/Arbeitsplatz.png)

## Starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung mit OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/struct.git
cd struct
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. Das Programm startet direkt mit Beispieldaten. Ein weiterer Checkout, ein Server und ein API-Schlüssel sind für diesen Stand entbehrlich.

## Ausprobieren

Öffne den Systemvorschlag. Wähle FE-04, 18 cm und eingespannte Lager. Übernimm den Vorschlag, prüfe beide Wandscheiben und die Fußlager einzeln und starte „Gesamtes Modell berechnen“. Der Vergleichsfall mit 100 % T1 und 100 % T2 hat 552 Knoten und 2.952 Gleichungen. Die maximale Verschiebung liegt bei rund 0,3495 mm. Ändere T2 oder die Anzeigevergrößerung und vergleiche die Wirkung.

**Entwicklungsgrenze**

Für die FEM ist nur der synthetische Prüfbau P27 zugelassen. Die automatische Tragwerksableitung aus beliebigen Projekten und die Bemessung stehen aus.

Astra verwendet hier lokale Regeln. Vorschläge lassen sich prüfen, übernehmen und zurücknehmen. Ein KI-Dienst ist noch nicht angebunden. Der [Produktentwurf](docs/Produkt.md) beschreibt den geplanten Ausbau.

## Gesamtsystem berechnen

`cargo run --locked -- --fem 4` löst den eingebetteten Prüfbau ohne Fenster. Netzstufen 2, 4 und 6 sind verfügbar. Die [Beschreibung der FEM](docs/Vertiefung.md) nennt Annahmen, Prüfdaten und Grenzen.

![Ergebnis der gemeinsamen FEM-Rechnung](docs/Ergebnis.png)

## Mit einem PLAN-Projekt arbeiten

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Mögliche Tragachsen je Geschoss“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Zum Wiederöffnen zuerst denselben PLAN-Stand laden.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. Bei schmalem Fenster liegen Auswahl und Astra unter **Details**.

Beispieldaten und reale Projekte bleiben getrennt. Der Import erschließt die gespeicherten Zeichenobjekte. Er liefert noch keine vollständige semantische Übergabe zwischen den Programmen.

## Entwickeln und prüfen

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
cargo run --locked -- --check
cargo run --locked -- --check "Projekt.kplan"
cargo run --locked -- --capture Sichtprobe.png --size 1440x900
cargo run --locked -- --grat
```

`--check` gibt lokal eine JSON-Zusammenfassung aus. Bei echten Projekten kann sie Projektangaben enthalten. Für Screenshots einen freien Dateinamen wählen. `--grat` zeigt den App-Rahmen ohne zweite Wortmarke. Eine Integration in die Systemleiste wird dadurch nicht simuliert.

**Objektbilanz und Ergebnis**

Öffne unter „System und FEM“ die Objektbilanz. Prüfe Quelle, Tragfunktion, Versatz, Material, Lastquellen und Verbindungen. „Nächster Befund“ führt zum nächsten offenen Punkt. Änderungen bleiben im lokalen Entwurf. Eine abweichende Zuordnung sperrt den P27-Lauf. Die realen PLAN-Stände bleiben auf die Modellprüfung beschränkt.

Im Ergebnis wählst du Stäbe und Flächen per Klick oder über die Objektbilanz aus. Unter „Knoten und Elementkräfte“ stehen die Werte desselben Gebäudelaufs. „Netzvergleich“ vergleicht bereits berechnete Stufen. Das [Arbeitsprotokoll](docs/Fachstand.md) beschreibt den Prüfablauf und die Grenzen der neun Pakete.

Mit `cargo run --locked -- --vorschlag Entwurf.json` erhältst du aus einem gespeicherten P27-Systemvorschlag einen lokalen JSON-Entwurf gemäß [Koordination](docs/Koordination.md). Bei gespeicherter Berechnungsanforderung wird das Gebäude in diesem separaten Prozess neu gelöst. Die Ausgabe enthält dann auch das Bauteilergebnis von UZ-04. Es erfolgt keine Übertragung.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 11 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Internes KIONOV-Projekt. Die mitgelieferten Schriften und Symbole behalten ihre jeweiligen [Lizenzhinweise](assets/).
