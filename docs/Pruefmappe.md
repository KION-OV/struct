# Die Statik aus einem Rechenstand zusammenstellen

## Vom Entwurf zur Mappe

1. In **Tragwerk** die vollständige Objektbilanz und die [Systemableitung](Tragwerkserkennung.md) prüfen. Die Herkunft bleibt auch bei lokal ergänzten Teilen sichtbar. Die Ausgangsdatei von PLAN bleibt schreibgeschützt.
2. Unter **Lastmanager** die Einwirkungen mit Beleg und Verwendungszweck prüfen. Die [Lastbilder](Lastbilder.md) unterscheiden Einzelansatz, gemeinsame Laststellung und zulässige Kombination. Ein Raumfilter ändert die angesetzte Menge nicht.
3. Unter **Netz und Lauf** lokale Anschlüsse, Geschosswege, Freischnitte und die [Netzfolge](Netzfolge.md) vorbereiten. System fachlich prüfen und den vollständigen Lauf starten. Ein veralteter Stand ist neu zu rechnen.
4. In den **Ergebnissen** die Lastbilanz und die Abweichungen prüfen. Über **Vergleich mit Berechnung oder Messung** können [Referenzwerte](Gebaeudevergleich.md) am selben Bauwerk ergänzt werden. Beim Klick auf **Ort im Modell** wird die zugehörige Stelle mit dem vollständigen Fall ausgewählt.
5. Mit **Prüfmappe erstellen …** einen übergeordneten Ordner wählen. STRUCT legt einen neuen Ordner mit dem gekürzten Laufkennzeichen an und ergänzt bei Namenskonflikten eine laufende Nummer. **Mappe prüfen …** erwartet den entstandenen Unterordner. Die Ergebnisprüfung ist eine eigene Handlung. Sie erteilt keine Freigabe.

Bei erneuter Berechnung über die Kommandozeile muss der Ordner für die neue Mappe noch frei sein. Die dritte Zeile zeigt die Variante für ein lokal gespeichertes Modell.

```powershell
kionov-struct.exe Haus.kplan --rechnen Tragwerk.json --pruefmappe Statik-01
kionov-struct.exe --mappe-pruefen Statik-01
kionov-struct.exe --rechnen LokalesTragwerk.json --pruefmappe Statik-02
```

`Statik.html` ist ein lokal lesbarer, druckbarer Bericht. Im Verzeichnis am Anfang stehen auch die Tabellen zum Öffnen bereit. `Rechendaten.json` enthält den vollständigen technischen Bericht mit Einzelangaben. `Inhalt.json` wird zuletzt geschrieben und beim Lesen separat ausgewertet. Für jeden Eintrag werden Bytezahl und SHA-256 sowie bei Tabellen die Anzahl der Datenzeilen abgeglichen. Der Prüfbefehl liest den Projekt- und Laufbezug aus den Rechendaten zurück und meldet auch unerwartete Dateien. Ein abgebrochener Export ohne Inhaltsliste ist unvollständig. Kopien, Notizen und zurückkommende Prüfwerte neben dem Ausgabeordner ablegen.

Die Dateiliste kann selbst geändert werden. Der Abgleich ersetzt weder eine vertrauenswürdige Signatur noch eine unabhängige fachliche Prüfung. Für den späteren Nachvollzug auch Entwurf und unveränderte PLAN-Datei mit gesicherten Zugriffsrechten aufbewahren. STRUCT publiziert die Unterlagen nicht und fügt die Quelldatei nicht automatisch bei. Lokale Mappen können vertrauliche Projektdaten enthalten.

## Tabellen lesen

Jede Datei enthält ausschließlich Daten aus einem Lauf. Der letzte Nummernblock zählt die Teilstücke mit jeweils höchstens 900 000 Datenzeilen. Tabellen ohne Zeilen entfallen. UTF-8 mit BOM, Semikolon als Trennzeichen, Dezimalkomma. JSON-Vektoren stehen als Text mit Dezimalpunkt in einer Zelle. Kennungen beim Einlesen als Text behandeln. Die CSV-Ausgabe maskiert formelartige Textanfänge. Fehlende Werte bleiben leer. Ein numerischer Nullwert bleibt eine Null.

| Tabelle | Bedeutung und Prüfweg |
| --- | --- |
| 01 Fälle | Reihenfolge, Familie, Leiteinwirkung, tatsächlich verwendete Faktoren, Last, Reaktion, Rest. Bei II. Ordnung das Zusatzmoment im Bericht beachten. |
| 02 Knoten | Alle Knoten in globalen Metern, alle Fälle, Verschiebungen in mm und Drehungen in rad. |
| 03 Auflager | Lagerkräfte und -momente am Knoten. Für eine gemeinsame Bilanz die Hebel zum gleichen Bezugspunkt mitführen. |
| 04 Stabenden | Lokale Elementendkräfte an beiden Enden mit Knotenbezug. Die beiden Enden haben unterschiedliche Schnittufer. |
| 05 Stabschnitte | Wirkung am positiven x-Ufer des linken Stabteils. Station in m ab A. An Sprüngen bleiben der linke und rechte Grenzwert getrennt. Nur für auswertbare Stäbe. |
| 06 Schalenmitten | Ungemittelte lokale Membran-, Momenten- und Querkräfte je Elementmitte, mit Knotenfolge. Die Achsen und der Verlauf zu den Rändern stehen in den Rechendaten. |
| 07 Hüllen | Je Bauteil und Familie beide Extreme am tatsächlichen Ort mit vollständigem gleichzeitigem Vektor und Fall. Unterschiedliche Zeilen dürfen nicht zu einem einzigen Lastfall kombiniert werden. |
| 08 Lasten | Jede erfasste Last am Empfänger, Herkunft, Geschoss und globaler Kraft- und Momentenvektor. Die Ermittlung und Sonderlasten sind unter `loadManager.verification` dokumentiert. |
| 09 Anschlüsse | Körper, Kraftübertragungen über starre Arme, äußere Kräfte, Reaktionen und Knotenreste am Anschluss. |
| 10 Gegenrechnung | Zuordnung, Differenz, Projektgrenze und offene Gründe pro Messstelle. Eine fehlende Grenze erlaubt keine Aussage zur Einhaltung. |
| 11 Schnitte | Knotenbilanz, geometrische Lastgrenze mit Korrektur und offene Fälle. Bezug am jeweiligen Schnittpunkt. |
| 12/13 Schwingungen | Formen, Rest, effektive Massen, Drehbeteiligung, zugeordnete Mess- und Rechenwerte mit Abweichungen. |
| 14 Relativwege | Beide Enden, Vektordifferenz, ausgewählte Richtung, Geschossdrift und projektbezogene Grenzen. |
| 15 Anschlussräume | Getrennte Schalenbeiträge der Knotenbilanz, des rohen Felds, der Schubkorrektur und des ausgeglichenen Felds. |
| 16 Nachweisplan | Alle tragenden Bauteile mit Auftrag, bestätigtem Umfang, Fachbericht und Zeilenindex, Ergebnis, belegten und fehlenden Fällen, offenen Netzvergleichen und Konflikten. |
| 17 Setzungslinien | Jede Netzquerung einer Messlinie mit Interpolationsgewichten und Setzung je Kombination. Der größte Knotendruck bezieht sich auf die gesamte gebettete Platte. |
| 18 Wandfelder | Maßgebende geprüfte Stelle je Schalenzuschnitt mit den acht gleichzeitigen Schnittgrößen in Wandachsen. Die Schubobergrenze ist eine zusätzliche Schranke. |
| 19 Querweg | Betrag und gemeinsames Grenzverhältnis von y und z bei Stahl- und Holzstäben mit Ort, Zeitstufe, Einzelfall und gegebenenfalls Kriechanteil aus der zugehörigen quasi-ständigen Kombination. |
| 20 Wandbilanz | Für jeden zusammenhängenden Abschnitt und jedes Schnittufer getrennt, je sechs Wirkungen im zugpositiven Bezug mit geometrischer Lastkorrektur, Feldintegral, Differenz und angegebenem Vergleichsziel. |

Die [Arbeitsanleitung zum Nachweisplan](Nachweisplan.md) beschreibt die Prüfgrenzen. Ob ein Lastfall ausgewertet wurde, ergibt sich aus dem zugehörigen Rechenweg. Die Anzahl der Hüllwerte erlaubt keinen Rückschluss auf die vollständige Abdeckung der Fälle.

Netzknoten, Elemente und Fallindizes beginnen bei 0. Die in der Ansicht durchnummerierten Schwingungsformen beginnen bei 1. Die globalen Sechservektoren sind Fx, Fy, Fz in kN, anschließend Mx, My, Mz in kNm. Für Schalen beziehen sich die Resultierenden auf einen Meter. Ein lokaler Maximalwert nahe einer Singularität ist keine belastbare Querschnittsgröße. Zusammen mit den [Schnittkontrollen](Anschlusskontrolle.md) die Breite, beide Seiten, die Lastgrenze und den Netzvergleich beurteilen.

## Grenzen

Das aufbereitete HTML hat eine Größenbegrenzung von 128 MiB. Bei sehr großen Läufen den vollständigen Maschinenbericht mit `--rechendaten` als eigene Datei ausgeben, sofern der Lauf im Speicher darstellbar ist. Eine nicht erzeugte Prüfmappe gilt als offen. Die Mappen enthalten keine Auftragsrechte, Bau- oder Prüfvermerke einer externen Stelle.
