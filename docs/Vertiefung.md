# KIONOV.struct · Gesamtmodell und FEM

[Start](../README.md) · [Produktanforderungen](Produkt.md) · [System und Ergebnis](Design.md)

**Anwendungsbereich**

Die Rechenprobe ist auf das fest vorgegebene synthetische Gebäude P27 beschränkt. Sie demonstriert die Kopplung aller Geschosse in einem linearen System. Die Ergebnisse eignen sich zur Softwareprüfung. Sie dürfen weder für eine Bemessung noch als Nachweis eines realen Gebäudes verwendet werden.

## Vom PLAN-Stand zum System

1. [netz.rs](../src/fem/netz.rs) prüft den eingebetteten [Modellstand](../beispiele/PLAN-P27.json) und den [Auftrag](../beispiele/uebergabe.json). Die Referenzen müssen zusammenpassen. Eine Teilauswahl oder eine fehlende Wand stoppt den Versuch.
2. Der lokale Regelvorschlag ordnet 36 Stützen, 54 Träger und 17 Dachstäbe den Stabachsen zu. Zwei Decken und zwei Wände bilden die vier Flächen. Gleiche Knotenkoordinaten werden im gesamten Gebäude zusammengeführt. Alle 111 Quellbauteile müssen im Netz vertreten sein.
3. Das Fenster zeigt den Vorschlag und die wählbaren Annahmen. Verfügbar sind drei Netzstufen, zwei Deckendicken und gelenkige oder eingespannte Fußpunkte. Eine Änderung am System hebt den alten Vorschlag auf. Das System muss vor einem neuen Lauf erneut betrachtet werden.
4. [element.rs](../src/fem/element.rs) bildet lokale Stab- und vereinfachte Rechteckschalenmatrizen. Die Wände des Testmodells liegen in der X/Z-Ebene. Die Eingaben sind fest in kN und m definiert. Der Versuch setzt für alle Elemente einen isotropen linearen Werkstoff mit E = 30.000.000 kN/m² und ν = 0,2 an.
5. [solver.rs](../src/fem/solver.rs) assembliert eine gemeinsame Steifigkeitsmatrix. Die globale Cholesky-Zerlegung wird für beide rechten Seiten wiederverwendet. Der Lauf prüft freie Knoten, Diagonalen, Restkräfte und das Kräfte- und Momentengleichgewicht. Es gibt keine getrennte Lösung pro Geschoss.
6. [fach.rs](../src/fach.rs) führt die Berechnung außerhalb der Zeichenroutine in einem Hintergrundthread aus. Die Lastfaktoren ändern die lineare Überlagerung. Der Regler zur Vergrößerung wirkt nur auf die Darstellung. Draggen im Bild dreht das Modell.

## Reproduzieren

```sh
cargo test --locked fem::
cargo run --locked -- --fem 2
cargo run --locked -- --fem 4
cargo run --locked -- --fem 6
cargo run --locked -- --fem 4 --capture FE04.png --size 1440x900
```

Der CLI-Vergleich verwendet 18 cm Decken, eingespannte Lager und die beiden synthetischen Testlasten mit Faktor 1,0. T1 wirkt vertikal auf Decken und First, T2 horizontal an der oberen Ebene. Es ist kein automatisches Eigengewicht angesetzt. Die Summe der Kräfte lautet X = 30 kN, Y = 0 kN und Z = −780 kN. Die Werte unten gelten ausschließlich für diesen Prüfdatensatz. Die Knotenkennungen beginnen bei null.

| Referenz | Knoten | Globale Gleichungen | Knoten des Maximums | Max. Betrag der Verschiebung |
|---|---:|---:|---:|---:|
| [FE-02](../beispiele/FEM-2.json) | 176 | 912 | 4 | 0,259124 mm |
| [FE-04](../beispiele/FEM-4.json) | 552 | 2.952 | 185 | 0,349468 mm |
| [FE-06](../beispiele/FEM-6.json) | 1.120 | 5.952 | 279 | 0,375184 mm |

![Ergebnis der gemeinsamen Berechnung](Ergebnis.png)

Die Referenzdateien stammen aus der getrennten Python-Rechenprobe des KIONOV-Produktkatalogs. [Die Tests](../src/fem/mod.rs) vergleichen Knoten, Elemente, Lager, Verschiebungen, die Summe der Lasten und Reaktionen, jede Lagerreaktion und die lokalen Stabendmomente von UZ-04. Die absolute Toleranz beträgt 10⁻⁶ mm für die Verschiebungskomponenten und 10⁻⁵ kNm für die Stabendmomente. Die veränderten Maxima bei Netzverfeinerung bleiben sichtbar. Die Übereinstimmung mit den Testdateien ist eine Regressionsprüfung der Implementierung. Eine physikalische oder normative Validierung ist damit nicht erfolgt.

## Ausbauschritte

Die derzeitige .kplan-Leseschicht liefert Zeichenobjekte. Vor dem Einsatz an eigenen Gebäuden werden unter anderem belastbare Fachobjekte, Werkstoffe, Querschnitte, Exzentrizitäten, Anschlüsse, Gründungsannahmen, Bauteilöffnungen und freigegebene Lasten benötigt. Im späteren System muss jede Ableitung auf ihre Quelle verweisen. Die vollständige Abdeckung und eine explizite fachliche Bestätigung sind vor jedem produktiven Lauf zu prüfen.

Für einen späteren Fachkern stehen unabhängige Vergleichsfälle, Konvergenzkriterien, bauartspezifische Nachweise, Kombinationen, nichtlineare Effekte, Robustheitsprüfungen und eine fachliche Abnahme aus. Die Option `--fem` lehnt den gemeinsamen Aufruf mit einem fremden Projektpfad ab.
