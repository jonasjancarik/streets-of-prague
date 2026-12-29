# Plán AI pro rychlou jízdu a policejní honičky

**Stav návrhu** — nejdřív ověřit na automatickém řidiči, potom zapojit do policejních honiček.

Řidič má umět rychle projet městem, předvídat pohyb provozu a poznat,
kdy se vyplatí předjíždět a kdy už musí brzdit. Prvním měřítkem úspěchu
je průjezd z Újezdu na Nádražní bez převrácení auta a s dostatečnou
rychlostí pro odhalení záseků při načítání města.

## Společné řízení

[Testovací řidič](../scripts/rust-driving-controls.mjs) dnes sleduje
body trasy metodou Pure Pursuit. [Policie](../rust/crates/sop-native/src/native_police.rs)
už plánuje trasy, předvídá polohu hráče a volí taktiku včetně PIT manévru.
Oběma chybí průběžná volba průjezdné stopy v běžném provozu.

Každý řidič si ponechá svůj cíl. Společný plánovač v Rustu dostane
úsek trasy, cílovou rychlost, vlastnosti auta a snímek okolí. Vrátí
krátkou stopu, doporučenou rychlost a důvod volby. Testovací režim
i policie budou používat běžné řízení, plyn a brzdy se stejnou fyzikou.

1. Přibližně desetkrát za sekundu navrhnout několik stop na příští
   2–3 sekundy. Zahrnout pokračování, brzdění, objetí z obou stran
   a návrat do pruhu. Výhled prodloužit alespoň na brzdnou dráhu.
2. Podél každé stopy ověřit prostor pro celé auto včetně rohů při
   zatáčení. Zohlednit obrubníky, sloupy, zaparkovaná auta, nástupiště
   a výškovou úroveň silnice. Neznámý prostor považovat za rizikový.
3. Porovnat polohu auta v čase s očekávaným pohybem chodců, aut
   a tramvají. U tramvaje počítat s délkou celé soupravy a obloukem kolejí.
4. Vyřadit fyzicky nezvládnutelné manévry podle přilnavosti, poloměru
   zatáčení, brzdění a rizika převrácení. Z průjezdných variant vybrat
   nejlepší postup k cíli s ohledem na odstup a plynulost. Držet zvolenou
   stranu objíždění, dokud má dostatečnou rezervu.
5. Když není kudy projet, brzdit. Před couváním ověřit místo za autem.
   Při nedostatku času na výpočet použít ještě bezpečnou část předchozí
   stopy nebo zpomalit. Plánování nesmí čekat na načtení dalších dat.

## Etapy

### 1. Srovnávací jízdy

- [ ] Zachovat původní Pure Pursuit jako přepínatelnou referenci.
- [ ] Uložit opakovatelnou trasu Újezd – Švandovo divadlo – náměstí
  Kinských – Štefánikova – Anděl – Nádražní. Otestovat oba směry
  s Hanbitem Daro, stejným počátečním provozem a cílem 130 km/h na rovince.
- [ ] Oddělit čekání simulace na data, dlouhý snímek, úmyslné brzdění,
  uvíznutí v provozu a převrácení. Uložit čas, souřadnice, rychlost,
  číslo kroku fyziky a důvod rozhodnutí řidiče.

### 2. Testovací řidič

- [ ] Nejprve zvládnout odstavené auto, zúžení u zastávky a ostrou zatáčku.
  Potom přidat kolonu, protijedoucí auto, tramvaj a chodce za překážkou.
- [ ] Ověřit i situaci, kdy jedinou správnou volbou je zastavit.
  Testovat s nízkým osobním autem i vyšším MPV.
- [ ] V diagnostice zobrazit zvažované stopy, místo očekávaného střetu
  a důvod zamítnutí každé varianty.
- [ ] Porovnat alespoň deset dvojic jízd v každém směru. Zaznamenat
  dokončení, nehody na kilometr, převrácení, čas jízdy, podíl vzdálenosti
  nad 90 km/h a dobu výpočtu AI včetně 99. percentilu.

Do policejní fáze přejít po snížení počtu nehod bez poklesu úspěšnosti
dokončení. Zvlášť ověřit, že pokles záseků nevysvětluje pomalejší jízda.
Při změně stopy zopakovat průjezd problematickým místem původní trasou.

### 3. Policie a další řidiči

- [ ] Zapojit plánovač mezi volbu policejního cíle a
  [ovládání vozu](../rust/crates/sop-core/src/police.rs). Zachovat
  nadjíždění, zátarasy, pátrání a pravidla pro zahájení PIT manévru.
- [ ] Při honičce více hlídek sdílet zamýšlenou stranu předjetí.
  Ověřit, že se hlídky navzájem neblokují a umějí zrušit PIT,
  když do plánované dráhy vjede civilní auto.
- [ ] Měřit udržení kontaktu s hráčem, vedlejší nehody a čas výpočtu
  při více hlídkách. Rozložit přepočty jednotlivých aut mezi snímky.

| Profil | Volba jízdní stopy |
| --- | --- |
| Testovací řidič | Rychlý a opakovatelný průjezd podle zadané trasy |
| Hlídka | Udržení kontaktu, předjetí i protisměrem nebo po volných kolejích |
| Zásahová jednotka | Koordinované nadjetí a řízený kontakt s cílem při povoleném PIT |
| Prchající řidič | Proměnlivá volba mezer a únikových cest |
| Civilista | Dodržování předpisů, větší odstup a ochota počkat |

Prchající řidič a civilista jsou pozdější možnosti rozšíření.

### 4. Dlouhodobé testování Prahy

- [ ] Spustit hodinovou jízdu po více trasách s reprodukovatelným provozem.
  Po nehodě uložit výsledek pokusu před zahájením dalšího.
- [ ] Sestavit přehled opakovaných problémů podle místa a příčiny.
  Ke každému připojit nastavení jízdy, krátkou historii vstupů a čas
  pro dohledání ve videu. Výstupy ukládat lokálně do `docs/evidence/`.
