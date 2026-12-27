# Náměstí Míru · A · U476

[Wiki](README.md) · [Plán](../../plans/051-walkable-metro.md) · [Zdrojové sady](sources.md)

**Stav k 26. 12. 2026** · průchozí prototyp v nativním Rustu. Cílem je dnešní stanice A. [Projekt stanice D](https://www.dpp.cz/metro-d/stanice/stanice-namesti-miru) patří do jiné časové vrstvy.

## Jak se v ní vyznat

Čtyři pevná schodiště se sbíhají do jednoho vestibulu. Odtud vede trojice eskalátorů do zkrácené střední lodi. Sedm průchodů propojuje střed s bočními prostory u kolejí. [Encyklopedie Prahy 2](https://encyklopedie.praha2.cz/stavba/3692-stanice-metra-namesti-miru) popisuje konstrukci i starší vzhled. [Metroskop](https://metroskop.cz/stanice/namesti-miru) uvádí výstupy a odhad převýšení.

| Vstup | Uzel PID | Stupně | Lokální poloha prototypu v metrech (východ, sever) |
|---|---|---:|---:|
| E1 | U476S1E1 | 30 | 135,3 / 18,3 |
| E2 | U476S1E2 | 28 | 97,9 / −22,8 |
| E3 | U476S1E3 | 34 | 119,6 / −37,3 |
| E4 | U476S1E4 | 34 | 137,5 / −12,9 |

Polohy jsou lokální souřadnice [layout.rs](../../rust/crates/sop-native/src/miru/layout.rs). Prototyp přiřazuje herní vstupy od západu v pořadí E2, E3, E1, E4. Při přechodu na generátor zachovat přímo označení PID.

## Co je doložené a co dopočítané

| Veličina | Podklad | Rozhodnutí a další ověření |
|---|---|---|
| Vnitřní síť | PID 24. 11. – 7. 12. 2026, 3 úrovně, 12 vazeb, jeden záznam eskalátoru | Tři fyzické pásy podle OSM. Žádná výtahová vazba v této verzi. Ověřit aktuální provoz před vydáním. |
| Délka stanice | Praha 2 uvádí 114,7 m. Obrys OSM má v místním půdorysu asi 115 m. | Model používá boční úseky x = 213 až 328 m. Délku použitelné nástupní hrany ověřit samostatně. |
| Koleje | DTM DI 30. 9. 2026, vzorky os v oblasti zhruba 198,3–198,8 m, rozestup přibližně 23 m | Kontrola měřítka. Model sklon kolejí zatím nezachycuje. Metroskop uvádí 200 m. Před vyrovnáním porovnat přesnou polohu vzorků a výškový systém. |
| Eskalátory | Konce OSM přibližně x = 186 a 261 m. [Rádio Praha](https://praha.rozhlas.cz/namesti-miru-ukryva-nejhlubsi-stanici-prazskeho-metra-dolu-vedou-eskalatory-9642905) uvádí délku 87 m. | Při vodorovné délce 75 m a předpokládaném sklonu 30° vychází převýšení 43,3 m a šikmá délka 86,6 m. Ověřit vodorovné dojezdy. |
| Hloubka | Praha 2 uvádí 52 m ke středu nástupiště, Metroskop 53 m ke koleji. | Prototyp má vestibul v nule, vstupy +5 m a podlahu −43,3 m. Rozdíl 48,3 m se vztahuje ke vstupu. Ověřit terén nad nástupištěm a výšku hrany nad kolejí. |
| Pilíře | Praha 2 zmiňuje možnost zúžení na 1,5 m. | Model má třímetrové bloky v sedmimetrovém rytmu. Získat čelní snímek s měřítkem, ověřit poměr šířky otvoru a pilíře. |

**Pozor na záměnu délek.** Praha 2 uvádí i délku tunelu 75 m. Ve výpočtu výše používáme vodorovný rozdíl z OSM. Stejné číslo samo nepotvrzuje shodné koncové body nebo způsob měření.

## Výtvarná rešerše

Původní provedení podle Prahy 2 kombinovalo žluté hliníkové desky, modrý pás, modrý strop střední lodi a tvarovanou nerez na pilířích. V letech 1998–1999 proběhla rekonstrukce a světelný objekt ve vestibulu byl odstraněn. Současné modré stěny a hnědé pilíře ve hře jsou pracovní volba.

### Dohledané pohledy

Snímky z Wikimedia Commons prohlédnuté 26. 12. 2026. Novější než z roku 2024 jsme odsud nenašli, vestibul je jen z roku 2012. Směr podle čísla koleje snímky nedokládají, proto rozlišujeme jen to, co je na nich vidět.

| Místo a směr | Co je vidět | Datum a snímek |
|---|---|---|
| Vestibul | Tmavý lamelový strop, světlé obložení stěn s osvětlenými vitrínami, tmavý hranatý sloup, velkoformátová dlažba | [10. 6. 2012, IngolfBLN](https://commons.wikimedia.org/wiki/File:Praha_-_Metro_-_N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(7173363063).jpg) |
| Eskalátory shora | Bílý kruhový tunel, svítidla po obou stranách vrcholu, reklamní rámy na stěnách | [16. 3. 2015, VitVit](https://commons.wikimedia.org/wiki/File:Metro_A_N%C3%A1m%C4%9Bst%C3%AD_m%C3%ADru_schody.jpg) |
| Eskalátory zdola, od lodi | Světlá klenba předsálí, stěny z bílého žilkovaného mramoru, nerezové balustrády, vpravo hnědé ohrazení opravy | [20. 5. 2024, IMG 6006](https://commons.wikimedia.org/wiki/File:N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(metro_station)_2024-05-20_IMG_6006.JPG) |
| Střední loď po ose | Modrá lesklá klenba, zlatavé náběhy, dvě řady zářivek, pilíře ze svislých tmavých nerezových profilů, světlá dlažba s tmavšími pruhy | [14. 2. 2021, (011)](https://commons.wikimedia.org/wiki/File:Stanice_N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(011).jpg), [14. 8. 2024, Pražan2024](https://commons.wikimedia.org/wiki/File:Namesti_miru_20240814_152557.jpg) |
| Slepé čelo střední lodi | Tmavě šedé kamenné desky a dva žluté rámy s informacemi | [20. 5. 2024, IMG 6003](https://commons.wikimedia.org/wiki/File:N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(metro_station)_2024-05-20_IMG_6003.JPG) |
| Nástupiště, kolej po pravé ruce | Zlaté pole s modrým pásem a stříbrnou řadou pod ním, vlevo nerezové pilíře, dál bílý mramor bez prostupů | [14. 2. 2021, (004)](https://commons.wikimedia.org/wiki/File:Stanice_N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(004).jpg) |
| Nástupiště, kolej po levé ruce | Stejná skladba stěny zrcadlově, čočky se střídají s hladkými úseky | [14. 2. 2021, (022)](https://commons.wikimedia.org/wiki/File:Stanice_N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(022).jpg) |
| Prostup ze střední lodi ke koleji | Žebrovaný nerez po stranách, nerezová trubka u podlahy, za kolejí modrý pás | [14. 2. 2021, (027)](https://commons.wikimedia.org/wiki/File:Stanice_N%C3%A1m%C4%9Bst%C3%AD_M%C3%ADru_(027).jpg) |

**Závěr pro barvy.** Stěny za kolejemi jsou převážně zlaté. Modrý je jen pás ve výši názvu, v pořadí tyrkysová, tmavě modrá, tyrkysová a stříbrná řada. Modrá patří také na klenbu střední lodi. Pilíře mají být z tmavého nerezu, ne hnědé. Hnědá ohrada na snímcích z roku 2024 zakrývala opravu eskalátoru a do modelu nepatří. Hodnoty barev jsou v [metro_styles.json](../../pipeline/metro_styles.json).

### Co ještě chybí

| Chybějící současný snímek | Co z něj zjistit |
|---|---|
| Pohled zpod eskalátorů po ose střední lodi | Barva klenby, rytmus svítidel, první a poslední průchod |
| Kolmo přes hranu na protější stěnu | Skladba čoček, směr reliéfu, nápis a pás obkladu |
| Detail pilíře a lavičky | Materiál, výška soklu, tvar sezení a spáry |
| Horní a dolní podesta | Šířky, dojezdy, madla, signalizace a osvětlení |
| Vestibul a přístupy E1–E4 | Rozcestí, skutečné texty cedulí, označovače a změny povrchů |

## Jak ověřit výsledek

Z adresáře `rust/` spusť `cargo test --release --locked -p sop-native --example miru` a pro šest pohledů `cargo run --release --locked -p sop-native --example miru`. [Testy](../../rust/crates/sop-native/src/miru/tests.rs) kontrolují cesty a překážky. [Příklad](../../rust/crates/sop-native/examples/miru.rs) renderuje tentýž interiér bez města. Ovládání popisuje [příručka](../handbook.md).

Lokální integrační zkouška 26. 12. prošla z E1 do severní části nástupiště, ven přes E2, zpět přes E2 k jižní hraně a do nabídky jízdenek. Další zkouška má zahrnout plynulý přechod z chodníku, opačný směr eskalátoru, třetí osobu a příjezd vlakem. Tyto výsledky dosavadní zkouška nedokládá.
