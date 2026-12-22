# Aus dem Gebäudelauf zur Flächenbewehrung

Öffne das Tragwerk in STRUCT. Lege vor der Rechnung die Modellkennung fest, prüfe die Mittelflächen, Öffnungen und Verbindungen und ergänze Lasten und Kombinationen. Bestätige das Gesamtmodell und rechne das Gebäude unter **Netz und Lauf**. Die Ausgabe behält die PLAN-Revision, den Lauf und die Zuordnung der Dreiecke zu jeder realen Fläche bei.

Öffne [Bewehrung](Module.md) und wähle **Platten und Wände → Gesamtberechnung zuordnen**. Prüfe die Flächen in der Vorschau, übernimm die passenden Bauteile und gleiche Verlegeachsen, Baustoffe und Betonüberdeckung ab. Führe die Bemessung mit den zugehörigen Regelwerken durch. Der JSON-Bericht bleibt für den Vergleich mit früheren Projekten verfügbar. Eine nachträgliche Änderung am Tragwerk erfordert eine neue Zuordnung zum Rechenlauf.

## Datenvertrag

- `surfaceMembers` verwendet `kionov.surface-sections/1` im bisherigen JSON-Bericht. Die Rohwerte stehen bereits in `results[j].mitte[i]`, mit Lastfallnummer j und globalem Elementindex i, jeweils ab 0. Die Metadaten duplizieren diese Vektoren nicht.
- `memberId` benennt das tatsächlich vernetzte Bauteil. Bei einer abgeleiteten Mittelfläche zeigt `sourceId` auf das PLAN-Original. `projectId`, `modelId`, `revisionId`, `snapshotHash` und `run` trennen Modellstände. Ohne belegbaren Projektbezug lässt sich keine Fläche aus dem Bericht verknüpfen.
- `basisXYZ` enthält die drei lokalen Einheitsvektoren als Zeilen. `ringsM` beginnt mit dem Außenrand in globalen Metern einschließlich des Achsversatzes. Es folgen die tatsächlichen inneren Ränder. `faceIndices` verweisen auf `faces` und damit auf die Knoten in `pointsM`. `thicknessM` ist die Dicke der idealisierten Tragschicht.
- In der Elementmitte stehen Nx, Ny, Nxy in kN/m, Mx, My, Mxy in kNm/m und Qx, Qy in kN/m. Zug ist positiv. Das FEM integriert das Moment mit positivem z zur Seite der Flächennormalen. Ein positives Moment erzeugt dort Zug. Für die Bemessung mit positivem Moment bei Zug unten kehrt die Bewehrungsplanung die Momentenvorzeichen um. Bei umgekehrter Flächennormale werden auch die Achsen und die Querkraftrichtung transformiert. Die Elementkräfte gehören immer zu einer einzigen Kombination.
- Maßgebend ist die bestätigte, lineare Berechnung mit `designBasis`. Die importierende Seite überprüft die gewichtete Superposition gegenüber den ursprünglichen Lastfällen. Ein gekrümmter Flächenverband mit wechselnder Normalenrichtung bleibt gesperrt. Die elementweisen Werte ersetzen keine Untersuchung von Singularitäten, Netzabhängigkeit und örtlicher Lasteinleitung.

## Gegenrechnung

Der Integrationsfall `kplan::platten_test::schale_mit_oeffnung` erzeugt eine synthetische PLAN-Datei mit einer 5 × 4 m großen Schichtdecke, 240 mm Dicke und einer Öffnung von 1 × 1 m. Vier Ecklager stützen die Fläche. Die übrigen Hüllelemente sind als nicht mittragend dokumentiert. Bei 25 kN/m³ Wichte ergeben sich 114 kN Eigengewicht auf 19 m². Eine Nutzlast von 2 kN/m² ergibt 38 kN zusätzlich. Der Test gleicht beide Reaktionssummen getrennt mit der Flächenrechnung ab. In den Unterordnern DE und AT eines leeren Ausgabeordners können mit `STRUCT_PLATTE_ORDNER` die zugehörigen Entwürfe für die anschließende Bewehrungsprüfung gesichert werden.

Die Länderprofile dieses Vergleichs sind ausdrücklich synthetisch. Zur Projektanwendung gehören eine Prüfung der eingeführten Ausgaben und nationalen Ergänzungen und die jeweils zutreffenden fachlichen Einzelnachweise.
