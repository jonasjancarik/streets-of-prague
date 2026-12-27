# Muzeum · A a C · U400

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** běžný provoz obou linek a přestupu.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

**A** má pole šampaň s měděně hnědými a červenohnědými čočkami, bílý mramor na pilířích a zkrácenou střední loď. **C** je mělká hala bez sloupů se světlým mramorem a tmavým pásem, jejíž strop se směrem k Hlavnímu nádraží stupňovitě snižuje. Obě části sdílejí vestibul. Přestup vede ze střední lodi A nahoru doprostřed nástupiště C.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1 | vestibul | 0 → −2 | 25 stupňů, eskalátor jen nahoru | ne |
| E2 | vestibul | 0 → −2 | 28 stupňů | ne |
| E3 | vestibul | 0 → −1 → −2 | 33 a 35 stupňů | ne |
| E4 | vestibul | 0 → −1 → −2 | 56 stupňů nebo eskalátor nahoru, dál 11 stupňů | ne |
| E5 | vestibul | 0 → −1 → −2 | 25 stupňů, chodba a společných 11 stupňů | ne |
| vestibul | nástupiště C, jižní konec | −2 → −3 | 29 stupňů a eskalátor | ne |
| vestibul | nástupiště A | −2 → −4 → −5 | eskalátory a 22 stupňů | ne |
| nástupiště A | nástupiště C | −5 → −4 → −3 | eskalátory ze střední lodi, pak krátký eskalátor nahoru | ne |
| nástupiště C | nástupiště A | −3 → −4 → −5 | krátký eskalátor dolů, pak dlouhé eskalátory | ne |
| E6 | nástupiště C, severní konec | 0 → −3 | výtah | ano |
| E7 | nástupiště A, východní konec | 0 → −5 | výtah | ano |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Střední loď A | [Wikipedie](https://cs.wikipedia.org/wiki/Muzeum_(stanice_metra)) i [Metroskop](https://metroskop.cz/stanice/muzeum) uvádějí 69,1 m, Wikipedie devět párů prostupů. | Průměrný rytmus asi 7,7 m. Loď byla kvůli výtahu prodloužena, rytmus proto nemusí být pravidelný. |
| Hloubky | Metroskop: kolej A 36,5 m a C 11,5 m pod povrchem (182 a 200 m n. m.). Wikipedie: 34 a 10 m. | Mezi kolejemi asi 18 m. Terén nad oběma částmi se liší o 6 m, neodečítat hloubky od sebe. |
| Východ z A | Vede bokem nad jižní kolejí mimo osu stanice a začíná 22 stupni. | Samostatná cesta, nespojovat s přestupním tunelem. |
| Přestup bez schodů | PID má výtahy E6 a E7 oddělené, každý na ulici. | Bezbariérový přestup A ↔ C vede přes povrch. |
| Strop C | Klesá po stupních směrem k Hlavnímu nádraží (Wikipedie). | Výšky stupňů nemají číselný zdroj, vzít z fotografií. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| A, nástupiště | Pás tmavě červených čoček, bílé mramorové desky na pilířích, tmavá podlaha | [11. 6. 2025, Kryštof Jelínek](https://commons.wikimedia.org/wiki/File:Muzeum_v_no%C4%8Dn%C3%ADch_hodin%C3%A1ch,_Metro_A,_Praha.jpg) | Kolej opačného směru |
| A, střední loď | Světlé stěny pilířů, dvě řady svítidel, zlatavá klenba | [28. 6. 2018, Janusz Jakubowski](https://commons.wikimedia.org/wiki/File:Metro_in_Prague_(42355058154).jpg) | Současný snímek s oběma čely |
| C, stěna | Bílý mramor dole i nahoře, široký tmavý pás uprostřed | [15. 3. 2024, Aktron](https://commons.wikimedia.org/wiki/File:Praha,_Nov%C3%A9_m%C4%9Bsto,_stanice_Muzeum_C.jpg) | Část s názvem |
| C, celá hala | Hala bez sloupů, světla v podélných řadách, zakryté ústí přestupu uprostřed | [30. 8. 2017, VitVit](https://commons.wikimedia.org/wiki/File:Muzeum_stanice_metra_4.jpg) | Stupně stropu z boku |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
