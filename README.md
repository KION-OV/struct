# KIONOV.struct

[PLAN-Modell in 3D öffnen, schneiden und messen](docs/Ansicht3D.md)

**Tragwerksplanung und FEM** · Entwicklungsstand 0.1.0

## Bemessen und Ergebnisse weitergeben

Die Bemessungsbereiche beziehen sich jeweils auf denselben bestätigten Gebäudelauf. Die Hinweise im jeweiligen Fachbereich erläutern die anwendbare Normgeneration, erforderliche nationale Projektangaben und offene Nachweise.

- [PLAN-Gebäude gemeinsam berechnen und Netze vergleichen](docs/Gebaeude.md)
- [Einwirkungskatalog und Kombinationen](docs/Einwirkung.md)
- [Streckenlasten, Eigengewicht und Flächenbettung](docs/Bettung.md)
- [Kritischer Lastfaktor und Eigenformen des Gebäudes](docs/Knicklast.md)
- [Stahlbetonstützen und zweiachsige Interaktion](docs/Stahlbetonstuetzen.md)
- [Stahlbetonträger und Plattenbalken](docs/Betontraeger.md)
- [Stahlbetonwände und Höhenschnitte](docs/Betonwand.md)
- [Wand mit Fenster aus PLAN in Deutschland und Österreich](docs/Wandtest.md)
- [Stabwerke für D-Bereiche, Konsolen, Stürze und Knoten](docs/Stabwerk.md)
- [Spannbeton mit nachträglichem Verbund](docs/Vorspannung.md)
- [Stahlprofile, Stabstabilität und Verformungen](docs/Stahlbau.md)
- [Blechträger, wirksame Querschnitte, Querlast und Schubbeulen](docs/Blech.md)
- [Ermüdung von Stahlbauteilen](docs/Stahlermuedung.md)
- [Kaltgeformte U- und C-Profile](docs/Kaltprofil.md)
- [Stützenfüße und Verankerung in Beton](docs/Stuetzenfuss.md)
- [Holzbau mit Nutzungsklassen, Lastdauer und Kriechen](docs/Holzbau.md)
- [Ausklinkungen, Durchbrüche und Querzug im Holzbau](docs/Holzdetails.md)
- [Schwingungen und Verformungen von Holzdecken](docs/Holzdecke.md)
- [Holztafelwände mit Beplankung und Verankerung](docs/Holztafel.md)
- [Brettsperrholz mit Schichtaufbau und Linienlagern](docs/Brettsperrholz.md)
- [Erdbeben und Antwortspektrum](docs/Erdbeben.md)
- [Vertikalanteil, räumliches Spektrum und Geschossdrift](docs/Bebenraum.md)
- [Einzelfundamente und Baugrund](docs/Gruendung.md)
- [Pfahlgruppen mit starrer Kopfplatte](docs/Pfahlgruppe.md)
- [Stützwände, Erddruck und Wasser](docs/Stuetzwand.md)
- [Setzungen, Differenzverdrehungen und Grundwasser](docs/Baugrund.md)
- [Platten und Wände an KIONOV.rebar übergeben](docs/Schalenuebergabe.md)
- [Verbundträger und Bauzustände](docs/Verbund.md)
- [Mauerwerk mit Lasten aus den Schalen](docs/Mauerwerk.md)
- [Aluminium und Wärmeeinflusszonen](docs/Aluminium.md)
- [Stahlanschlüsse](docs/Stahlanschluss.md) und [Holzanschlüsse](docs/Holzanschluss.md)
- Brandbemessung für [Beton](docs/Betonbrand.md), [Stahl](docs/Stahlbrand.md) und [Holz](docs/Holzbrand.md)
- [Rechenbericht, außergewöhnliche Einwirkungen und Fundamentübergabe](docs/Rechenbericht.md)

Die Fachbereiche findest du in der Auswahl **Bemessung**. Eintrag und Nachweisstand sind getrennt. Das Ergebnis des bestätigten Gebäudelaufs lässt sich mit allen angelegten Fachberechnungen als druckbares HTML und als JSON ausgeben.

Für Stäbe werden A, Iy, Iz, J und der Schubmodul bei gewähltem Stahlprofil oder gesondertem G im Netz hinterlegt. Das Eigengewicht wird aus der tatsächlichen Querschnittsfläche bestimmt. Bei einem Stahlprofil kennzeichnet `envelopeM` nur die Außenmaße. Die Schnittstelle sperrt die Interpretation dieser Hülle als Vollrechteck aus Beton. Über `--entwurf` können lokale Tragwerke direkt und PLAN-gebundene Entwürfe zusammen mit ihrem unveränderten Projekt geöffnet werden.

## Einstieg

Erstelle ein Tragwerk oder öffne eine PLAN-Datei. Prüfe Stäbe, Polygonschalen, segmentierte Bögen und Wandflächen mit Öffnungen, Lager und Lasten gemeinsam, rechne das Gebäude und untersuche einzelne Bauteile im globalen Ergebnis. Der [Fachstand](docs/Fachstand.md) erklärt die Eingaben, Einheiten und Rechengrenzen.

[Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und Astra](docs/Anbindung.md)

![Laufende Windows-Anwendung KIONOV.struct mit dem synthetischen Teststand](docs/Arbeitsplatz.png)

## Starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung mit OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/struct.git
cd struct
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. Das Programm startet mit einem leeren Tragwerk. Ein weiterer Checkout, ein Server und ein API-Schlüssel sind für diesen Stand entbehrlich.

## Ein eigenes Projekt rechnen

Gib Projektname und Fachrevision ein. Unter **Bauteile** legst du Achsen und Flächen an. Ergänze Material, Anschlüsse, **Lager** sowie **Lasten**. Wähle **Netz und Lauf**, prüfe das vollständige System, trage die Prüfperson ein und bestätige den Rechenstand. Nach der gemeinsamen Rechnung kannst du unter **Ergebnis** Elemente auswählen und einen Bericht speichern. Strg+S sichert den bearbeitbaren Entwurf. Ein bestätigter Stand lässt sich mit `cargo run --locked -- --rechnen Entwurf.json` wiederholen. Für PLAN-Entwürfe ergänze den Pfad zur Quelldatei.

Astra verwendet lokale Regeln und auf ausdrücklichen Aufruf einen selbst betriebenen lokalen KI-Server. Prüfe die Vorschau, korrigiere und übernimm sie oder verwirf sie. Die Anwendung erzeugt keine automatische Bemessungsfreigabe.

## Regression P27

Über **Öffnen → Campus Lindenhof** oder `--beispiel` erreichst du das getrennte Testgebäude.

Öffne den Systemvorschlag. Wähle FE-04, 18 cm und eingespannte Lager. Übernimm den Vorschlag, prüfe beide Wandscheiben und die Fußlager einzeln und starte „Gesamtes Modell berechnen“. Der Vergleichsfall mit 100 % T1 und 100 % T2 hat 552 Knoten und 2.952 Gleichungen. Die maximale Verschiebung liegt bei rund 0,3495 mm. Ändere T2 oder die Anzeigevergrößerung und vergleiche die Wirkung.

## Gesamtsystem berechnen

`cargo run --locked -- --fem 4` löst den eingebetteten Prüfbau ohne Fenster. Netzstufen 2, 4 und 6 sind verfügbar. Die [Beschreibung der FEM](docs/Vertiefung.md) nennt Annahmen, Prüfdaten und Grenzen.

![Ergebnis der gemeinsamen FEM-Rechnung](docs/Ergebnis.png)

## Mit einem PLAN-Projekt arbeiten

Bei einem PLAN-Haus liest STRUCT die Geschosskoten einschließlich Untergeschossen, die Boden- und Geschossplatten, die Dachplatte und die Treppenöffnungen direkt aus dem Projektkopf. Die Kennungen aus dem PLAN-Register bleiben erhalten. Prüfe den Lastabtrag der Treppe und die Auflast des Bodenaufbaus separat.

Im Astra-Feld rechts kannst du mit einem normalen Satz nach dem ausgewählten Bauteil fragen oder eine Änderung vorschlagen lassen. Antworte im selben Feld auf Rückfragen. Der [Fachstand](docs/Fachstand.md) beschreibt den lokalen Grat-Anschluss, den Umfang der Vorschau und die getrennte Prüfung vor dem Gesamtlauf.

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Mögliche Tragachsen je Geschoss“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Zum Wiederöffnen zuerst denselben PLAN-Stand laden.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. Bei schmalem Fenster liegen Auswahl und Astra unter **Details**.

Beispieldaten und reale Projekte bleiben getrennt. Der Import erschließt die gespeicherten Zeichenobjekte. Fehlende Fachwerte ergänzt du im Entwurf. Über „PLAN-Auftrag verknüpfen“ wählst du einen zuvor in PLAN erteilten lokalen Auftrag. Nach der Ergebnisprüfung kannst du den Entwurf zur Übernahme in PLAN speichern.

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

Öffne unter „System und FEM“ die Objektbilanz. Prüfe Quelle, Tragfunktion, Versatz, Material, Lastquellen und Verbindungen. „Nächster Befund“ führt zum nächsten offenen Punkt. Änderungen bleiben im lokalen Entwurf. Offene Zuordnungen sperren den Lauf. Für P27 gelten zusätzlich die festen Referenzannahmen.

Für exzentrische Anschlüsse definiere unter „Anschlüsse und Lager“ das Armende am Bauteil und den Bezug am zweiten Bauteil oder Lager. Einzelmomente gibst du unter „Lasten“ am Angriffspunkt in kNm ein. Prüfe im Gesamtlauf die Kräfte, Momente und Drehungen beider Armknoten je Lastfall oder Kombination. [Eingabe, Vorzeichen und Grenzen](docs/Fachstand.md#exzentrische-anschlüsse)

Im Ergebnis wählst du Stäbe und Flächen per Klick oder über die Objektbilanz aus. Unter „Knoten und Elementkräfte“ stehen die Werte desselben Gebäudelaufs. „Netzvergleich“ vergleicht bereits berechnete Stufen. Das [Arbeitsprotokoll](docs/Fachstand.md) beschreibt den Prüfablauf und die Grenzen der neun Pakete.

Mit `cargo run --locked -- --vorschlag Entwurf.json` erhältst du aus einem gespeicherten P27-Systemvorschlag einen lokalen JSON-Entwurf gemäß [Koordination](docs/Koordination.md). Bei gespeicherter Berechnungsanforderung wird das Gebäude in diesem separaten Prozess neu gelöst. Die Ausgabe enthält dann auch das Bauteilergebnis von UZ-04. Es erfolgt keine Übertragung.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 11 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Für einseitige Lager, Zug- oder Druckstäbe und Balken II. Ordnung siehe [Lastschritte und Eingabegrenzen](docs/Fachstand.md#lastschritte-und-einseitige-wirkung). Dort ist auch die manuelle Klärung von PLAN-Profilwänden und Schichtdecken beschrieben.

[PLAN-Profile in bearbeitbare Mittelflächen überführen](docs/Fachstand.md#plan-wandprofile-und-schichtdecken) beschreibt die Vorschau, die Zuordnung zur Geschossplatte, die Material- und Lastübernahme und den Ergebnisbezug.

[Dachgebundene Wandköpfe](docs/Fachstand.md#dachgebundene-wandköpfe) erläutert die automatische Dachunterseite, manuelle Höhenstationen und die optionale starre Kopplung.

### Fachentwurf direkt öffnen

`kionov-struct.exe Traeger.kplan --entwurf Tragwerk.json` öffnet die bearbeitbare Fachansicht mit dem gespeicherten Stand. Beim Öffnen gelten dieselben Prüfungen wie beim manuellen Laden. Eine abweichende Revision wird abgewiesen. Es startet keine automatische Rechnung oder Freigabe.

`kionov-struct.exe Traeger.kplan --rechnen Tragwerk.json` berechnet einen bestätigten Stand erneut und schreibt den JSON-Bericht auf die Standardausgabe. [Stabschnitte und Übergabe an REBAR](docs/Fachstand.md#stabschnitte-und-übergabe-an-rebar) erläutert Stationsraster, Schnittufer und Geltungsbereich.

### Einwirkungen und Kombinationen

Unter „Lasten“ lassen sich Hochbaukombinationen für DE und AT aus Basisfällen erzeugen und vor dem Gesamtlauf prüfen. Nationale Faktoren und Lastwerte brauchen projektbezogene Fundstellen. [Bedienung, Rechenbereich und Bericht](docs/Fachstand.md#einwirkungen-im-hochbau) erläutern die Voraussetzungen und Grenzen.

### Lasten aus EN 1991

Unter **Lasten** lassen sich Schichten, Nutzlaststellungen, Schnee und Wind auf Stäbe und Flächen ansetzen. [Lastassistenten, Quellen und Rechengrenzen](docs/Lastmodelle.md) erklären die Eingaben, die Berücksichtigung von Öffnungen und den Umgang mit Revisionen.

## Lizenz

Für den [Quellcode von KIONOV.struct](https://github.com/KION-OV/struct) gilt die [GNU Affero General Public License](LICENSE) ausschließlich in Version 3 (`AGPL-3.0-only`). Die [gemeinsame 3D-Engine](https://github.com/KION-OV/ansicht3d) verwendet [dieselbe Lizenz](module/ansicht3d/LICENSE).

Für die mitgelieferten Schriften [Inter](assets/Inter-Lizenz.txt) und [Montserrat](assets/Montserrat-Lizenz.txt) sowie die [Lucide-Symbole](assets/Lucide-Lizenz.txt) gelten die jeweils verlinkten Lizenzen. Weitere Abhängigkeiten behalten ihre eigenen Lizenzen.
