# Ein PLAN-Gebäude gemeinsam berechnen

Das Arbeitsblatt unter **Bauteile → PLAN-Gebäude** liest die Geometrie aus der geöffneten KPLAN-Datei. Bearbeitet wird nur der STRUCT-Entwurf. Das Arbeitsblatt ist an den Inhalt der Quelldatei gebunden. Die Anwendung trennt die Vorschau von der Übernahme in das Tragwerk.

## Von der Geometrie zum Lastweg

Unter **Bauteile → PLAN-Gebäude** kannst du neue, noch unveränderte Körper gruppieren. Prüfe je Gruppe die Objektliste, Tragwirkung, Höhe, Dicke und Herkunft. Die Option zur Trennung nach Geschossen verhindert eine pauschale Zuordnung über mehrere Ebenen. Nur ausgewählte Gruppen werden vorbereitet. Abweichende Einzelentscheidungen, bestehende Gewichtslasten, Profilkörper, Bögen und offene Annahmen bleiben in der Einzelbearbeitung.

Für gerade rechteckige Träger, Dachstäbe und Stützen sind die Achse, beide Querschnittsmaße, der Versatz und die Freigaben an A und B maßgebend. Bei Stützen ist die Bauteilhöhe kein zweites Querschnittsmaß. Das Eigengewicht ergibt sich aus der tatsächlichen Stablänge mal Breite, Höhe und Wichte. Querschnitt und Achse in der Vorschau prüfen.

Ein optionaler Lageransatz sucht auf der eingegebenen Höhenkote untere Wandkanten und Stabenden. Translationen und Federn pro Richtung sowie den Beleg angeben. Drehungen bleiben dabei frei. Punkt- und Linienfedern haben unterschiedliche Einheiten und erfordern getrennte Eingaben. Bestehende Lager und Bettungen werden geschützt. Bei Versätzen, Gelenken oder Bettungen den Lastweg vom Bauteil bis zum Lager kontrollieren. Die Vorschau lässt sich mit dem Anlegen der [Räume im Lastmanager](Lastmanager.md) verbinden.

Kontrolliere bei der Übernahme die gesamte Liste, verbleibende offene Positionen und die Lastbilanz. Eine fachliche Bestätigung und die Rechnung folgen separat. Im Ergebnis sind jetzt [physische Schnitte, Messfelder und begründete Netzgrenzen](Bauwerkspruefung.md) verfügbar.

1. **Arbeitsblatt anlegen** und das Bauteil über Auswahl, Modell oder „Nächste ohne Zuordnung“ öffnen. Bei gleicher Art und Dicke kann eine Vorgabe auf mehrere Bauteile übertragen werden. Die Auswahl über weitere Geschosse und das Ersetzen bearbeiteter Einträge jeweils ausdrücklich einschalten.
2. Für ebene tragende Wände und Platten Material, E-Modul, Querdehnzahl, Wichte und Lastfälle festlegen. Bei geschosshohen Wänden verbindet die Berechnung die Bezugsflächen der Platten. Für das Wandgewicht gilt die tatsächlich vorhandene lichte Wandzone. Öffnungen werden abgezogen. Geschoss-, Dach- und Gründungsplatten rechnen mit ihrem Nettoumring.
3. Zusätzliche Aufbauten werden der angegebenen Rohplatte zugeordnet. Feste Trennwände erzeugen abschnittsweise Streckenlasten mit Abzug der Öffnungen. Füllungen wie Fenster und Türen sind eigene Gewichtsansätze. Der Treppenansatz verteilt die vertikale Last aus der horizontal projizierten Fläche hälftig an Fuß und Kopf des Einfeldlaufs. Er berücksichtigt weder Einspannmomente noch eine aussteifende Wirkung des Laufs.
4. Eine Quelle ohne eigenen Lastansatz braucht einen Grund. Bauteile mit besonderen Wandprofilen oder nicht abgebildeter Tragwirkung einzeln modellieren. Die Vorschau zeigt Zuordnungen und Lastsummen. **Bauteile und Lasten übernehmen** ersetzt nur die zum Arbeitsblatt gehörenden, unveränderten Daten. Eine abweichende Last derselben Quelle muss vorher geklärt werden. Beim Lösen des Arbeitsblatts die verbleibenden Ansätze im Modell beachten.
5. Die Lastweiterleitung, Aussteifung, gelenkigen und starren Verbindungen und die Lagerung eigenständig einrichten. Für den Baugrund stehen [Flächenbettung](Bettung.md) und [Linienlager](Brettsperrholz.md) zur Verfügung. Die [Einwirkungen](Einwirkung.md) einschließlich Alternativen und Kombinationsregeln für Ort, Nutzung und Ausgabestand festlegen. Im Arbeitsblatt gibt es keine automatische Wahl des Baurechts.
6. Unter **Netz und Lauf** die räumliche Verbindung der Bauteile kontrollieren, Eingaben bestätigen und das gesamte Tragwerk rechnen. Änderungen in der Vorschau sind noch keine Änderung des berechneten Tragwerks. Für die [Bewehrungsplanung](Module.md) die eindeutige Modellkennung prüfen und die Gesamtberechnung im selben Entwurf zuordnen.

## Netz und lokale Ergebnisse

Die optionale Zielweite in Metern teilt den gemeinsamen Rand zunächst an allen vorhandenen Anschlüssen und dann in Teilstrecken. Im Inneren werden weitere Punkte eingefügt und freie Dreiecksdiagonalen bei verbesserter Elementform getauscht. Öffnungen und erzwungene Anschlusskanten bleiben erhalten. Zu schlanke Zellen lösen zusätzliche Teilungen aus. Alte Modelle ohne Zielweite behalten bei zulässiger Form ihre bisherige Triangulation. Die Rasterteilung verfeinert anschließend jedes Dreieck gleichmäßig. Die Zielweite ist kein garantierter Höchstwert aller inneren Diagonalen.

Der JSON-Eintrag `meshQuality` beschreibt das verwendete Netz. Die Formzahl ist die längste Kante geteilt durch ihre zugehörige Höhe. Sie ist eine numerische Kenngröße. Eine Überschreitung der softwareseitigen Grenze 60 blockiert die ungeeignete Vernetzung. Der HTML-Bericht nennt den kleinsten Winkel, die größte Formzahl und die betroffenen Elemente. Die Elementnummern beginnen bei null.

Unter **Ergebnis → Netzvergleich** die letzte Folge verschiedener Netze desselben Projekts und derselben Systemeingabe betrachten. Ein anderer Lastfall ändert die angezeigte Zeile. Unter Beibehaltung der Eingabe die Zielweite verkleinern oder die Teilung erhöhen. Die Anwendung vergleicht den größten räumlichen Verschiebungsbetrag, die größte Absenkung in negativer globaler Z-Richtung und bei Schalen die größten Beträge des Hauptmoments und des Querkraftvektors in den Elementmitten. Wiederholungen eines identischen Netzes ersetzen dessen alte Zeile. Die Historie bleibt im Arbeitsspeicher. Die Maxima können an verschiedenen Stellen liegen. Ihre Positionen lassen sich am jeweiligen Wert ablesen.

Punktförmige Lasten, Einzellager und einspringende Ecken können lokal stark netzabhängige Schnittgrößen liefern. Der Vergleich glättet oder kappt keine Kräfte. Sobald die Spitzen weiter ansteigen, die reale Lasteinleitung, Lagerbreite und den lokalen Bereich mit einem passenden Modell untersuchen. Für eine Einführung siehe [Singularitäten im FEM-Modell](https://www.comsol.com/blogs/singularities-in-finite-element-models-dealing-with-red-spots).

## Softwarevergleich am Wohnhaus

Auf einem PLAN-Referenzstand mit 21 tragenden Wänden und vier Platten ergibt der gesonderte Vergleich der Einzelgewichte 5.604,955 kN ständig und 538,259 kN veränderlich. Er verwendet synthetische Eingaben für G und Q. Die folgende Übersicht enthält für die Absenkung die ungünstigste charakteristische Kombination. Sie vergleicht weder verschiedene Gebäude noch die Vollständigkeit der Einwirkungen.

| Zielweite | Knoten | Dreiecke | Absenkung | Quasi-ständige Absenkung |
|---|---:|---:|---:|---:|
| 1,00 m | 968 | 1.804 | 8,254 mm | 7,636 mm |
| 0,75 m | 1.595 | 3.032 | 8,522 mm | 7,876 mm |
| 0,50 m | 3.489 | 6.726 | 8,710 mm | 8,048 mm |
| 0,40 m | 5.326 | 10.362 | 8,761 mm | 8,099 mm |

Die letzten beiden Absenkungen unterscheiden sich um etwa 0,6 Prozent. Lokale Kraftspitzen an Anschlüssen reagieren empfindlicher. Für die Beispiele besteht keine Freigabe. Die Fassaden-, Dach-, Ausbau-, Bauzustands- und außergewöhnlichen Lasten sind am tatsächlichen Bauvorhaben gesondert nachzuweisen. Die private Projektdatei und lokale Berichte werden nicht mitgeliefert.
