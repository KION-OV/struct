# Rechenbericht zum Gesamtmodell

## Vorgehen

1. Ein PLAN-Projekt oder ein eigenes Tragwerk öffnen. In den Lasten die passende Normgeneration, Land, Bundesland, Einwirkungen, Quellen und Faktoren erfassen.
2. Unter **Netz und Lauf** prüfen, bestätigen und das Gebäude berechnen. Unter **Bemessung** lassen sich die Nachweise auswählen. Der Zusatz **angelegt** bedeutet nur, dass Daten zu diesem Fachbereich im Entwurf stehen.
3. Unter **Ergebnis** einen neuen Dateipfad mit der Endung `.html` eingeben und **Druckbericht als HTML speichern** wählen. Das Dokument enthält die Grafiken und Druckstile vollständig und lädt nichts aus dem Netz. Im Druckdialog A4 quer wählen.
4. Über **Rechendaten als JSON speichern** zusätzlich die vollständigen Zahlenwerte sichern. Die [Bewehrungsplanung](Module.md) kann die Rechnung direkt übernehmen. Einen älteren JSON-Bericht nur mit passender PLAN-Revision vergleichen.

Die Oberfläche kann den Status der fachlichen Ergebnisprüfung mitführen. Ein Stapellauf erzeugt einen ungeprüften Bericht. Beim Wiederöffnen des Fachentwurfs die zugehörige PLAN-Datei mitgeben. Lokale Tragwerke funktionieren ohne Projektdatei.

```powershell
kionov-struct.exe Projekt.kplan --rechnen Tragwerk.json --pruefbericht Rechenbericht.html
kionov-struct.exe Projekt.kplan --rechnen Tragwerk.json > Rechenbericht.json
```

Die HTML-Ausgabe legt ausschließlich eine neue Datei an. Die Umleitung des zweiten Befehls folgt den Regeln der verwendeten Shell. Vorhandene Dateinamen dabei vermeiden.

## Auswertung

Das erste Blatt zeigt den unverformten Gebäudeentwurf in zwei Projektionen. Die nachfolgenden Abschnitte enthalten Bearbeitungsstände, die verwendeten Materialwerte im Tragmodell, Lager, Belastung, Kombinationen, Kräftebilanz, Verformungen und Reaktionen. Reaktionsmomente sind in der globalen Bilanz auf den Modellursprung bezogen. Die Lagertabelle führt pro Auflager die sechs gleichzeitigen Werte am Knoten.

Der [Lastmanager](Lastmanager.md) ergänzt das Raumbuch, Lastpläne mit Öffnungen, Schichtrechnungen, Laststellungen und die Abgrenzung gegenüber den bisherigen Flächenlasten. Die Raumsummen enthalten nicht alle Gebäudelasten. Die Gesamtbilanz je Lastfall erfasst zusätzlich die freien Lastzeilen, Eigengewichte und sonstigen Lastquellen. Kräfte und Momente beziehen sich auf die dokumentierten Achsen. Beim nichtlinearen Lauf ist auch das ausgegebene Zusatzmoment zu berücksichtigen.

In der Tabelle der Bauwerksantwort bleiben Basisfälle, freie Kombinationen, GZT und die einzelnen GZG-Familien getrennt. Knotenwege und die absolute Verschiebung im Stabfeld können unterschiedliche Maxima haben. Bei geeigneten Stäben wird zusätzlich die Abweichung von der verschobenen Sehne A–B bestimmt. Die Zahlen in `buildingResponse` stammen aus demselben Gesamtmodell wie die Einzelwerte unter `results`. Eine Hülle ist kein gleichzeitig wirkender Lastzustand.

### Gegenrechnung mit feinerem Netz

Unter **Netz und Lauf** kannst du **Zusätzlich mit feinerem Netz gegenrechnen** anwählen. Erhöhe die Teilung oder verkleinere die Zielweite. Die vorgeschlagene Änderung ist eine editierbare Arbeitshilfe. Optional kannst du einen zweiten Ergebnisauszug für ein einzelnes tragendes Bauteil auswählen. **Gesamtes Netz prüfen** baut die beiden Netze auf. Die Eingaben gehören zum Prüfwert des Entwurfs. Prüfe Knoten, Elementanzahl und Qualität beider Netze, bevor du den Lauf bestätigst.

Es folgen zwei vollständige Gebäuderechnungen nacheinander. Lasten und Kombinationen bleiben gleich. Für ein nichtlineares Modell gelten die eingegebenen Schritte und Konvergenzkriterien in beiden Läufen. Das Programm prüft, ob die resultierenden äußeren Kräfte und Momente in jedem Fall übereinstimmen. Änderungen der Geometrie, fehlende Flächen, ein abgebrochener Lauf oder ein unvollständiges Kontrollnetz verhindern die gemeinsame Auswertung. Für die Berechnung ohne Vergleich die Option abwählen, das Netz erneut prüfen und bestätigen.

Öffne unter **Ergebnis** die **Gegenrechnung**. Vergleiche je Fall zuerst die vorzeichenbehafteten Betragsspitzen und ihre Lage. Die rechte Spalte zeigt die größte betragsmäßige Änderung am gleichen Ort mit ihrem Vorzeichen, berechnet als Kontrollwert minus Ausgangswert.

- Für Verschiebungen gelten an gleicher Stelle ausschließlich übereinstimmende FE-Knoten. Die Spitzen enthalten zusätzlich die rekonstruierbaren Stabfeldwerte. Der Vergleich erfindet keine Wege an fehlenden Knoten.
- Bei geeigneten geraden Stäben werden die Stationen beider Netze und beide Grenzwerte an Zwischenknoten berücksichtigt. Der Vergleich verwendet das Gleichgewicht unter der tatsächlichen konstanten Linienlast. Für gekrümmte Stäbe und Stäbe nach Theorie II. Ordnung bleibt die Gegenüberstellung innerer Schnittkräfte offen.
- Bei Schalen bleibt die rohe Spitze des feineren Netzes sichtbar. Für den Vergleich am selben Ort werden die acht lokalen Komponenten über die Fläche des ursprünglichen Dreiecks gemittelt. Die Anteile folgen aus den Schnittflächen mit Dreiecken desselben Bauteils bei gleicher Mittelfläche, Dicke und Achsrichtung. Die Flächenbilanz wird in beiden Richtungen geprüft. Erst aus dem gemittelten Tensor werden der größte Hauptmomentenbetrag und der Querkraftbetrag bestimmt. Änderungen an Öffnungsecken und Punktlagern sind gesondert zu beurteilen.

Im JSON stehen die Vorgaben unter `system.kontrollnetz`, der Vergleich unter `meshStudy`. Der Ausgangslauf bleibt die Grundlage von `results` und allen Nachweisen. Die Identität des Vergleichsmodells steht in `comparisonRun`. Pro Fall enthalten `rows` die beiden Spitzen und `largestChange` die gleichörtliche Vergleichsstelle. Beim Flächenmittel verweist `index` auf das Ausgangsdreieck. Die Paare in `weights` enthalten jeweils den nullbasierten Index im Kontrollnetz und den Anteil an der Gesamtfläche. Die Geometrie steht in `refinedFaces`, die zugehörigen ungemittelten Vektoren des Falls in `refinedShellValues`. Für ein gewähltes Bauteil steht der zusätzliche Auszug unter `member`. Der Entwurf speichert die Parameter. Beim erneuten Rechnen werden beide Netze aus dem Modell aufgebaut. Weder ein kleines Residuum noch ein geringer Unterschied zwischen zwei Netzen begründet eine Freigabe.

### Schnittgrößen und Nachweise

Die Schnitthülle enthält vollständige, zusammengehörige Kraftvektoren. Bei Stäben sind Minimum und Maximum mit Ort und Schnittseite angegeben. Bei Schalen werden je Teilfläche und Fallgruppe die maßgebenden Beträge an den Elementmitten mit ihrem Vorzeichen ausgewiesen. Für Detailberechnungen alle maßgebenden Laststellungen und die einzelnen Elementwerte aus den Rechendaten verwenden. Die Anzeige rundet.

Der fachliche Anhang verwendet dieselben Berechnungsobjekte wie die maschinenlesbare Ausgabe und bewahrt die Zuordnung zum Rechenlauf. **Berechnung gesperrt** verlangt neue oder korrigierte Eingaben. **Prüfbedarf** weist auf offene Aussagen, überschrittene Kriterien oder Hinweise aus den Fachmodulen hin. **Ergebnisdaten vorhanden** trifft keine Aussage über die Erfüllung sämtlicher Anforderungen. **Nicht angesetzt** ist keine Feststellung, dass eine Untersuchung entfallen darf.

## Temperaturbrand und Einwirkungen

Ein Brand kann als eigener außergewöhnlicher Fall ohne zusätzliche mechanische Kraft eingegeben werden. Dafür **Temperaturbrand ohne Ersatzkraft** wählen, die Einwirkung als Ad einordnen, die zulässigen Begleitanteile bestimmen und die Behandlung thermischer Zwängungen belegen. Der Fallname muss eindeutig sein. Das Programm verlangt eine außergewöhnliche Kombination mit mechanischem G- oder Q-Anteil. Branddauern, Exposition und Querschnittswiderstände sind in der jeweiligen Fachbemessung anzugeben.

Dieser Weg setzt einen begründeten Entfall oder eine separat nachgewiesene Behandlung der indirekten thermischen Einwirkungen voraus. Eine temperaturabhängige nichtlineare Berechnung des ganzen Tragwerks führt der lineare Gebäudelauf nicht aus. Grundlage der Abgrenzung ist [EN 1991-1-2, Abschnitt 4](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=223).

## Einzelfundament für die Bewehrungsplanung zuordnen

Die Lagergruppe nach dem FEM-Lauf wählen und binden. Unter **Gründung** für STR den zugehörigen ULS_STR-Fall auswählen. Für die Bewehrungsplanung ausdrücklich prüfen und bestätigen, dass der Eingang ausschließlich Oberbaukräfte enthält. Das Programm fügt das Gewicht des Fundamentkörpers, die Erdauflast und den Wasserdruck genau einmal gemäß den eingegebenen Faktoren hinzu. Falls diese Lasten schon im Modell enthalten sind, zunächst die Lastaufteilung korrigieren.

Die Rechendaten enthalten `foundationDesign.planReference`, die örtlich transformierten Oberbaukräfte `atBaseLocal`, deren Herkunft `sourceCombination` und die getrennten Beiträge an der Sohle. Bei manuellen Kräften bleibt `sourceCombination` leer. Das Programm führt keine Umwidmung von GEO oder EQU in STR durch. Für den Baugrund sind die geotechnischen Grenzzustände zusätzlich zu untersuchen.

## Material und Berechnungsart

Aluminium und Verbundbau nutzen die geometrischen Profilwerte des FEM-Modells. Für Aluminium wird im Stabergebnis `aluminiumSection` gespeichert. Eine gleichzeitige Zuordnung zu EC3 oder einem anderen Baustoff sperrt den Export. Eine als Verbundträger erfasste Achse erhält den EC4-Nachweis mit Bauphasen. Ein im Stahlbau ausdrücklich zusätzlich angelegter EC3-Vergleich wird separat ausgewiesen. Fehlen an einem reinen Stahlprofil die Bemessungsangaben, bleibt der Stab als gesperrt aufgeführt.

Der Bericht enthält die gewählte globale Eigenwertrechnung in `elasticBuckling`. Der kritische Faktor `alphaCr` gilt für das Lastbild und das diskretisierte System. Die Ergebnisse enthalten die Eigenform und die Angaben zum Netzvergleich. Die [Netzstudie](Knicklast.md) zeigt den Einfluss von Zelltyp und Teilung auf den Beullastfaktor. Die lokale Bauteilbemessung bleibt erforderlich.

Für Stahlbetonstützen enthält `columnDesign.planReference` bei vorliegender Modellkennung denselben PLAN-Bezug wie die Gründung. `members` führt je Stütze die Eingabe, die gleichzeitig auftretenden Druckkräfte und Momente und die Berechnung nach beiden Achsen oder einen Sperrgrund auf. Manuell erfasste Schnittsätze sind nicht automatisch für eine Übernahme in die Bewehrungsplanung geeignet.

## Anwendungsbereich

Die Rechenverfahren verwenden die jeweils dokumentierten Ausgaben der ersten Normgeneration. Bei fehlenden Angaben zu den national festgelegten Parametern sind projektbezogene Belege erforderlich. Das anwendbare Landesrecht und der maßgebende Stichtag bleiben Teil der Fachprüfung. Beispiele für die Zuordnung sind die [Bayerischen Technischen Baubestimmungen](https://stmb.bayern.de/buw/baurechtundtechnik/bautechnik/eingefuehrtetechnischebestimmungen/index.php) und die [Umsetzung der OIB-Richtlinien in Tirol](https://www.tirol.gv.at/bauen-wohnen/zentrale-baudienste/baupolizei/harmonisierung-der-technischen-bauvorschriften-oib-richtlinien-1-6/). Die [Information von Austrian Standards zum Übergang der Eurocodes](https://www.austrian-standards.at/de/standardisierung/standards-verstehen/eurocodes) erläutert den Wechsel der Normgeneration.
