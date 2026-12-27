# Bořislavka · A · U157

[Wiki](README.md) · [Inventura](network.md) · [Metodika](reconstruction.md)

**Datum kontroly** 26. 12. 2026  
**Modelovaný stav a výluky** běžný provoz, stav od otevření 6. 4. 2015.  
**Stav** podklady shromážděny z PID a veřejných zdrojů. Průchod, provoz a výtvarná kontrola ve hře zatím chybí.

## Jak stanici poznat

Jedna klenba, třešňové lamely na stěnách a zelený pruh ve výši názvu. V ose nástupiště tmavší červený pás dlažby a nerezové stožáry se svítidly. Východní konec má eskalátory, **západní pouze výtahy**. Schodiště z nástupiště na západ PID neuvádí.

## Trasy

| Od | Do | Patro | Způsob a směr | Přístupnost |
|---|---|---|---|---|
| E1, E2 | východní vestibul | 0 → −1 | E1 40 stupňů, E2 bez zvláštní vazby schodů | ne |
| E3, E4 | východní vestibul | 0 → −1 | po 42 stupních, u E3 také výtah | E3 ano |
| E5 | východní vestibul | 0 → −1 | 45 stupňů | ne |
| východní vestibul | nástupiště | −1 → −2 | eskalátory | ne |
| E6 | západní vestibul | 0 → −1 | 32 stupňů nebo výtah | ano |
| E7 | západní vestibul | 0 → −1 | v PID bez vazby schodů | ne |
| E8 | západní vestibul | 0 → −1 | 31 stupňů nebo výtah | ano |
| západní vestibul | nástupiště | −1 → −2 | jen výtahy | ano |

Vše podle PID 24. 11. – 7. 12. 2026. 

## Geometrie a rozpory

| Veličina | Hodnota a původ | Volba pro hru a co ověřit |
|---|---|---|
| Délka | [Wikipedie](https://cs.wikipedia.org/wiki/Bo%C5%99islavka_(stanice_metra)) uvádí celou stanici 193 m. | Nejde o délku nástupiště, tu vzít z hran. |
| Hloubka | Wikipedie 26,7 m ke středu stanice, [Metroskop](https://metroskop.cz/stanice/borislavka) 25,9 m ke koleji (266 a 292 m n. m.). | Rozdíl plyne z jiného vztažného bodu. Výchozí je výška koleje. |
| Výtahy na západě | PID má jedinou vazbu, Wikipedie i snímky mluví o výtazích v množném čísle. | Ověřit počet kabin. Dvě kabiny ovlivní šířku čela nástupiště. |
| Východy E2 a E7 | V PID chybí schodišťová vazba. | Nevymýšlet počet stupňů, dohledat v OSM. |

## Obrazové reference

| Místo | Pozorování | Snímek | Co chybí |
|---|---|---|---|
| Osa nástupiště | Nerezové portály v popředí, červený střední pás dlažby, zelené linky nad hranami | [13. 6. 2015, Jklamo](https://commons.wikimedia.org/wiki/File:BorislavkaMetro_17.JPG) | Snímek po roce 2020 |
| Nástupiště šikmo | Stožáry se svítidly, lavičky v ose, světlý lamelový strop | [8. 4. 2015, VitVit](https://commons.wikimedia.org/wiki/File:Bo%C5%99islavka_-_peron_2.JPG) | Západní čelo s výtahy |

Snímky slouží jen k porovnání, do repozitáře se nepřebírají.

## Ověření ve hře

- [x] Všechny povolené kombinace vstupů, směrů a výstupů, včetně přestupů (automatický test)
- [ ] Bezbariérové cesty nebo zdokumentované omezení
- [ ] Kolize, navigace, čitelnost cedulí a přechody mezi kamerami
- [ ] Pohled z očí, za postavou i shora při shodných podmínkách
- [ ] Nástup, výstup, dav, zvuk, uložení a obnovení
- [ ] Čas snímku, načítání a paměť na uvedeném stroji
