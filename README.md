# KIONOV.struct

**Tragwerksplanung, FEM und Ausführungsplanung** · Entwicklungsstand 0.1.0

Tragwerk, Massivbau, Bewehrung, Holzbau, Stahlbau und Geotechnik arbeiten in einer Anwendung am selben Entwurf. Die [Fachbereiche](docs/Module.md) verbinden Rechenmodell, Werkplanung, Pläne und Berichte. Für die [3D-Ansicht](docs/Raum.md) verwendet STRUCT die aus der PLAN-Technik entwickelte [gemeinsame Bibliothek](module/ansicht3d/README.md).

[PLAN-Modell in 3D öffnen, schneiden und messen](docs/Ansicht3D.md)

## Bemessen und Ergebnisse weitergeben

Im [Nachweisplan](docs/Nachweisplan.md) lassen sich alle tragenden Teile des Gebäudelaufs den Fachnachweisen zuordnen. Die Prüfkarte zeigt die betroffenen Bauteile in 3D. Aus der Bauteilzeile gelangt man zum Verfahren, zur Kombination und zu den noch offenen Angaben. Die Prüfmappe enthält auch die örtlichen Wandfelder, Setzungslinien und gemeinsamen Querwege von Stahl- und Holzstäben.

Für einen vollständigen Lauf von der PLAN-Datei zur Statik die [Tragwerkserkennung](docs/Tragwerkserkennung.md), [Lastbilder](docs/Lastbilder.md), die [lokale Netzfolge](docs/Netzfolge.md), den [Gebäudevergleich](docs/Gebaeudevergleich.md) und die [Prüfmappe](docs/Pruefmappe.md) verwenden. Der Druckbericht und die Tabellen stammen aus demselben Rechenstand. Die drei öffentlichen Vergleichsobjekte bleiben als Mess- und Rechenproben gekennzeichnet.

Beginne mit der [Bauwerksprüfung](docs/Bauwerkspruefung.md). Sie erklärt die Geschossschnitte, die getrennten GZT- und GZG-Ergebnisse und die Abweichung von 35,16 % am Kellerwandfuß. Unter **Lager und Lastpfade** kannst du ein verändertes Geschossmoment bis zur einzelnen Auflagerkraft und ihrem Hebelarm verfolgen. Die Feldprüfung bezieht sich auf den bestätigten Gesamtlauf. Netzempfindliche Spitzen bleiben offen.

Mit der [Anschlusskontrolle](docs/Anschlusskontrolle.md) vergleichst du das direkte Schubfeld, eine zweite Auswertung aus dem Gleichgewicht und die übertragene Kraft. Lege am Wandfuß feste Abschnitte an und prüfe die angeschlossenen Schalen gemeinsam in einem räumlichen Freischnitt. Unter **Netz und Lauf → Lokal verdichten → Anschlussraum verdichten** lässt sich dafür der ganze Bereich mit einer frei wählbaren Zugabe verfeinern. Die Auswertung zeigt in 3D, wo die Auflösung entlang des Schnittrands am wenigsten zunimmt. Vergleiche dort die Kräfte und Verformungen bei gleicher Lage und Lastkombination. Endliche Auflagerflächen, optional mit Abheben, haben eine eigene Druck- und Momentenbilanz. Eine zweite Schalenformulierung lässt sich im Gesamtmodell wählen.

Über die [Gebäudeübernahme](docs/Gebaeude.md) und den [Lastmanager](docs/Lastmanager.md) gelangst du von den PLAN-Körpern und Räumen zu den Einwirkungen. Die Bauteilliste im Gesamtergebnis zeigt den zugehörigen Fall und die Netzabdeckung. Mit der [3D-Ansicht](docs/Raum.md) kannst du Unterschiede der Schubfelder und Verformungen lokalisieren. [Erdbeben](docs/Erdbeben.md) hat eigene Voraussetzungen und Lastfälle.

Die Bemessungsbereiche beziehen sich jeweils auf denselben bestätigten Gebäudelauf. Die Hinweise im jeweiligen Fachbereich erläutern die anwendbare Normgeneration, erforderliche nationale Projektangaben und offene Nachweise.

- [Räume belegen, Lastpläne dokumentieren und Bemessungsschnittgrößen auswerten](docs/Lastmanager.md)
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
- [Platten und Wände für die Bewehrung zuordnen](docs/Schalenuebergabe.md)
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

[Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und KI-Agent](docs/Anbindung.md)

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

Gib Projektname und Fachrevision ein. Unter **Bauteile** legst du Achsen und Flächen an. Ergänze Material, Anschlüsse, **Lager** und **Lastmanager**. Wähle **Netz und Lauf**, prüfe das vollständige System, trage die Prüfperson ein und bestätige den Rechenstand. Nach der gemeinsamen Rechnung kannst du unter **Ergebnis** Elemente auswählen und einen Bericht speichern. Strg+S sichert den bearbeitbaren Entwurf. Ein bestätigter Stand lässt sich mit `cargo run --locked -- --rechnen Entwurf.json` wiederholen. Für PLAN-Entwürfe ergänze den Pfad zur Quelldatei.

Beim ersten Start kannst du ohne KI arbeiten oder den [KI-Agenten einrichten](docs/Agent.md). Für lokale Regeln brauchst du kein Modell. Prüfe die Vorschau, korrigiere und übernimm sie oder verwirf sie. Die Anwendung erzeugt keine automatische Bemessungsfreigabe.

## Regression P27

Über **Öffnen → Campus Lindenhof** oder `--beispiel` erreichst du das getrennte Testgebäude.

Öffne den Systemvorschlag. Wähle FE-04, 18 cm und eingespannte Lager. Übernimm den Vorschlag, prüfe beide Wandscheiben und die Fußlager einzeln und starte „Gesamtes Modell berechnen“. Der Vergleichsfall mit 100 % T1 und 100 % T2 hat 552 Knoten und 2.952 Gleichungen. Die maximale Verschiebung liegt bei rund 0,3495 mm. Ändere T2 oder die Anzeigevergrößerung und vergleiche die Wirkung.

## Gesamtsystem berechnen

Im [Lastmanager](docs/Lastmanager.md) kannst du Schichtgewichte, Nutzungskategorien und Laststellungen auf die tatsächlichen Räume und Tragplatten verteilen. **Q** öffnet die Eingabe. Über **FEM** prüfst du den Bauwerksstand und startest die gekoppelten Fälle. **Ergebnisse** führt von den Schnittgrößen und Verformungen zum zugehörigen Fall und Ort in 3D. Der Druckbericht enthält das statische System, die Lastbilanz und die maßgebenden gleichzeitigen Werte.

`cargo run --locked -- --fem 4` löst den eingebetteten Prüfbau ohne Fenster. Netzstufen 2, 4 und 6 sind verfügbar. Die [Beschreibung der FEM](docs/Vertiefung.md) nennt Annahmen, Prüfdaten und Grenzen.

![Ergebnis der gemeinsamen FEM-Rechnung](docs/Ergebnis.png)

## Mit einem PLAN-Projekt arbeiten

Bei einem PLAN-Haus liest STRUCT die Geschosskoten einschließlich Untergeschossen, die Boden- und Geschossplatten, die Dachplatte und die Treppenöffnungen direkt aus dem Projektkopf. Die Kennungen aus dem PLAN-Register bleiben erhalten. Prüfe den Lastabtrag der Treppe und die Auflast des Bodenaufbaus separat.

Im Eingabefeld des KI-Agenten rechts kannst du mit einem normalen Satz nach dem ausgewählten Bauteil fragen oder eine Änderung vorschlagen lassen. Antworte im selben Feld auf Rückfragen. Der [Fachstand](docs/Fachstand.md) beschreibt den Modellanschluss, den Umfang der Vorschau und die getrennte Prüfung vor dem Gesamtlauf.

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Mögliche Tragachsen je Geschoss“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

Der [3D-Arbeitsplatz](docs/Raum.md) verbindet räumliche Eingabe, Gesamtmodell, Lastfälle, FE-Netz und Ergebnisse. **D** öffnet die große Ansicht. **+ 3D** schaltet die mitlaufende Ansicht über den Formularen um. Der WGPU-Renderweg aus KIONOV.plan zeigt Querschnitte mit Hohlräumen, Bewehrungslagen, Lastzonen und Stabschnittgrößen entlang der Achse. Unter **Eingabe** setzt du auch Punktlager, Linienlager und Starrarme direkt in 3D. Lasten kannst du vor der Übernahme räumlich prüfen und später am Modell versetzen oder kopieren. **Änderungen** zeigt Unterschiede zum früheren PLAN-Stand, zum gespeicherten Entwurf oder zum letzten Bearbeitungsschritt. Gebettete Platten zeigen Sohldruck und Setzung je Knoten. **FE-Netz → Netzqualität** zeigt die Werte der Netzprüfung direkt am Element. **Hülle** vergleicht Lastfälle und Kombinationen an jeder Stelle. Ein Klick öffnet den maßgebenden Fall. **Messstelle** hält die Station für den Fallwechsel fest. In den **Eigenschaften** führen die beiden Grenzwerte im Bildausschnitt zum Einzelfall. Mit **Strg+K** springst du zu „My Stab“, einem bereits berechneten Fall oder einer gespeicherten 3D-Ansicht. Unter **Sicht** lassen sich Bauteile ausblenden, transparent darstellen oder mit einer Schnittbox eingrenzen. **Min / Max** zeigt den zugehörigen Fall und die Stelle im Modell, bei linearen Balken auch die Biegelinie im Feld. Die **Prüfkarte** verbindet Befunde aus der Bemessung mit den Bauteilen und dem passenden Fachformular. Eigenformen stehen nach einer passenden Knick- oder Erdbebenanalyse bereit. Über **Planvergleich** lassen sich passende Flächen- und Stützenpläne mit dem Entwurf vergleichen. **Zahlen** beschriftet die Messstellen im Bild. **Sicht → Geschossabstand** zieht Geschosse zur Durchsicht auseinander. **Sicht → Modellbild als PNG** sichert ein lokales Bild mit Projekt- und Fallbezug. Unter **Sicht** merkst du Ansichten samt Schnitt, Fall und Prüfnotiz im Entwurf. `--ansicht Name` öffnet einen gespeicherten Ausschnitt. Mit `--cpu` startet die lokale CPU-Ansicht.

Im Arbeitsbereich liegen die Ansichten **3D**, **Grundriss**, **Objekte** und **System** über der Fachfläche. Bei PLAN-Projekten wechselt die Infoleiste zwischen der Quelle und dem lokalen Tragwerk. Links führt die Werkzeugpalette zu Eingabe, Rechnung und Bemessung. Der Projektbrowser darunter zeigt Geschosse und Bauteile. Bei weniger Platz bleiben die Symbole oder das Menü **Werkzeuge**. Klicke den aktiven Reiter **Eigenschaften** oder **KI-Agent** erneut an, um die Spalte zu schließen. **Eigenschaften** bearbeitet das lokale Tragwerk. Änderungen heben die Rechenbestätigung auf. Die PLAN-Quelle bleibt unverändert.

- **G**, **O** und **Z** öffnen Grundriss, Objektliste und eingepasste Ansicht. **Bild auf/ab** wechselt im Modell das sichtbare Geschoss.
- **S** oder **F** legt einen Stab oder eine Fläche an. Geometrie und Fachwerte anschließend vervollständigen. **B**, **L**, **Q**, **N**, **E** öffnen Bauteile, Anschlüsse und Lager, Lasten, Netz und Lauf oder Ergebnisse. Die Buchstabenkürzel ruhen in Eingabefeldern.
- **Strg+J** oder ein Rechtsklick im Grundriss öffnet den **KI-Agenten**. Wähle Auswahl oder Gesamtmodell. **/** zeigt Textvorschläge, **Enter** startet den Auftrag und **Umschalt+Enter** beginnt eine neue Zeile. Auf Wunsch speichert **Gespräch im Entwurf speichern** die letzten sechs Fragen und Antworten im lokalen Entwurf. Die Vorschau lässt sich im Grundriss mit dem bisherigen Stand vergleichen und vor der Übernahme korrigieren. Die Übernahme ergibt einen Rücknahmeschritt.
- **Strg+K** sucht Werkzeuge, Bemessungsbereiche und Bauteile. Freitext kann als letzter Treffer in den Agentendialog übernommen werden. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Zum Wiederöffnen zuerst denselben PLAN-Stand laden.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. Bei schmalem Fenster liegen Auswahl und KI-Agent unter **Details**.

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

Im Ergebnis wählst du Stäbe und Flächen per Klick oder über die Objektbilanz aus. Unter „Knoten und Elementkräfte“ stehen die Werte desselben Gebäudelaufs. Unter **Netz und Lauf → Zusätzlich mit feinerem Netz gegenrechnen** lässt sich ein zweiter Gesamtlauf mit denselben Lasten vorbereiten. Die [Gegenrechnung](docs/Rechenbericht.md) enthält die Änderung an gleichen Orten und die ungemittelten Spitzen. „Netzvergleich“ vergleicht außerdem bereits berechnete Stufen. Das [Arbeitsprotokoll](docs/Fachstand.md) beschreibt den Prüfablauf und die Grenzen der neun Pakete.

Mit `cargo run --locked -- --vorschlag Entwurf.json` erhältst du aus einem gespeicherten P27-Systemvorschlag einen lokalen JSON-Entwurf gemäß [Koordination](docs/Koordination.md). Bei gespeicherter Berechnungsanforderung wird das Gebäude in diesem separaten Prozess neu gelöst. Die Ausgabe enthält dann auch das Bauteilergebnis von UZ-04. Es erfolgt keine Übertragung.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 11 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Für einseitige Lager, Zug- oder Druckstäbe und Balken II. Ordnung siehe [Lastschritte und Eingabegrenzen](docs/Fachstand.md#lastschritte-und-einseitige-wirkung). Dort ist auch die manuelle Klärung von PLAN-Profilwänden und Schichtdecken beschrieben.

[PLAN-Profile in bearbeitbare Mittelflächen überführen](docs/Fachstand.md#plan-wandprofile-und-schichtdecken) beschreibt die Vorschau, die Zuordnung zur Geschossplatte, die Material- und Lastübernahme und den Ergebnisbezug.

[Dachgebundene Wandköpfe](docs/Fachstand.md#dachgebundene-wandköpfe) erläutert die automatische Dachunterseite, manuelle Höhenstationen und die optionale starre Kopplung.

### Fachentwurf direkt öffnen

`kionov-struct.exe Traeger.kplan --entwurf Tragwerk.json` öffnet die bearbeitbare Fachansicht mit dem gespeicherten Stand. Beim Öffnen gelten dieselben Prüfungen wie beim manuellen Laden. Eine abweichende Revision wird abgewiesen. Es startet keine automatische Rechnung oder Freigabe.

`kionov-struct.exe Traeger.kplan --rechnen Tragwerk.json` berechnet einen bestätigten Stand erneut und schreibt den JSON-Bericht auf die Standardausgabe. [Stabschnitte und Übergabe an die Bewehrungsplanung](docs/Fachstand.md#stabschnitte-und-übergabe-an-rebar) erläutert Stationsraster, Schnittufer und Geltungsbereich.

### Einwirkungen und Kombinationen

Unter „Lasten“ lassen sich Hochbaukombinationen für DE und AT aus Basisfällen erzeugen und vor dem Gesamtlauf prüfen. Nationale Faktoren und Lastwerte brauchen projektbezogene Fundstellen. [Bedienung, Rechenbereich und Bericht](docs/Fachstand.md#einwirkungen-im-hochbau) erläutern die Voraussetzungen und Grenzen.

### Lasten aus EN 1991

Unter **Lasten** lassen sich Schichten, Nutzlaststellungen, Schnee und Wind auf Stäbe und Flächen ansetzen. [Lastassistenten, Quellen und Rechengrenzen](docs/Lastmodelle.md) erklären die Eingaben, die Berücksichtigung von Öffnungen und den Umgang mit Revisionen.

## Lizenz

Für den [Quellcode von KIONOV.struct](https://github.com/KION-OV/struct) gilt die [GNU Affero General Public License](LICENSE) ausschließlich in Version 3 (`AGPL-3.0-only`). Die [gemeinsame 3D-Engine](https://github.com/KION-OV/ansicht3d) verwendet [dieselbe Lizenz](module/ansicht3d/LICENSE).

Für die mitgelieferten Schriften [Inter](assets/Inter-Lizenz.txt) und [Montserrat](assets/Montserrat-Lizenz.txt) sowie die [Lucide-Symbole](assets/Lucide-Lizenz.txt) gelten die jeweils verlinkten Lizenzen. Weitere Abhängigkeiten behalten ihre eigenen Lizenzen.
