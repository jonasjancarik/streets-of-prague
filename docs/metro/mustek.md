# Můstek · A a B · U1072

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 27. 12. 2026  
**Modelovaný stav a výluky** běžný provoz obou linek a přestupu.  
**Stav** stanice je ve hře průchozí a vstupy z ulice jsou přestavěné podle fotek. Co ještě není ověřené, je v seznamu na konci.

## Jak stanici poznat

**A** má dvě řady hnědých kamenných sloupů po celé délce a sytě žluté čočky za kolejemi. V ose střední lodi se otevírají přestupní eskalátory. **B** je bílá, s béžovohnědým keramickým pásem, silnými kamennými sloupy a převýšenou střední lodí. Obě jsou sloupové, mezi loděmi se prochází skoro všude.

Vestibuly jsou tři: Na Můstku a střed Václavského náměstí pro A, Jungmannovo náměstí pro B. [Wikipedie](https://cs.wikipedia.org/wiki/M%C5%AFstek_(stanice_metra)) popisuje jejich rozmístění.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E2 až E8 (A) | vestibul Na Můstku | 0 → −1 | 26 až 36 stupňů, u všech také jednosměrný eskalátor | ne |
| E9 až E17 | vestibul Václavské náměstí | 0 → −1 | po 30 stupních, u E12 a E15 eskalátor nahoru | ne |
| E2 až E4 (B) | vestibul Jungmannovo náměstí | 0 → −1 | po 32 stupních a eskalátor | ne |
| oba vestibuly A | konce nástupiště A | −1 → −2 | po jednom eskalátorovém tunelu | ne |
| vestibul B | západní konec nástupiště B | −1 → −4 | dva eskalátorové úseky v pravém úhlu | ne |
| nástupiště A | přestupní chodba | −2 → −3 | čtyři eskalátorové vazby, dvě obousměrné a dvě jen dolů | ne |
| přestupní chodba | střed nástupiště B | −3 → −4 | dvě schodiště po 19 stupních | ne |
| přestupní chodba | východní konec nástupiště B | −3 → −4 | 24 stupňů | ne |
| E1 | přestupní chodba, A i B | 0 → −3 → −2, −4 | výtah z ulice a druhý výtah mezi patry | ano |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Délky | [Metroskop](https://metroskop.cz/stanice/mustek): nástupiště A 150,8 m, B 109,6 m. Wikipedie: střední tunel A 167 m a 24 párů sloupů. | Rozteč sloupů A vychází na 6,3 až 7,0 m podle toho, kterou délku pokrývají. Do dat zatím 6,3 m. |
| Hloubky | Metroskop: kolej A 30,6 m a B 41,0 m pod povrchem (166 a 156 m n. m.). Wikipedie: 29,3 a 40,3 m. | Svislý rozdíl kolejí asi 10 m se ve zdrojích shoduje. |
| Dvě přestupní cesty | První ze středu B, druhá z východního konce B. Obě se potkávají pod A. | Neslučovat. Vedou do různých míst nástupiště B. |
| Číslování východů | E2, E3 a E4 existují pro A i B, E8 má v PID dva body. | Rozlišovat podle ID bodu, na ceduli psát i linku. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| A, nástupiště a stěna | Hnědé sloupy s nerezovým soklem, žluté čočky, spodní řady hladké | [13. 4. 2026, Gforce800](https://commons.wikimedia.org/wiki/File:M%C5%AFstek_station.jpg) | Osa střední lodi po rekonstrukcích |
| A, ústí přestupu | Schodiště a eskalátor v portálu mezi sloupy | [1. 3. 2016, SimcaCZE](https://commons.wikimedia.org/wiki/File:VytahMustek_AB_(10).jpg) | Současný stav cedulí |
| B, stěna | Bílé panely nad i pod béžovohnědým pásem | [15. 5. 2025, Sciking](https://commons.wikimedia.org/wiki/File:Wikimedia_Youth_Conference_2025_-_Pre_-_Prague_S2.jpg) | Kolmý pohled |
| B, střední loď | Oblé kamenné sloupy, žlutý nosník se svítidly | [4. 12. 2017, VitVit](https://commons.wikimedia.org/wiki/File:Metro_B_M%C5%AFstek_lo%C4%8F_1.jpg) | Západní čelo |
| Přestupní chodba k výtahu | Bílé stěny, šedá podlaha, lamelový strop | [17. 5. 2016, VitVit](https://commons.wikimedia.org/wiki/File:M%C5%AFstek_pr%C5%AFchod.jpg) | Dlouhá chodba B → A |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

### Vstupy z ulice

| Vstup | Podoba v modelu | Podklad |
|---|---|---|
| E3 a E4 linky B, Jungmannovo náměstí | Tmavá žula, žluté zábradlí, větrací mřížky, dvouramenná lampa, stojan s plánem, nerezové konce eskalátorů | Fotky z Commons a Street View |
| E8 schody i eskalátor, Provaznická | Zasklený přístřešek u kamenné stěny, pás s názvem, zelený čtverec se šipkou, žulový sloupek | Street View |
| E5 až E7, E16, E17 | Otevřené schodiště obložené světlým kamenem. Ve skutečnosti jsou v podloubí domů, které mapa nemá. | Část vstupů na Street View |
| E12 až E15 | Šedá žula | Street View, část zakrytá stavbou |
| E2, E3 a E4 linky A, E10, E11 | Obklad podle sousedních vstupů | Fotku jsme nenašli |

Třináct bodů z PID (E2 až E8, E10, E11, E15 až E17) leží uvnitř domů, protože mapa nemá
podloubí. Schody proto stojí na nejbližším volném chodníku, nejvýš 4 m od bodu, a vedou
podél domu; polohy a důvod jsou v `pipeline/metro_overrides.json`. Mapa má v domech dál krátké
průchody, které k původním bodům vedly. Hra je při načtení zacelí (`METRO_DOORS`
v `sop-world/src/passages.rs`), skutečné pasáže zůstávají.

Zdi, zábradlí eskalátorů a zadní strana schodiště zastaví hráče i chodce. Dolů se jde jen
otevřeným koncem.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [x] Čas snímku a paměť: v 8 hodin ráno, 1920 × 1080, Ultra, GeForce RTX 5060 Ti. Medián 4,0 až 5,5 ms, p95 nejvýš 11,1 ms, p99 nejvýš 12,9 ms, nejdelší snímek 92 ms, 2,3 GiB grafické paměti
