# 3D-Arbeitsplatz

## Vom PLAN-Stand zum Ergebnis

In einem leeren lokalen Projekt startest du auf dem Raster direkt mit **Stab zeichnen** oder **Fläche zeichnen**. Eine PLAN-Datei öffnet die Raumansicht. **D** oder **3D** vergrößert sie. **System** zeigt die Fachformulare mit dem räumlichen Modell darüber. **+ 3D** schaltet die angeheftete Ansicht um. Ziehe am kurzen Griff unter dem Bild, um die Höhe zu ändern. Grundriss und Objektliste bleiben für die Kontrolle der Quelle verfügbar. In P27 erscheint die Ansicht bei der Rechenprobe.

- Ziehen dreht, Umschalt+Ziehen oder die mittlere Maustaste verschiebt, das Rad zoomt zum Zeiger. Doppelklick passt ein. **Sicht → Bauteile → Auf Auswahl zoomen** legt die Drehmitte auf das Bauteil. **Einpassen** hebt den Fokus auf. **Sicht** enthält Iso, XY, XZ und YZ und eine frei positionierbare Schnittebene parallel zu einer Hauptebene. Unter **Darstellung** findest du lokale Achsen, Kennungen, Lager und die Grafikeinstellungen.
- Klicke ein Bauteil im Bild oder im Projektbrowser an. Über **Strg+K** findest du Bauteile sowie 3D-Werkzeuge wie Öffnung, Lager, Lastbild oder Schnittebene. Die Bauteilsuche fokussiert im räumlichen Arbeitsplatz den Treffer. Bild auf und Bild ab wechseln die Geschosse. **Isolieren**, Geschoss und Schnitt verändern die Darstellung. **Filter lösen** zeigt das Gesamtmodell wieder. Für verdeckte Bauteile helfen der Browser und die Schnittebene. Die Objektkennung stammt aus dem Fachmodell. Die 3D-Ansicht verändert die PLAN-Datei nicht.
- Bei langen Kennungen zeigen der Browser und das Bild die Objektart und das Ende der Kennung. Der vollständige Bezug steht unter **Eigenschaften** und am Mauszeiger. Der Browser filtert auch nach Geschoss und Objektart. **Kennungen** blendet bevorzugt die Auswahl und weitere Beschriftungen ein, soweit Platz ist.
- **Sicht → Darstellung → PLAN-Referenzen** zeigt zugeordnete nichttragende Maße, Linien und Kreise auf der Geschossebene, Bodenaufbauten am oberen Rand, Treppen als Laufumriss und Licht- und Luftsymbole an der Geschossdecke. Die Symbolhöhe dient der Orientierung. Ein Klick auf die Zahl der Referenzen unter dem Bild schaltet diese Ebene ebenfalls um. Die Referenzen bleiben von den offenen Geometrieangaben getrennt.
- Über Rechtsklick oder **Sicht → Bauteile** blendest du mehrere Teile aus oder stellst ein Bauteil transparent. In diesem Modus kannst du durch das Bauteil hindurch auswählen. **Filter lösen** setzt die Sicht auf das Gebäude zurück.
- Mit **Sicht → Geschossabstand** ziehst du Geschosse grafisch auseinander. In PLAN-Projekten folgt die Reihenfolge dem Geschossbezug. Die oberste Dachplatte erhält eine eigene Stufe. Bei lokalen Entwürfen ordnet STRUCT die Geschossnamen nach der niedrigsten Bauteilkante. Nicht zuordenbare Teile bleiben auf ihrer Ausgangshöhe. **Zusammen** setzt die Ansicht zurück. In der auseinandergezogenen Ansicht werden Lager und Kopplungen ausgeblendet. Beim Zeichnen, Messen, Schneiden, Isolieren und Anzeigen des FE-Netzes, seiner Ergebnisse oder Eigenformen gelten wieder die Originalkoordinaten.
- Bei grafisch versetzten Geschossen führt **Originalhöhen für Schnittbox** zuerst zur tatsächlichen Lage zurück. **Sicht → Schnittbox** grenzt einen Bereich in allen drei Projektachsen ein. Gib zuerst den Rand in m an. **Sichtbares** ermittelt die Grenzen aus der aktuellen Darstellung, **Um Auswahl** begrenzt sie auf das gewählte Bauteil. Passe die sechs Werte an und klicke **Box anwenden**. Du kannst innerhalb der Box zusätzlich eine Schnittebene verschieben. **Box lösen** hebt die Begrenzung auf. Die angezeigten Farben und Grenzwerte behalten den Bezug zum Gesamtlauf.
- Unter **Eigenschaften** lassen sich Querschnitt und Material, E, ν, Wichte, Schubmodul bei Stäben, Kopplung und Endgelenke sowie bei freien geraden Achsen und ebenen Flächen die Koordinaten und der Versatz bearbeiten. **Alle Bauteildaten öffnen** führt zu den übrigen Fachwerten. Bei PLAN-Bindungen und Bögen bleiben die dafür vorgesehenen Formulare maßgebend. Ein Rechtsklick öffnet das Kontextmenü.
- Über **Eingabe** wählst du Stab, Polygon, Öffnung, Lager, Einzellast mit optionalem Moment, Gleichlast, Streckenlast oder Messen. In der großen 3D-Ansicht starten **S** und **F** das Zeichnen von Stäben und Flächen. **Esc** bricht die Skizze ab. Nach dem Anlegen bleibt die große Ansicht offen. Die Skizze liegt in der gewählten Ebene mit einstellbarer Höhe und Raster in Metern. Bei Nähe zum Zeiger haben vorhandene Eckpunkte Vorrang. **XYZ …** setzt einen Punkt mit exakten Koordinaten. **Punkt zurück** entfernt den letzten Punkt, **Abbrechen** verwirft die Skizze. Für geneigte Polygone können die Punkte unterschiedliche Höhen haben. Schließe das Polygon über **Polygon übernehmen** ohne Wiederholen der ersten Ecke.
- Wähle eine tragende Fläche und dann **Öffnung**. Mit **Am Bauteil** liegt das Raster in der tatsächlichen Ebene des Empfängers, auch bei schrägen Wänden und geneigten Platten. Klicke den Innenrand ab. Der Abstand zur Systemebene wird beim Speichern des Innenrands berücksichtigt. Die Geometrie kann im Eigenschaftsbereich nachbearbeitet werden.
- Über **Eingabe → Verschieben** oder per Rechtsklick änderst du die gewählte Geometrie im Entwurf. Klicke den hervorgehobenen Bezugspunkt an oder wähle ihn aus der Liste. Für ein Bauteil kannst du eine Ecke oder den ganzen Körper, für eine Fläche zusätzlich einen Außen- oder Öffnungsrand verschieben. Wähle das Ziel auf dem Raster oder über **XYZ …**. Erst **Verschiebung übernehmen** schreibt die Vorschau. Ein einzeln geänderter Rechteckrand wird als Polygon weitergeführt. Bezugsachsen, Lager, Lastorte und Anschlüsse anschließend im Gesamtnetz prüfen. Für PLAN-Punkte, Profilableitungen und Bögen gibt es eigene Fachformulare.
- Für eine Einzellast wählst du zuerst den tragenden Empfänger, dann Angriffspunkt und Basisfall. Auf dem Stab rastet der Punkt entlang der Achse ein. Kräfte haben die Einheit kN, Momente kNm. **Lokal** bezieht beide auf die Bauteilachsen. **Gleichlast** gilt auf dem gesamten Stab in kN/m oder auf der Schale in kN/m². **Streckenlast auf Schale** braucht zwei Punkte, eine Last in kN/m und den Faktor am Ende. Die Strecke muss lückenlos auf der Nettofläche liegen.
- Bei gültigen Eingaben siehst du die neue Last mit Richtung und Betrag als Vorschau. Die übrigen Lasten bleiben dabei ausgeblendet. Wähle einen vorhandenen **Basisfall** oder gib einen neuen Namen ein.
- Klicke im Lastbild einen Pfeil an. Unter **Eigenschaften → In 3D ändern** kannst du Lastort, Lastwert, Moment, Richtung und Fall ändern. Für eine Strecke entscheidet **Anfang** oder **Ende**, welchen Punkt du versetzt. Der bisherige Angriffspunkt ist grau markiert. **Änderung übernehmen** ersetzt die ausgewählte Zeile. **Kopie zeichnen** legt mit geänderten Werten eine zusätzliche Last an. Die Quell-ID bleibt erhalten. Mit **Esc** verwirfst du die Vorschau. Lastmodelle und Eigengewicht werden im Fachformular gepflegt.
- Strg+Z nimmt eine Übernahme zurück. Strg+S sichert den Fachentwurf. Die Skizze vor der Übernahme, Filter und Kamera sind temporär, solange du keine Ansicht im Entwurf merkst.

## Mit Strg+K zum richtigen Ergebnis

Suche zum Beispiel nach **My Stab**, **My Schale**, **Netzqualität Winkel** oder **Sohldruck**. Bei den Werkzeugen ist die Wortreihenfolge frei. Umlaute kannst du auch als ae, oe oder ue schreiben. Ein genauer Bauteilname oder eine Kennung führt zur Auswahl. Die Suche findet außerdem im Entwurf gespeicherte Ansichten und Fallnamen aus dem bestätigten Lauf. Bei einem Fallwechsel bleibt die aktuelle Ergebnisgröße erhalten. Außerhalb einer Ergebnisansicht beginnt der Vergleich mit dem Verschiebungsbetrag.

Die Suche löst keine Berechnung aus. Fehlt der aktuelle Gesamtlauf, führt die Größenwahl zu **Netz und Lauf**. Bei einer gespeicherten Ansicht erklärt der Dialog, welche Voraussetzung zum Öffnen fehlt. Dort kannst du auch nur die Kamera übernehmen. Schließe eine offene 3D-Skizze vor dem Werkzeugwechsel ab oder brich sie mit Esc ab.

## Änderungen vergleichen

Unter **Bauteile** oder **Achsen & Flächen** öffnet **Änderungen** den Vergleich. Die Auswahl hängt vom verfügbaren Stand ab.

- Beim Wechsel zwischen zwei Revisionen desselben PLAN-Projekts und Modells behält STRUCT den unmittelbar vorherigen Fachstand im Arbeitsspeicher. **Voriger PLAN-Stand** vergleicht den damaligen Entwurf mit dem jetzt angezeigten Modell anhand der Objektkennungen. Unterschiede können auch aus lokalen Korrekturen und der Fortschreibung stammen. Geänderte PLAN-Quelldaten sind gesondert bezeichnet.
- **Gespeicherter Entwurf** und **Vor der letzten Änderung** vergleichen den aktuellen Stand mit dem gesicherten Stand oder dem vorherigen Bearbeitungsschritt. In einer Vorschau ist zusätzlich der Vergleich mit dem unveränderten aktuellen Entwurf möglich.
- Türkis steht für neue Teile, Ocker für Änderungen. Weinrot gestrichelte Konturen zeigen die bisherige Geometrie, Ringe die früheren Punktlager. Eine fehlende Kontur bleibt in der Liste nachvollziehbar. **Nur geänderte Bauteile** blendet unveränderte Bauteile aus. Suche nach einer Kennung oder einem Merkmal wie „Material“ oder „Öffnungen“ und klicke den Eintrag an.
- Die frühere Geometrie dient nur zum Vergleich. Sie hat keine Fangpunkte, liefert keine FE-Ergebnisse und kann bei entfallenen Teilen nicht zum Bearbeiten ausgewählt werden. Vor der Berechnung den neuen Stand fachlich prüfen und bestätigen. Der temporäre Vergleich lässt sich bei einem regulären Arbeitsstand als Modellbild sichern. Die vorherige PLAN-Revision wird nicht in den Entwurf kopiert.

## Lager und Anschlüsse in 3D

Im gerechneten **Netzvergleich** öffnet **Lager und Lastpfade** die Reaktionen der beiden Gesamtläufe. Wähle eine Punktreaktion, um im Ausgangsnetz zu ihrem Ort und Fall zu springen. Unter **Größte Änderungen dieser Fallgruppe** ist auch ein Wechsel zum maßgebenden Fall möglich. Bei jedem Geschossschnitt kannst du eine Kraft oder ein Moment aufklappen. Dort stehen Laständerung, Lagerbeiträge und der Hebelanteil der Punktreaktionen. Verteilte Lager haben einen gemeinsamen Momentenbezug und keine einzelne Position für den Sprung.

- **Eingabe → Punktlager** setzt ein Lager auf die gewählte Position. Die sechs Schalter sperren globale Translationen und Drehungen. **Federn / Kontakt** erfasst alternativ Steifigkeiten in kN/m und kNm/rad. Bei einer einseitigen Bindung wählst du die zulässige Richtung der Reaktion. Aktiviere dafür unter **Netz und Lauf** die Lastschritte. Ohne Berechnung gibt es keine Aussage zum Kontaktzustand.
- Wähle eine ebene tragende Schale und dann **Eingabe → Linienlager**. Die farbigen Linien zeigen die wählbaren Außen- und Öffnungsränder. Setze zwei Punkte, gib einen eindeutigen Namen, die Richtungen und die Grundlage der Lagerung an. Gib verteilte Wegfedern in kN/m² und Drehfedern in kNm/(rad·m) ein. Die Strecke muss lückenlos auf einem geraden Rand liegen. An einem Punktlager darf dieselbe Richtung nicht doppelt gebunden sein. Auch eine vor dem KI-Agenten geschützte Fläche kann manuell gelagert werden.
- **Eingabe → Starrarm** beginnt am abhängigen Ende des ausgewählten Bauteils. Wähle die andere Achse, die Schale oder ein vorhandenes Punktlager als Bezug und setze den zweiten Punkt. Die Vorschau zeigt Länge und Vektor vom Bezug zum Armende. Die Stabenden und die Ecken des Außenrands bleiben mit dem Bauteil verknüpft. Sonstige Punkte behalten ihre globalen Koordinaten. Prüfe nach Änderungen die Verbindung im Netz. Für die direkte Eingabe eignen sich gerade Stäbe und ebene Flächen mit festgelegtem Versatz.
- Unter **Achsen & Flächen** öffnet ein Klick auf ein Lager, einen Arm oder seine Beschriftung die Eigenschaften. Änderungen und das Entfernen können mit Strg+Z zurückgenommen werden. Offene Eingaben und Netzkonflikte im Gesamtmodell vor der Bestätigung klären.
- Klicke eine horizontale Bodenplatte an. Unter **Eigenschaften → Flächenbettung** kannst du den Bettungsmodul in MN/m³, Kontaktmodell, Beleg und die projektbezogenen Vergleichsgrenzen eingeben. Verwende eine vertikale Lagerungsart je Knoten.

## Was die Farben und Werte bedeuten

**Bauteile** zeigt die Tragwerksgeometrie in m. Türkis kennzeichnet die Auswahl, Ocker eine offene Zuordnung. Bei geraden Stäben folgt der Körper dem hinterlegten Querschnitt. Walz- und Schweißprofile, Hohlprofile mit Innenkontur, Kaltprofile mit Lippen und T-Träger werden im lokalen y/z-System extrudiert. Maßgebend sind die Schwerpunktachse und der eingegebene Versatz. Beim Kaltprofil erscheint die Nennkontur, beim Plattenbalken die mitwirkende Breite. Radien sind polygonal angenähert. Fehlen Maße, bleibt die Achse sichtbar. **Achsen & Flächen** zeigt die Idealisierung. Bei fehlender Achse kann der lokale PLAN-Regelvorschlag ausschließlich für die Ansicht herangezogen werden. Der Objekthinweis weist das aus. Der Entwurf bleibt unverändert. Geometrisch nicht darstellbare Teile stehen unter **offen**. Die Ansicht umfasst die importierten Tragwerksdaten. Möblierung und Fassadendetails gehören nicht dazu. Die separate Bewehrungsansicht dient dem Vergleich.

**Lasten** zeigt den gewählten Basisfall. **Kontext** blendet die nichttragenden und ersetzten Bauteile ein. Unter **Sicht → Pfeile → Beträge an Pfeilen** schaltest du die Zahlenwerte ein oder aus. Jede Zahl gibt den Betrag an. Die Richtung und das Vorzeichen der Komponenten erkennst du am Pfeil und im Detail. Lokale Komponenten werden für die Darstellung nach XYZ umgerechnet. Bei veränderlichen Streckenlasten steht der Faktor am jeweiligen Pfeil. Eine reine thermische Brandeinwirkung erscheint als Hinweis ohne mechanischen Pfeil. Kräfte erscheinen als räumliche Pfeile, Momente als Kreispfeile. Die Pfeile können durch andere Bauteile verdeckt werden. Unter **Sicht → Pfeile** stellst du die Größe ein oder holst die Pfeile zum Ablesen in den Vordergrund. Ihre Länge ist ein grafischer Vergleich innerhalb der Ansicht. Pfeile für Flächenlasten liegen auf der Nettofläche. Bei modellierten Lastzonen schneiden die Grenzen die echte Kontur. Pfeile zeigen lokale Beträge und Richtung des Ansatzes an den dargestellten Punkten. Linienlasten erscheinen mit mehreren Pfeilen vom Anfang bis zum Endfaktor. **FE-Knotenlasten** zeigt bei einem aufgebauten linearen Fachnetz die globalen Knotenkräfte und Momente des Falls einschließlich der konsistenten Stablasten vor der Starrarmtransformation. Im inkrementellen Lauf und in P27 ist diese Ansicht nicht verfügbar.

Prüfe unter **Netz und Lauf** das Gesamtnetz, bestätige den Rechenstand und starte die Berechnung. Die Ergebnisse werden an den geprüften Systemstand gebunden. Die Ansichten greifen auf denselben Lauf zu. Ein Klick löst keine Teilrechnung aus.

| Ansicht | Ablesung |
|---|---|
| FE-Netz | Tatsächliche Knoten, Elemente, Gelenke und starre Versätze |
| Verschiebung | Betrag oder globale Komponente in mm. Die Überhöhung betrifft nur die Lage im Bild. Unter **Sicht → Ergebnisbild** entspricht 0 der automatischen Skalierung und 1 der tatsächlichen Verformung. |
| Drehung | Globale Knotenkomponenten in rad |
| Stab | N, Vy, Vz, Mt, My oder Mz am positiven x-Ufer. Die Stationen enthalten die Proben des Fachdiagramms mit inneren Extremstellen und beidseitigen Werten an Zwischenknoten. Zwischen Stationen werden Momente aus dem linearen Querkraftverlauf gezeichnet. Der angezeigte Zahlenwert gehört zur bezeichneten Station. Bei Kurven, Theorie II. Ordnung und fehlender Lastgrundlage bleiben getrennte Endordinaten. A ist die negierte erste Endkraft und B die zweite Endkraft. Unter **Sicht → Ergebnisbild** lassen sich die Diagrammhöhe und die Beschränkung auf Endwerte wählen. |
| Schale | Lokale Membran-, Momenten- oder Querkraftresultierende je Elementmitte, ohne Glättung |
| Lagerreaktionen | Globale Kräfte und Momente je Lagerknoten im gewählten Fall |
| Eigenform | Relative Knotenbewegung und Ausgangsnetz nach einer Knick- oder Erdbebenanalyse |

### Direkt im Modell ablesen

Unter **Eigenschaften** siehst du vor der ersten Auswahl die niedrigste und höchste dargestellte Ordinate mit Ort und Einheit. Die Liste umfasst Messstellen des dargestellten Modells samt verdeckten Stellen. Geschoss, Isolierung, ausgeblendete Teile, Schnitt und Schnittbox begrenzen den Auszug. Drehen und Zoomen ändern ihn nicht. Für die Suche im kompletten Gebäude nutze **Min / Max**. Bei Lagerreaktionen wählst du rechts die globale Kraft- oder Momentenkomponente. Voreingestellt ist Rz. Der Pfeil stellt im Einzelfall weiterhin den räumlichen Vektor dar.

In der Hülle steht der zugehörige Fall am jeweiligen Wert. Klicke den Wert an, um die Stelle im vollständigen Einzelfall zu öffnen. **Zurück zur Hülle** stellt den Vergleich wieder her. Bei einer Kombination zeigt die Spalte die Faktoren. Am Mauszeiger stehen zusätzliche Angaben zum Rechenweg. Die Kurzbeschriftung ≈ 0 bezeichnet einen Restwert unter einem Billionstel des größten Betrags im Auszug. Der Zahlenwert bleibt am Mauszeiger ablesbar.

Dreiecke markieren die direkt gesetzten Einzelauflager. Kleine Punkte am Knotenfuß kennzeichnen die übrigen Lagerknoten einer Flächenbettung oder eines Linienlagers. Liegt an derselben Stelle zusätzlich ein Einzelauflager, bleibt sein Dreieck sichtbar. Die Reaktionsliste zählt jeden gelagerten Knoten einmal. **Sicht → Darstellung → Lager ausblenden** blendet diese Zeichen außerhalb der Reaktionsansicht aus.

Bei einer [Gegenrechnung](Rechenbericht.md) öffnet ein Klick auf die Ausgangsspitze oder den Ortsvergleich die betreffende Stelle im 3D-Ausgangsmodell. Die Kontrollwerte bleiben in der Vergleichstabelle. Drehsinn, Kraftvorzeichen und lokale Achsen beziehen sich immer auf den angezeigten Fall.

**Zahlen** zeigt bei Verschiebungen, Drehungen und Schnittgrößen die größten ablesbaren Beträge je Vorzeichen. Mit **Weitere Messstellen** blendest du nach Platz weitere Werte ein. Die Einheit folgt der Farbskala. Der Punkt an der kurzen Linie ist die zugehörige Messstelle. Klicke einen Wert an, um den Bezug zur Station, zum Element oder zum Knoten zu lesen. Verdeckungen, Überlagerungen und der verfügbare Platz begrenzen die Beschriftung. Die vollständige Extremwertsuche unter **Min / Max** bleibt davon unabhängig.

Unter **FE-Netz** schaltest du mit **Knoten** die Kennungen im Bild ein. Wähle ein Bauteil und **Anschlussweg**. Die Ansicht zeigt die kürzeste Folge von Netzkanten zu einem Lager im Gesamtmodell. Bei einem direkt gelagerten Teil reicht ein einzelner Knoten. Ein solcher Weg sagt nichts über die tragenden Freiheitsgrade oder die tatsächlichen Kräfte aus. Für diese Fragen verwende die Lagerdaten und die berechneten Schnittgrößen und Reaktionen.

### Das Netz räumlich prüfen

Wähle **FE-Netz → Netzqualität**. Die Ansicht zeigt für jedes räumliche Dreieck den kleinsten Innenwinkel, die Formzahl, die kürzeste oder längste Kante oder die Fläche. Die Formzahl ist die längste Kante geteilt durch ihre zugehörige Höhe. Für Stäbe gibt es die Länge je FE-Element. Die Kennwerte stammen aus derselben Geometrie wie der Netzbericht. Die Farbe reicht vom kleinsten bis zum größten Wert des Gesamtnetzes. Grau bedeutet, dass es für den Elementtyp keinen Wert gibt.

**Netzqualität** listet bis zu zwölf Werte an jedem Ende der sortierten Reihe. Du kannst die Liste auf das gewählte Bauteil begrenzen. Ein Klick zeigt Element, Knoten und Ort. Die Netzstudie vergleicht weiterhin die Ergebnisse verschiedener Netzstufen. Auch ein gleichmäßiges Netz belegt für sich keine Konvergenz.

### Einen Prüfstand wiederfinden

Unter **Sicht → Ansicht merken …** gibst du einen Namen und bei Bedarf eine Prüfnotiz ein. **Ansicht merken** legt den Eintrag im Entwurf ab. Sichere anschließend den Entwurf. Die Ansicht enthält Kamera, Auswahl, Ausschnitt, Filter, Darstellungsoptionen und gegebenenfalls den Namen des Lastfalls. Es werden keine FEM-Ergebnisse oder Bestätigungen in die Ansicht kopiert. Das Anlegen, Ändern und Entfernen ist mit Strg+Z rückgängig zu machen. Die Zahl der Ansichten ist auf 96 je Entwurf begrenzt.

Über **Sicht → 3D-Ansichten** oder die Suche nach „Ansichten merken“ findest du die gespeicherten Einträge. **Öffnen** stellt den zugehörigen Stand der Anzeige wieder her. Fehlt der Gesamtlauf nach dem Öffnen einer Datei, führe die Rechnung unter **Netz und Lauf** erneut aus. Für eine Eigenform berechne zuvor dieselbe Analyse im Fachbereich. Bei veränderter Grundlage sperrt STRUCT den veralteten Bezug. **Nur Kamera** lässt das aktuelle Modell, den Fall und die Sichtfilter stehen. **Ändern** erlaubt, nur Titel und Notiz zu bearbeiten oder ausdrücklich die aktuelle Ansicht an die Stelle des bisherigen Eintrags zu setzen.

### Eigenformen

Berechne die Eigenformen in **Kritischer Lastfaktor** oder in der **Erdbeben**-Analyse. Bei zur Eingabe passendem Ergebnis steht **Eigenform** in der 3D-Ansicht zur Verfügung. Wähle die Form nach Lastfaktor oder Frequenz. Die Knickformen berücksichtigen die berechneten inneren Stabformen mit 33 Stützstellen je Element. Bei EC8 verbindet die Ansicht die berechneten Knotenwege mit geraden Elementen. Eine offene Spektrumauswertung bleibt offen.

Unter **Ausschlag** wählst du den Anteil an der Modelldiagonale und die Richtung. Der Farbwert bezieht sich auf den größten dargestellten relativen Ausschlag im Gesamtmodell. Grau zeigt die Ausgangslage. Aus der Form lassen sich keine Verformungswerte in mm oder Traglasten ablesen. Ein Wechsel des Rechenstands oder der zugrunde liegenden Eingaben blendet nicht mehr passende Moden aus.

### Vom Extremwert zur Stelle im Bauwerk

Wähle die Komponente und öffne **Min / Max**. Suche im angezeigten Fall, über alle Fälle oder in einer vorhandenen Kombinationsgruppe. Mit **Nur …** grenzt du die Auswertung auf das ausgewählte Bauteil ein. Ohne diese Einschränkung umfasst die Suche auch ausgeblendete Teile. Für Lager gibt es sechs getrennte Komponenten. Das Fallmenü filtert längere Listen nach Name oder Gruppe. Der Hinweis am Fall zeigt bei klassifizierten Kombinationen die Faktoren.

Klicke nach **Auswerten** auf Minimum oder Maximum. STRUCT zeigt den zugehörigen Fall, löst die Sichtfilter und markiert die Stelle. Bei Stäben sitzt die Marke auf der Achse an der jeweiligen Station. Der Detailtext nennt die Werte aus genau diesem Schnitt, Knoten oder Element. Ein Zahlenpaar aus zwei Fällen ist kein gleichzeitiger Lastvektor. Die Suche vergleicht belegte Werte. Bei Stäben mit reinen Endwerten und bei Schalen zwischen Elementmitten können weitere Spitzen liegen.

### Messlinien und Netzabweichungen

Im Bereich **Netz und Lauf** Positionsangaben in der statischen Mittelfläche eingeben. Die [Bauwerksprüfung](Bauwerkspruefung.md) erklärt die Zuordnung der Schnittufer und die getrennten Materialabschnitte bei Öffnungen. Die Linie folgt in der 3D-Ansicht der Verformung. Die numerische Längenangabe gilt im unverformten Zustand.

| Kürzel für `--3d` | Darstellung | Einheit |
|---|---|---|
| `qabs` | Betrag der beiden gleichzeitig wirkenden Querkräfte in der Elementmitte | kN/m |
| `qeck` | Größter Betrag des affinen Querkraftfelds an den drei Elementecken | kN/m |
| `mhaupt` | Größter Hauptmomentenbetrag aus Mx, My und Mxy | kNm/m |
| `qdelta` | Wurzel aus dem Flächenmittel des quadrierten Unterschieds der beiden Querkraftvektoren | kN/m |
| `udelta` | Größte räumliche Differenz der Verschiebungsvektoren innerhalb des Ausgangsdreiecks | mm |

Die beiden Differenzkarten brauchen ein berechnetes Kontrollnetz. Sie zeigen den Unterschied der beiden Rechenmodelle bei identischen Lasten. Ein Dreieck wird als Ganzes eingefärbt. Seine Markierung in der Mitte benennt die Zelle. Für die größte örtliche Abweichung im Bauteil die Koordinaten im Netzvergleich aufrufen. Bei einer Hülle wechselt der zugehörige Fall von Zelle zu Zelle.

Die Betragsskalen beginnen bei null. Für die Richtung die zugehörigen vorzeichenbehafteten Komponenten öffnen. In der Bauteilliste unter **Ergebnisse** springst du vom Minimum oder Maximum zum vollständigen Lastfall. Die Ansicht zeigt die gewählte Stelle im Grundnetz. Die Werte der Kontrolle gehören zu deren eigenen Elementen und Knoten.

`--isolieren ID` beschränkt die Startansicht auf ein Bauteil mit der angegebenen Kennung. Mit `--bereich messfelder --3d uz --fall SLS_CHAR-019` öffnet der zugehörige Hausentwurf die Feldprüfung mit der Verschiebung in Z. Für ein eigenes Projekt den vorhandenen Fallnamen verwenden. Das Ausblenden der Nachbarbauteile lässt die Berechnung und die Beiträge der Nachbarn in der Anschlussbilanz unverändert.

Mit **Strg+K → Feld- und Schnittprüfung** erreichst du die Richtung, die Weggrenzen je Fallgruppe und den Sprung zum maßgebenden Ort. Ein Unterschied zwischen dem Integral des Schubfeldes und der Knotenkraftsumme ist gesondert vom Rest des Gleichgewichts auszuweisen.

### Hülle und zugehöriger Lastfall

Wähle die Ergebnisgröße und **Hülle**. Grenze die Fälle bei Bedarf auf eine vorhandene Gruppe ein, zum Beispiel ULS_STR. **Minimum** und **Maximum** vergleichen die vorzeichenbehafteten Werte. **Größter Betrag** erhält das Vorzeichen des maßgebenden Werts. Bei gleichen Werten bleibt der erste Fall maßgebend. „Alle Fälle“ schließt auch Basisfälle und freie Kombinationen ein. Nutze für einen fachlichen Vergleich die dazu passende Gruppe.

Die Ansicht liegt auf der unverformten Geometrie. Sie zeigt für Verschiebungen und Drehungen die FE-Knoten, für Schalen die Elementmitten, für Stabkräfte die belegten Stationen oder Enden. Bei linearen Stäben mit gültiger Biegelinie kommen für Verschiebungen die inneren Extremstellen aller gewählten Einzelfälle und gleichmäßig verteilte Vergleichsstellen hinzu. Die Farbabschnitte markieren die ausgewerteten Stellen. Für einen anderen Ort öffne den zugehörigen Fall. **Nur FE-Knoten** begrenzt auch die Hülle auf die Knoten. Stabordinaten aus verschiedenen Fällen bleiben unverbunden. An Lagern wählst du eine globale Komponente. Bei Bettungen sind die Grenzwerte im zugehörigen Einzelfall zu prüfen. Der rote Ring weist auf Zug in mindestens einem Vergleichsfall hin.

Klicke einen Wert oder sein Farbfeld an. STRUCT öffnet den maßgebenden vollständigen Fall an der Messstelle. Unter **Hülle → Zurück** erreichst du den vorigen Vergleich. Die Hülle kombiniert weder Einzelkräfte zu einem Lastvektor noch einzelne Verformungen zu einer räumlichen Verformungsfigur. Auch bei einer nichtlinearen Analyse vergleicht STRUCT ausschließlich die fertig gerechneten Fälle.

Im Inspektor stehen **FE-Knoten** und **Feldstellen** getrennt. Der zweigeschossige Rahmen des Prüfpakets hat im Ausgangsnetz 12 Knoten. Die Hülle der charakteristischen Fälle für uz wird dort zusätzlich an 240 Stellen innerhalb der Stäbe ausgewertet. Das sind Auswertungen der Biegelinien. Die Zahl der Freiheitsgrade des Systems bleibt gleich.

Ist unter **Netz und Lauf** ein zweites Lagerbild hinterlegt, zeigt **Ergebnisse → Einfluss der Lagerung** die größte Änderung je Komponente an derselben Stelle beider Modelle. Ein Klick öffnet den gewählten Fall in der Hauptrechnung A. Die Markierung nennt beide Werte. Für den Netzvergleich bleibt der vollständige Lastfall erhalten. Details und Grenzen stehen in der [Bauwerksprüfung](Bauwerkspruefung.md).

### Dieselbe Messstelle in mehreren Fällen

Klicke auf eine farbige Stabstation, eine Schale, einen Knoten oder ein Lager. **Messstelle** zeigt den Ort, die Einheit und die zusammengehörigen Werte. Am Sprung im Schnittgrößenverlauf entscheiden das Element und die Seite. Bei der Biegelinie gilt die angeklickte Stützstelle, bei Schalen die Elementmitte und bei Bettungsflächen der Knoten des Teilfelds. Für Reaktionen kannst du die Komponente direkt wechseln.

Filtere die Liste nach Fall oder Gruppe. **Min** und **Max** beziehen sich hier auf die gefilterte Liste an diesem Ort. Ein Klick wechselt zum vollständigen Lastfall. Auch ein Fallwechsel über die normale Auswahlliste behält die Messstelle bei. **Marke lösen** beendet den Vergleich. In einer gespeicherten 3D-Ansicht merkt sich STRUCT die Messstelle samt Netzbezug. Nach dem Wiederöffnen stammen die Werte aus dem aktuellen Lauf. Ein anderer Netzbezug sperrt die Zuordnung.

### Geschosswege und Setzungen zwischen zwei Punkten

Unter **Gebäudeschnitte, Verformung und Rechenziele** ein **Messpaar** hinzufügen. Für A und B je ein Bauteil wählen und die Lage in m festlegen. Für mehrere Geschosse lassen sich vorhandene Eckpunkte über und unter A vorschlagen. Bei gleicher Höhenlage die Bauteilwahl kontrollieren. Die Vorschläge werden erst nach deiner Auswahl ergänzt. Richtung, Zweck und Quelle sowie bei Bedarf die Grenzen je Gebrauchsgruppe eintragen.

Nach Bestätigung und Berechnung den vollständigen Fall öffnen. In der Netz-, Schalen- oder Wegansicht erscheinen A und B mit einer unterbrochenen Messlinie. Sie verbindet die beiden dargestellten Positionen ohne zusätzliche Steifigkeit. Ein Geschossfilter kann einen Endpunkt ausblenden. Bei der Auswahl eines Messpunkts zeigt der Marker den absoluten Weg im Grundnetz. Die Ergebniszeile zeigt die Bewegung von B gegenüber A und, falls vorhanden, die Gegenrechnung.

Für das Beispiel **27 Haus – Geschosswege** ist `SLS_CHAR-019` eingestellt. An der Gebäudeecke und am Rücksprung lassen sich die Horizontalwege vergleichen. Die mittlere Drehung der Bodenplatte dient zur Einordnung. Für eine Projektgrenze wird sie nicht abgezogen. Details und Grenzen stehen in der [Bauwerksprüfung](Bauwerkspruefung.md).

### Biegelinie zwischen den Knoten

Für einen linearen Stab mit konstanter Steifigkeit nutzt **Verschiebung** die Kräfte, Streckenlasten und die lokalen Achsen jedes FE-Elements. Aus N/(EA), Mz/(EIz) und −My/(EIy) folgen Dehnung und Krümmungen. Die Integration passt an beiden Enden zu den globalen Knotenwegen. Die Endkräfte müssen im Gleichgewicht sein. Die Tangente wird mit der Knotendrehung abgeglichen, außer am Biegegelenk. Ein grauer Strich zeigt die ursprüngliche Lage. Der Mauszeiger nennt die dargestellte Station ab dem ersten Elementknoten in m und die zugehörigen Verschiebungen in mm.

Für **Min / Max** werden die Nullstellen der Ableitung der gewählten Komponente beziehungsweise des quadrierten Verschiebungsbetrags im Element berücksichtigt. **Sicht → Ergebnisbild → Nur FE-Knoten** beschränkt Anzeige und Suche auf die Knoten. Bei inkrementellen Läufen, fehlender Grundlage und in P27 bleiben die Knotenwerte maßgebend. Drehungen sowie die zusätzliche Überhöhung in den übrigen Ergebnisansichten beziehen sich auf das Knotennetz.

Der unabhängige Kontrollfall vergleicht den Feldweg eines einzelnen Balkenelements unter Gleichlast mit der [Einfeldträgerformel im Anhang D der University of Maryland](https://huginn.eng.umd.edu/ebooks/ENES220_2018/resources/_pdfs_/APPENDIX_D_rev_1_5th_ed_9_27_2016_1.pdf#page=1). Es handelt sich um die elastische Systemverformung. Die gerissene, zeitabhängige oder relative Durchbiegung eines Bemessungsverfahrens gehört zum jeweiligen Fachbericht.

Der Verschiebungsbetrag läuft von Blau über Türkis und Gelb bis Rot. Bei vorzeichenbehafteten Größen markieren Rot und Blau positive und negative Werte. Die Farbskala bezieht sich auf den gewählten Fall im gesamten Netz. Die Teilflächen bei Verschiebungen und Drehungen zeigen den jeweiligen Knotenwert. Das sind keine zusätzlichen Integrationspunkte. Mauszeiger und Klick zeigen Details. Lager und Beschriftungen sind überlagert und können auch hinter einer Fläche liegen.

**Schnitt** begrenzt das sichtbare Modell entlang X, Y oder Z. Über den Regler oder per Zahlenwert legst du die Lage in m fest. **Gegenseite** wechselt die sichtbare Hälfte. Beim Loslassen des Reglers werden die geschlossenen Schnittkonturen der Bauteile in der Körperansicht und der Stäbe in der Bewehrungsansicht gefüllt. Geschlossene Innenränder bleiben ausgespart. Offene Konturen und das FE-Netz erhalten keine Füllung. Der Schnitt erzeugt keine zusätzlichen Schnittkräfte. Nachweise, Warnungen und Freigabegrenzen bleiben in den Fachformularen und Berichten maßgebend.

## Bewehrung

1. Öffne den Nachweis für Träger, Stütze oder Wand und wähle **Bewehrung**. Die Ansicht zeigt die im Entwurf zugeordneten Stäbe und Bügel. Für Stützen gelten die Achsabstände der Querschnittsrechnung. Bei T-Trägern werden Steg und Gurtüberstände getrennt geführt. Bei Wänden wird das Gesamtfeld in beiden Richtungen auf beiden Seiten belegt. Prüfausschnitte erzeugen keine zweite Bewehrung. Unter **Lagen** kannst du einzelne Gruppen, die Betonränder oder nur die Stabachsen anzeigen.
2. Ohne zugehörige Detailplanung zeigt STRUCT die Anordnung **schematisch**. Längsstäbe enden auf den Achsendpunkten. Bügel sind idealisierte Rechtecke innerhalb der Deckung. Die Wandteilung wird aus dem eingegebenen Abstand gleichmäßig verteilt und an den Öffnungen unterbrochen. Nur als Querschnittsfläche vorliegender Stahl hat keine räumliche Position. Endhaken, Verankerungen, Übergreifungen und ergänzende Randbewehrung brauchen einen Detailplan. Bei mehr als 30.000 sichtbaren Segmenten erscheinen Achsen. Isolieren reduziert die Anzeigemenge.
3. Für einen Detailvergleich öffne die gemeinsame PLAN-Datei mit dem zugehörigen bestätigten STRUCT-Entwurf. Unter **Planvergleich** lädst du den exportierten Flächenplan `kionov.surface-reinforcement/1` oder Stützenplan `kionov.rebar-column-cages/1` als JSON. Die Vorschau zeigt die gelieferten Geometrien für die zugeordneten Bauteile. Dazu gehören die räumlichen Randstäbe und die Bügelkurven mit ihren Stationen. Mit **Nur STRUCT-Eingaben anzeigen** wechselst du zum Vergleich zurück.
4. Die Prüfung umfasst Quelle, Revision, Modellkennung, Snapshot, Rechenstand und Bauteilbezug. Schalen werden mit Dicke, Kontur und Öffnungen abgeglichen. Der Stützenvergleich kontrolliert Achsen, Versatz und Querschnitt. Ein vorhandener Rückgabeprüfwert muss übereinstimmen. Ältere Stützenpläne und Flächenpläne ohne Rückgabeprüfwert werden als Vergleich mit Hinweis angezeigt. Ein Plan, dessen Stabzahl sich wegen weiterer Positionstypen nicht vollständig abbilden lässt, wird abgewiesen.
5. **Ansicht im Entwurf merken** bettet nur Anzeigegeometrie und Herkunft ein. Sichere anschließend den Fachentwurf. Der gemeinsame Entwurf darf einschließlich Detaildaten, Archiv und Ansichtsplänen bis zu 192 MiB groß sein. Eine laufende Vorschau allein wird nicht gespeichert. Änderungen am Rechenstand oder den zugehörigen Bewehrungseingaben blenden den alten Bezug aus. Unter **Planvergleich** entfernst du ihn oder lädst eine neue Vorschau. Die Übernahme geänderter Bemessungseingaben läuft separat über den fachlichen Stützenrücklauf.

### Detailplanung im selben Entwurf

Für die bearbeitbare Bewehrung öffne **Bewehrung** in der linken Navigation. Die [gemeinsame Werkplanung](Module.md) zeigt die aus der aktiven Verlegung erzeugten Stabzüge. Ein Klick öffnet den zugehörigen Teilbereich. Bei Plattenanschlüssen berücksichtigt die Auswahl sowohl Platte als auch Wand. **Stabachsen** verringert die Darstellungsmenge. Bei mehr als 38.000 Stützpunkten werden die Linien automatisch verwendet. Die Darstellung weist ab 300.000 Segmenten auf die unvollständige Anzeige hin. Die Anzahl der Stäbe und die Geometrie im Entwurf bleiben unverändert.

Unter **Holzbau**, **Stahlbau**, **Geotechnik** und **Ausführung** lassen sich die Details einzeln und gemeinsam prüfen. Nutze **Details** zum Umschalten zwischen Vollkörper und Kanten, zum Filtern von Baugruppen und zum Einblenden der gewünschten Schichten, Wasserstände und Druckfälle. Im Holzwerk verweisen die Bohrungsinnenflächen auf denselben Bearbeitungsschritt wie die Bohrungsachsen. Wenn du eine Stift- oder Bohrungskennung mit Strg+K suchst, passt STRUCT den Ausschnitt darauf ein.

## Reaktionen, Sohldruck und Setzung

Im Ergebnis **Lagerreaktionen** zeigt ein Klick auf eine gelagerte Kante den eindeutig zugeordneten Linienanteil in globalen Achsen. Gemeinsam fixierte Eckreaktionen erscheinen separat am Knoten und sind in der gesamten Knotenreaktion bereits enthalten. Ein Klick auf einen starren Arm zeigt die Wirkung auf Bezug und Ende samt Momenten. Die Werte gehören zum jeweils gewählten Gesamtfall.

Für gebettete Platten gibt es zusätzlich **Sohldruck** und **Setzung**. Das Netz ordnet jedem Knoten ein Drittel der angrenzenden Netto-Dreiecke zu. Jede farbige Teilfläche trägt den zugehörigen Knotenwert. Öffnungen bleiben ausgespart. Klicke auf eine Teilfläche für Einzugsfläche, Reaktion, Druck, Setzung, Kontakt und Beleg. Die Rechenwerte sind Rz geteilt durch Einzugsfläche in kPa sowie −uz in mm. Druck und Absenkung sind positiv. Ein roter Ring warnt vor Zug oder einer überschrittenen Projektgrenze. Die Grenzvergleiche betreffen den charakteristischen GZG für Druck und den quasi-ständigen GZG für Setzung. **Min / Max** kann auch über andere Fälle suchen. Das Ergebnis ist ein Vergleich der Knotenwerte im gewählten Federmodell. Grundbruch und Wechselwirkung der Baugrundschichten brauchen eigene Nachweise.

## Prüfkarte am Tragwerk

1. Lege unter **Bemessung** die benötigten Fachwerte an. Prüfe und bestätige den Rechenstand und rechne das Gesamtmodell.
2. Öffne in der 3D-Auswahl **Prüfkarte**. Wähle einen angelegten Fachbereich und **Werte abrufen**. STRUCT wertet den bestehenden Lauf über die Berichtsfunktion dieses Bereichs aus. **Aktualisieren** liest die Werte erneut. Ein Klick im Bild startet keine FEM.
3. **Befunde** zeigt die Einträge mit einem Filter für Bauteil, Abschnitt und Fall. **Nur Hinweise** beschränkt die Liste auf Einträge mit offenen Punkten, Sperren oder Überschreitungen. Ein Klick fokussiert das zugehörige Objekt.
4. Über **Werte der Auswahl** liest du die Einzelbefunde und gelangst zum Arbeitsblatt. Die Prüfkarte öffnet bei Stahlbetonträgern und -wänden die zugehörige Zeile. Wo der Bericht einen eindeutigen globalen Fall liefert, öffnet **FEM** genau diesen Fall im räumlichen Verschiebungsbild.

Auf dem Bauteil stehen der Status und gegebenenfalls der höchste ausgewiesene Quotient. Die Bilanz zählt Kennwerte und offene oder gesperrte Prüfungen getrennt. Auch ein Abschnitt mit Kennwert kann offen sein. Unter **Eigenschaften** lassen sich die Einzelbefunde aufklappen.

Bei **Stahlbetonwänden** wählst du unter **Schalenwerte** einen Abschnitt und anschließend seine Kombination. Die farbigen Dreiecksanteile entsprechen den ausgewerteten Teilen der Mittelfläche. Der graue Rand zeigt den Zusammenhang mit der ganzen Wand und ihren Öffnungen. Klicke auf eine Teilfläche für das Element, den Flächenanteil, die Schalenwerte in Wandachsen und den Kennwert des Falls. Bei einem angeschnittenen Dreieck gehört der Wert zur FE-Rechnung am ursprünglichen Element. Die Schnittgrenze ist kein neuer Integrationspunkt. **FEM-Fall** zeigt das Verschiebungsbild desselben Falls. **Zum Abschnitt** führt direkt zur Eingabe des markierten Abschnitts. **Übersicht** kehrt zur Bauteilbilanz zurück.

Blau zeigt einen berechneten Wert, Ocker einen offenen Punkt oder fehlenden Vergleichswert, Violett eine Sperre und Rot eine Überschreitung. Bei mehreren Abschnitten gilt diese Reihenfolge mit Vorrang für Rot. Die Einzelbefunde bleiben getrennt. Grau bedeutet, dass es zu diesem Körper im gewählten Bereich keinen Eintrag gibt. Ein Quotient η bezieht sich ausschließlich auf das ausgewertete Kriterium. Ein niedriger Wert, eine Farbe oder die Anzeige eines Ergebnisses erteilen keine Freigabe. Ergänzende Bedingungen und die vollständige Auswertung stehen im Fachbericht.

Eine geänderte Bemessungseingabe oder ein fehlender aktueller Gesamtlauf entfernt die alten Werte aus der Karte. Nicht eindeutig zugeordnete Einträge stehen gesondert in der Liste. Für Nachweise ohne zugehöriges Objekt bleibt das Arbeitsblatt der Einstieg. Für Knicken und Erdbeben nutze **Eigenform**.

In **Gründung**, **Setzungen und Grundwasser** und **Pfahlgruppen** zeigt die Prüfkarte die zusätzlich eingegebenen Gründungskörper, wenn alle Geschosse sichtbar sind. Fundamente beginnen am Sohlmittelpunkt und übernehmen die Drehung um Z. Die Kopfplatte liegt über der Pfahlkopfebene, die Pfähle verlaufen lotrecht mit typbezogenem Durchmesser und Länge. Diese Detailkörper erzeugen keine zusätzlichen FE-Elemente. Baugrundwerte an einzelnen Sohlen, Paarvergleiche und hydraulische Situationen sind getrennt zu lesen.

## Modellbild als PNG

Wähle unter **Sicht → Modellbild als PNG …** einen neuen Dateinamen. Das Modellblatt nutzt die Fensterfläche mit der aktuellen Blickrichtung, den sichtbaren Elementen, Farben, Messwerten, Filtern und der Fallbezeichnung. Eine andere Bildfläche kann den automatischen Bildausschnitt verändern. Projekt, Stand und gegebenenfalls die Überhöhung stehen im Bild. Private Notizen und Bedienelemente erscheinen nicht. Bei einer offenen Eingabe oder unverbindlichen Systemvorschau ist der Export gesperrt. Die Vorschau des Vergleichsplans wird als solche gekennzeichnet. Die Datei bleibt lokal und wird nicht automatisch veröffentlicht.

## Direkter Einstieg

```powershell
kionov-struct.exe Platte.kplan --entwurf Tragwerk.json --3d winkel
kionov-struct.exe Platte.kplan --entwurf Tragwerk.json --3d mxp --huelle betrag --gruppe ULS_STR
kionov-struct.exe Platte.kplan --entwurf Tragwerk.json --3d sohldruck --fall G
kionov-struct.exe Platte.kplan --entwurf Tragwerk.json --3d setzung --fall Q
kionov-struct.exe Wand.kplan --entwurf Tragwerk.json --3d bewehrung
kionov-struct.exe Wand.kplan --entwurf Tragwerk.json --rebar Flaechenplan.json
kionov-struct.exe Traeger.kplan --entwurf Tragwerk.json --3d my --fall G
kionov-struct.exe Wand.kplan --entwurf Tragwerk.json --3d pruefkarte
kionov-struct.exe Wand.kplan --entwurf Tragwerk.json --ansicht "Sturz"
kionov-struct.exe Haus.kplan --entwurf Tragwerk.json --3d bauteile --schnitt Z=2.8
kionov-struct.exe Haus.kplan --entwurf Tragwerk.json --3d bauteile --abstand 1.5 --modellbild Geschosse.png
kionov-struct.exe Traeger.kplan --entwurf Tragwerk.json --3d uz --fall G --modellbild Biegelinie.png
```

Die Beispiele setzen passende eigene Dateien und den angegebenen Basisfall voraus. `--ansicht` erwartet einen bereits gespeicherten Namen im Entwurf und ersetzt die übrigen 3D-Optionen. Ein expliziter Ergebnisstart über den Namen baut den bestätigten Gesamtlauf neu auf. Eigenformen stehen beim Direktstart erst nach der Fachrechnung zur Verfügung. Ein Minus vor dem Achsennamen in `--schnitt -X=1.5` kehrt die Seite um. `--3d` unterstützt `bauteile`, `achsen`, `lasten`, `bewehrung`, `pruefkarte`, `netz`, `winkel`, `formzahl`, `kurzkante`, `langkante`, `dreieck`, `stablaenge`, `knoten`, `u`, `ux`, `uy`, `uz`, `rx`, `ry`, `rz`, `n`, `vy`, `vz`, `mt`, `my`, `mz`, `nx`, `ny`, `nxy`, `mxp`, `myp`, `mxy`, `qx`, `qy`, `reaktion`, `sohldruck` und `setzung`. Die Kürzel mxp und myp stehen für die Schalenmomente. Bei explizit angeforderten Ergebnissen rechnet STRUCT das bestätigte Gesamtmodell neu. Ohne `--fall` wird der erste Fall angezeigt. `--3d pruefkarte` wertet den aktiven bzw. ersten angelegten objektbezogenen Bereich zum bestätigten Gesamtmodell aus. Bei unbestätigtem Stand oder falschem Namen wird der Ergebnisstart abgelehnt. Die bloße Anzeige von Bauteilen und Bewehrung löst keine Berechnung aus.

Mit `--huelle min`, `--huelle max` oder `--huelle betrag` und optional `--gruppe` öffnest du den räumlichen Vergleich. Bei Reaktionen startet der Vergleich mit Rz. Eine unbekannte Gruppe und die gleichzeitige Angabe von `--fall` werden abgelehnt.

Mit `--modellbild` entsteht ein Modellblatt. `--capture` sichert stattdessen die gesamte Fensteransicht mit den Bedienelementen. Beide Wege benötigen eine grafische Sitzung und einen neuen Dateinamen. `--abstand` bezeichnet den zusätzlichen Abstand in m je Geschoss und lässt sich mit `bauteile`, `achsen`, `lasten`, `bewehrung` oder `pruefkarte` kombinieren.

## Fachdetails

In **Bewehrung**, **Holzbau**, **Stahlbau** und **Geotechnik** folgt die Ansicht dem geöffneten Fachgebiet. **Montage** kombiniert die Entwürfe. Unter **Details** kannst du das Gesamtmodell als Bezug einblenden, Baugruppen eingrenzen und die Darstellung von Verbindungsmitteln, Bohrungen, Wasserständen oder Baugrundschichten ändern. Wähle die Geometrie, um zur zugehörigen Eingabe zu springen. Die [Anleitung zu den Fachbereichen](Module.md) erklärt, wie du vorhandene Daten übernimmst und veraltete Stände aktualisierst.

Unter **Dokumentation → 3D-Modell für weitere Fachbereiche** prüfst du alle Ebenen unabhängig vom aktuellen Ausschnitt. Die 3D-Datei enthält nur Anzeigegeometrie und deren Quellbezüge. Bei offenen Geometriezuordnungen ist der Export gesperrt.

## Technik

Beim normalen Windows-Start aus dem Explorer trennt STRUCT eine nur von der Anwendung belegte Konsole. Die Prüfung verwendet [GetConsoleProcessList](https://learn.microsoft.com/en-us/windows/console/getconsoleprocesslist) und [FreeConsole](https://learn.microsoft.com/en-us/windows/console/freeconsole). Der Aufruf aus einem vorhandenen Terminal, umgeleitete Ausgaben und die Rechen- und Bildbefehle behalten ihren Konsolenweg.

Die Kamera, die Rasterung, der Shader und der GPU-Pass basieren auf KIONOV.plan, Stand `e37726a`. Sie liegen jetzt gemeinsam mit dem Trefferindex in [kionov-ansicht3d](../module/ansicht3d/README.md). Die [Lizenz](../module/ansicht3d/LICENSE) liegt bei. WGPU verwendet einen eigenen 32-Bit-Tiefenpuffer im egui-Renderpass. Die vorbereitete Geometrie bleibt beim Drehen und Zoomen auf dem Gerät. STRUCT ergänzt freie FEM-Dreiecke, Linien mit Bildschirmbreite und eine räumliche Trefferprüfung am Mauszeiger. Die Projektion verwendet in der Draufsicht +X nach rechts und +Y nach oben.

In **Sicht → Darstellung** steht der erkannte Grafikadapter. **CPU-Rasterung** wechselt zur Scanlinien-Ansicht mit Objektpuffer. `--cpu` startet direkt mit Glow und der CPU-Ansicht. Beide Wege verwenden dieselben Bauteil- und Ergebnisdaten. Der Build ist eigenständig und benötigt weder eine PLAN-Installation noch einen externen Dienst.
