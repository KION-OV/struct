# Rechenbericht zum Gesamtmodell

## Vorgehen

1. Ein PLAN-Projekt oder ein eigenes Tragwerk öffnen. In den Lasten die passende Normgeneration, Land, Bundesland, Einwirkungen, Quellen und Faktoren erfassen.
2. Unter **Netz und Lauf** prüfen, bestätigen und das Gebäude berechnen. Unter **Bemessung** lassen sich die Nachweise auswählen. Der Zusatz **angelegt** bedeutet nur, dass Daten zu diesem Fachbereich im Entwurf stehen.
3. Unter **Ergebnis** einen neuen Dateipfad mit der Endung `.html` eingeben und **Druckbericht als HTML speichern** wählen. Das Dokument enthält die Grafiken und Druckstile vollständig und lädt nichts aus dem Netz. Im Druckdialog A4 quer wählen.
4. Über **Rechendaten als JSON speichern** zusätzlich die vollständigen Zahlenwerte sichern. Für die Weiterverwendung in REBAR den JSON-Bericht zusammen mit derselben PLAN-Revision verwenden.

Die Oberfläche kann den Status der fachlichen Ergebnisprüfung mitführen. Ein Stapellauf erzeugt einen ungeprüften Bericht. Beim Wiederöffnen des Fachentwurfs die zugehörige PLAN-Datei mitgeben. Lokale Tragwerke funktionieren ohne Projektdatei.

```powershell
kionov-struct.exe Projekt.kplan --rechnen Tragwerk.json --pruefbericht Rechenbericht.html
kionov-struct.exe Projekt.kplan --rechnen Tragwerk.json > Rechenbericht.json
```

Die HTML-Ausgabe legt ausschließlich eine neue Datei an. Die Umleitung des zweiten Befehls folgt den Regeln der verwendeten Shell. Vorhandene Dateinamen dabei vermeiden.

## Auswertung

Das erste Blatt zeigt den unverformten Gebäudeentwurf in zwei Projektionen. Die nachfolgenden Abschnitte enthalten Bearbeitungsstände, die verwendeten Materialwerte im Tragmodell, Lager, Belastung, Kombinationen, Kräftebilanz, Verformungen und Reaktionen. Reaktionsmomente sind in der globalen Bilanz auf den Modellursprung bezogen. Die Lagertabelle führt pro Auflager die sechs gleichzeitigen Werte am Knoten.

Die Schnitthülle enthält vollständige, zusammengehörige Kraftvektoren. Bei Stäben sind Minimum und Maximum mit Ort und Schnittseite angegeben. Bei Schalen werden je Teilfläche und Fallgruppe die maßgebenden Beträge an den Elementmitten mit ihrem Vorzeichen ausgewiesen. Für Detailberechnungen alle maßgebenden Laststellungen und die einzelnen Elementwerte aus den Rechendaten verwenden. Die Anzeige rundet.

Der fachliche Anhang verwendet dieselben Berechnungsobjekte wie die maschinenlesbare Ausgabe und bewahrt die Zuordnung zum Rechenlauf. **Berechnung gesperrt** verlangt neue oder korrigierte Eingaben. **Prüfbedarf** weist auf offene Aussagen, überschrittene Kriterien oder Hinweise aus den Fachmodulen hin. **Ergebnisdaten vorhanden** trifft keine Aussage über die Erfüllung sämtlicher Anforderungen. **Nicht angesetzt** ist keine Feststellung, dass eine Untersuchung entfallen darf.

## Temperaturbrand und Einwirkungen

Ein Brand kann als eigener außergewöhnlicher Fall ohne zusätzliche mechanische Kraft eingegeben werden. Dafür **Temperaturbrand ohne Ersatzkraft** wählen, die Einwirkung als Ad einordnen, die zulässigen Begleitanteile bestimmen und die Behandlung thermischer Zwängungen belegen. Der Fallname muss eindeutig sein. Das Programm verlangt eine außergewöhnliche Kombination mit mechanischem G- oder Q-Anteil. Branddauern, Exposition und Querschnittswiderstände sind in der jeweiligen Fachbemessung anzugeben.

Dieser Weg setzt einen begründeten Entfall oder eine separat nachgewiesene Behandlung der indirekten thermischen Einwirkungen voraus. Eine temperaturabhängige nichtlineare Berechnung des ganzen Tragwerks führt der lineare Gebäudelauf nicht aus. Grundlage der Abgrenzung ist [EN 1991-1-2, Abschnitt 4](https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=223).

## Einzelfundament an REBAR übergeben

Die Lagergruppe nach dem FEM-Lauf wählen und binden. Unter **Gründung** für STR den zugehörigen ULS_STR-Fall auswählen. Bei Verwendung in REBAR ausdrücklich prüfen und bestätigen, dass der Eingang ausschließlich Oberbaukräfte enthält. Das Programm fügt das Gewicht des Fundamentkörpers, die Erdauflast und den Wasserdruck genau einmal gemäß den eingegebenen Faktoren hinzu. Falls diese Lasten schon im Modell enthalten sind, zunächst die Lastaufteilung korrigieren.

Die Rechendaten enthalten `foundationDesign.planReference`, die örtlich transformierten Oberbaukräfte `atBaseLocal`, deren Herkunft `sourceCombination` und die getrennten Beiträge an der Sohle. Bei manuellen Kräften bleibt `sourceCombination` leer. Das Programm führt keine Umwidmung von GEO oder EQU in STR durch. Für den Baugrund sind die geotechnischen Grenzzustände zusätzlich zu untersuchen.

## Material und Berechnungsart

Aluminium und Verbundbau nutzen die geometrischen Profilwerte des FEM-Modells. Für Aluminium wird im Stabergebnis `aluminiumSection` gespeichert. Eine gleichzeitige Zuordnung zu EC3 oder einem anderen Baustoff sperrt den Export. Eine als Verbundträger erfasste Achse erhält den EC4-Nachweis mit Bauphasen. Ein im Stahlbau ausdrücklich zusätzlich angelegter EC3-Vergleich wird separat ausgewiesen. Fehlen an einem reinen Stahlprofil die Bemessungsangaben, bleibt der Stab als gesperrt aufgeführt.

Der Bericht enthält die gewählte globale Eigenwertrechnung in `elasticBuckling`. Der kritische Faktor `alphaCr` gilt für das Lastbild und das diskretisierte System. Die Ergebnisse enthalten die Eigenform und die Angaben zum Netzvergleich. Die [Netzstudie](Knicklast.md) zeigt den Einfluss von Zelltyp und Teilung auf den Beullastfaktor. Die lokale Bauteilbemessung bleibt erforderlich.

Für Stahlbetonstützen enthält `columnDesign.planReference` bei vorliegender Modellkennung denselben PLAN-Bezug wie die Gründung. `members` führt je Stütze die Eingabe, die gleichzeitig auftretenden Druckkräfte und Momente und die Berechnung nach beiden Achsen oder einen Sperrgrund auf. Manuell erfasste Schnittsätze sind nicht automatisch für eine Übernahme in die Bewehrungsplanung geeignet.

## Anwendungsbereich

Die Rechenverfahren verwenden die jeweils dokumentierten Ausgaben der ersten Normgeneration. Bei fehlenden Angaben zu den national festgelegten Parametern sind projektbezogene Belege erforderlich. Das anwendbare Landesrecht und der maßgebende Stichtag bleiben Teil der Fachprüfung. Beispiele für die Zuordnung sind die [Bayerischen Technischen Baubestimmungen](https://stmb.bayern.de/buw/baurechtundtechnik/bautechnik/eingefuehrtetechnischebestimmungen/index.php) und die [Umsetzung der OIB-Richtlinien in Tirol](https://www.tirol.gv.at/bauen-wohnen/zentrale-baudienste/baupolizei/harmonisierung-der-technischen-bauvorschriften-oib-richtlinien-1-6/). Die [Information von Austrian Standards zum Übergang der Eurocodes](https://www.austrian-standards.at/de/standardisierung/standards-verstehen/eurocodes) erläutert den Wechsel der Normgeneration.
