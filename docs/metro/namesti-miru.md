# Náměstí Míru · A · U476

[Wiki](README.md) · [Plán](../../plans/051-walkable-metro.md) · [Zdrojové sady](sources.md)

**Stav k 27. 12. 2026** · stanice z generátoru, průchozí v nativním Rustu. Cílem je dnešní stanice A. [Projekt stanice D](https://www.dpp.cz/metro-d/stanice/stanice-namesti-miru) patří do jiné časové vrstvy.

## Jak se v ní vyznat

Čtyři pevná schodiště se sbíhají do jednoho vestibulu. Odtud vede trojice eskalátorů do zkrácené střední lodi. Sedm průchodů propojuje střed s bočními prostory u kolejí. [Encyklopedie Prahy 2](https://encyklopedie.praha2.cz/stavba/3692-stanice-metra-namesti-miru) popisuje konstrukci i starší vzhled. [Metroskop](https://metroskop.cz/stanice/namesti-miru) uvádí výstupy a odhad převýšení.

| Vstup | Uzel PID | Stupně | Poloha v prvním prototypu v metrech (východ, sever) |
|---|---|---:|---:|
| E1 | U476S1E1 | 30 | 135,3 / 18,3 |
| E2 | U476S1E2 | 28 | 97,9 / −22,8 |
| E3 | U476S1E3 | 34 | 119,6 / −37,3 |
| E4 | U476S1E4 | 34 | 137,5 / −12,9 |

První prototyp měl vlastní rozměry a pořadí vstupů. Dnešní stanice používá polohy a označení PID ze [stations.json](../../rust/crates/sop-metro/data/stations.json).

### Vstupy z ulice

Prohlédnuté 27. 12. 2026 na Wikimedia Commons a Google Street View (září 2024), do repozitáře se nic nepřebírá. Na fotkách je otevřené schodiště asi 4,5 m široké, obložené velkými deskami šedé žuly, s hrubší vnější stranou a světlejší krycí deskou. Nad průchodem je nápis stanice, vedle zelený čtverec se šipkou metra, kamera a reproduktor. Po stěnách běží nerezové madlo, první stupeň má žlutou linku a před schody leží drobná mozaika a rohože.

Model má stejné prvky u všech čtyř vstupů. Směr schodů E3 a E4 dolů (36° a 217°) je podle OpenStreetMap, předtím mířily rovnou k vestibulu. Rozměry stěn, krycích desek a cedulí jsou odhad z fotek, ne zaměření. Chybí keře a bedna na posyp vedle E2.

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

Původní provedení podle Prahy 2 kombinovalo žluté hliníkové desky, modrý pás, modrý strop střední lodi a tvarovanou nerez na pilířích. V letech 1998–1999 proběhla rekonstrukce a světelný objekt ve vestibulu byl odstraněn.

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
| Vestibul a chodby od E1–E4 | Rozcestí, skutečné texty cedulí, označovače a změny povrchů |

## Jak ověřit výsledek

V adresáři `rust/`:

- `cargo test --release -p sop-metro` projde cesty ve všech stanicích.
- `cargo run --release -p sop-metro --example shot -- ../screenshots/metro U476:platform,hall,top` vyfotí stanici bez města.

V kořeni repozitáře projde `node scripts/rust-metro.mjs --exits --at 50.075104,14.437344,200 --out docs/evidence/metro/miru` všechny čtyři východy přímo ve hře.

Při zkoušce 26. a 27. 12. šlo sejít z ulice, nastoupit, dojet do další stanice a vyjít v její ulici. Ověřené bylo i uložení během jízdy, jízdenka a pohled ve dne, při západu slunce, v noci a v dešti.

Změřeno 27. 12. v rozlišení 1920 × 1080, kvalita Ultra, Vulkan, GeForce RTX 5060 Ti:

| Místo | Medián | p95 | p99 |
|---|---:|---:|---:|
| Ulice u schodů | 9,6 ms | 13,7 ms | 14,6 ms |
| Schody s výhledem ven | 10,0 ms | 11,4 ms | 12,2 ms |
| Eskalátory | 2,0 ms | 6,3 ms | 6,8 ms |
| Nástupiště, vlastní oči | 1,4 ms | 7,2 ms | 7,8 ms |
| Nástupiště, pohled shora | 2,0 ms | 7,7 ms | 8,3 ms |
| Jízda | 0,7 ms | 4,0 ms | 5,2 ms |
| Ulice po příjezdu | 7,9 ms | 10,2 ms | 12,1 ms |

Celá hra při tom zabrala nejvýš 2,4 GiB grafické paměti. Na MacBooku Air s čipem M5 hra stejnou cestu projela a obraz pod Metalem je v pořádku. Rychlost se tam změřit nepodařila, protože měl zhasnutý displej.
