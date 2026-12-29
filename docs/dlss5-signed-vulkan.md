# DLSS 5 NR přímo ve Vulkanu

Streets of Prague na Windows x64, RTX 5060 Ti 16 GB, ovladač 621.40. Záznam z 28. 12. 2026. [Původní experiment s odděleným procesem](dlss5-vulkan-plan.md) zůstává k dispozici jako srovnávací základ.

## Jak vybrat model

| Spuštění nativní hry | Model | Proces |
|---|---|---|
| `--dlss-nr --dlss-nr-preset saved` | Uložený model, poprvé Lite | Jen hra |
| Bez volby NR | Žádný | Hra |
| `--dlss-nr` | 310.8.0.0 z původního NeuralScreen | Hra a dřívější pomocný proces |
| `--dlss-nr --dlss-nr-preset full` | 310.9.16.0, A, hodnota 1 | Jen hra |
| `--dlss-nr --dlss-nr-preset lite` | 310.9.16.0, B, hodnota 2 | Jen hra |

Přímá cesta vyžaduje sestavení s `nr-direct`. V obou přímých režimech se používá barva, hloubka, pohyb kamery, dopravy a postav ze stejného snímku. Rozhraní hry se vykreslí až po návratu z NR. Samostatnou aplikaci NeuralScreen není třeba spouštět. Chyba aktivace nechá ve hře původní scénu. Hra v takovém případě automaticky nepřechází na starou DLL.

## Původ souborů

- [NeuralScreen 3.0.1](https://github.com/perseval-BLR/NeuralScreen/releases/tag/v3.0.1) byl při stažení nejnovější vydanou verzí. SHA-256 archivu `neuralscreen-v3.0.1-full.zip` souhlasí s údajem GitHubu, `2a6824526695f1480c99f5b5abe07f789bf7805de464ef6f4ce3204bf0c44681`.
- Knihovna z `native/libraries/nvngx_dlssnr.dll` má 266 424 944 bajtů a SHA-256 `2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f`. Shoda s [manifestem](https://github.com/perseval-BLR/NeuralScreen/blob/v3.0.1/runtime-manifest.json) a nezávislá místní kontrola Windows Authenticode dopadly úspěšně. Podepisující společností je NVIDIA Corporation, časové razítko poskytl DigiCert. Záznam je v `docs/evidence/nr/310916-signature.json`.
- Soubor ve složce `native/` o úroveň výše je starší model 310.8 s jiným otiskem a neplatným podpisem. Používá jej pouze původní srovnávací běh. [Popis rozdělení modelů pro RTX 50](https://github.com/perseval-BLR/NeuralScreen/blob/v3.0.1/native/libraries/README.md) a [popis předvoleb A a B](https://github.com/perseval-BLR/NeuralScreen/blob/v3.0.1/TECHNICAL.md).
- NVIDIA poskytuje [vývojovou knihovnu NGX x64](https://github.com/NVIDIA/DLSS/tree/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/x64) a [hlavičky](https://github.com/NVIDIA/DLSS/tree/9981c6350dc58c0ce21f024fd65e31e851c31689/include). Lokální `ngxsdk.dll` je náš obal nad statickou knihovnou `nvsdk_ngx_d.lib`. Kontrola podpisu výše se týká modelu NVIDIA. Obal se sestavuje místně a má samostatný otisk. Před veřejným vydáním ověřit [podmínky použití](https://github.com/perseval-BLR/NeuralScreen/blob/v3.0.1/THIRD-PARTY-NOTICES.md) a podporované veřejné API pro NR. Binární soubory nejsou součástí repozitáře.

## Rozhraní a životní cyklus

Samotné volání `Init_Ext2` ze systémového `_nvngx.dll` zvládlo vytvoření i vyhodnocení podepsaného modelu. Po uvolnění feature a parametrů ale ukončení procesu selhalo s kódem 0xc0000005. Náhrada `GetCapabilityParameters` za `AllocateParameters`, změna cíle `Shutdown1` ani vynechání explicitního ukončení problém nevyřešily. Poslední varianta havarovala až po zápisu obrázku.

Funkční cesta používá `NVSDK_NGX_VULKAN_Init_with_ProjectID` z vývojové knihovny NVIDIA, vlastní UUID projektu a typ enginu Custom. [Lokální fork](../rust/vendor/dlss_wgpu/src/nr_bridge.cpp) nastavuje hodnoty přes exportované funkce NGX pro int, unsigned, float a ukazatele. Používá feature 18 a parametr `DLSSNR.Hint.Render.Preset`. Vývojové hlavičky této revize ještě číslo 18 vyhrazují, takže jde o experimentální rozhraní.

[Renderer](../rust/crates/sop-render/src/dlss_nr/direct.rs) drží jednu instanci NGX na zařízení hry. [Vulkan obrazy](../rust/crates/sop-render/src/nr_share.rs) v přímé cestě zůstávají na stejné frontě. Vstupy nejsou předávány do cizího procesu, nepoužívají se externí semafory ani kopie snímků do RAM. Zachovává se převod RGBA8 ↔ RGBA16F na GPU a kopie R32F a RG16F. Obrázky se do RAM čtou jen při výslovném diagnostickém snímání. Při ukončení se počká na dokončení příkazů, uvolní se feature a parametry a zavolá se `Shutdown1`. Přepnutí modelu za běhu uvolní relaci a vytvoří novou. Změny intenzit používají stávající relaci a obnoví historii obrazu.

## Nastavení přímo ve hře

V sestavení s přímou cestou otevři **Esc → Obraz → Možnosti grafiky → Pokročilé nastavení → Kvalita obrazu → DLSS 5 NR**. Model lze vypnout nebo zvolit Lite či Full. Šipky mění hodnoty po pěti procentních bodech. Enter cyklí hodnoty. Obnovit hodnoty vrátí všechny čtyři intenzity na 100 % a ponechá zvolený model. Při vypnutí zůstává rezervace renderovacích cílů dostupná pro zapnutí za běhu.

| Profil hry | Intenzita | Povrchy | Tónování | Tváře |
|---|---:|---:|---:|---:|
| Jemný | 50 % | 45 % | 35 % | 100 % |
| Přirozený | 80 % | 70 % | 60 % | 100 % |
| Realistický | 90 % | 90 % | 75 % | 100 % |
| Maximální | 100 % | 100 % | 100 % | 100 % |

Vlastní označuje kombinaci mimo tabulku. Nastavení se ukládá do profilu hry pod klíčem `dlssNR`. Volba `saved` načte i vypnutý stav. Vynucené `full` a `lite` načtou intenzity a nastaví model při spuštění. Nový profil nativní streamované hry používá vylepšenou grafiku i bez NR. Volba klasického režimu v profilu má přednost.

## Opakování

Z kořene projektu v PowerShellu 7. V prvním terminálu použít běžné prostředí sestavení hry doplněné o cesty k hlavičkám. Herní sestavení nepoužívá adresář cíle starého pomocného procesu.

```powershell
$env:DLSS_INCLUDE = "$PWD/.local-rust/nr-sdk"
$env:VULKAN_INCLUDE = "C:/Program Files/Epic Games/UE_5.9/Engine/Source/ThirdParty/Vulkan/Include"
node scripts/rust-worktree.mjs cargo build --features nr-direct --release --locked -p sop-native --bin sop-native
```

Druhý terminál potřebuje Rust gnullvm, LLVM MinGW a knihovny Microsoft VC 14.44 pro x64. Používají se `msvcrt.lib`, `msvcprt.lib`, `oldnames.lib` a `vcruntime.lib`. Umístění knihoven a binárky přizpůsobit místnímu sestavení. Cílový adresář musí být nový.

```powershell
$root = "$PWD/.local-rust"
$env:CARGO_HOME = "$root/cargo"
$env:RUSTUP_HOME = "$root/rustup"
$env:RUSTUP_TOOLCHAIN = "1.100.1-x86_64-pc-windows-gnullvm"
$env:PATH = "$env:CARGO_HOME/bin;$root/llvm-mingw-20261117-ucrt-x86_64/bin;$env:PATH"
./rust/vendor/dlss_wgpu/nr-probe/prepare-direct.ps1 `
  -Model "$root/nr-target/download-v3.0.1/nvngx_dlssnr.dll" `
  -SdkLib "$root/nr-sdk/nvsdk_ngx_d.lib" -MsvcLibDir "$root/nr-sdk" `
  -Game rust/target/release/sop-native.exe -Destination "$root/nr-target/nr-signed"
$game = "$root/nr-target/nr-signed/sop-nr.exe"
$map = '.codex-attachments/native-dec23'
$env:SOP_NR_HOME = "$root/nr-target/nr-live7" # jen pro porovnání s původním procesem
node scripts/rust-look.mjs --bin $game --map $map --out docs/evidence/nr/repeat-full --size 1920x1080 --spots ujezd-vitezna@14+trams --views eye,third,overhead --quality high --life --dlss-nr --dlss-nr-preset full --nr-pair
node scripts/rust-nr-check.mjs --bin $game --map $map --out docs/evidence/nr/repeat-check --dlss-nr-preset full
node scripts/rust-compare.mjs --baseline $game --candidate $game --map $map --dlss-nr --nr-vs-worker full --mode thorough --spot andel --size 1920x1080 --views eye,overhead --quality high
node scripts/rust-compare.mjs --baseline $game --candidate $game --map $map --dlss-nr --nr-vs-worker lite --mode thorough --reverse --spot andel --size 1920x1080 --views eye,overhead --quality high
```

## Lokální spuštění a měření

V testovacím adresáři `.local-rust/nr-target` je hlavní spouštěč `Play-DLSS.cmd` a varianty `Play-DLSS-Full.cmd` a `Play-DLSS-Lite.cmd`. Všechny čekají na frontu a používají stejný oddělený profil `profile-signed`, 1920 × 1080, High a FIFO. Kód pro frontu pouze spouští hru, žádný obraz nezpracovává. Knihovny jsou vedle `nr-menu/sop-nr.exe`. Jejich distribuce není součástí tohoto experimentu.

Měření na Andělu ve 14 h používá Immediate, 1920 × 1080, High a 4× MSAA. Všechny varianty běží ze stejného sestavení. A označuje starou DLL v pomocném procesu, B novou DLL ve hře. Pro Full je pořadí A–B–B–A, pro Lite B–A–A–B. Celkové FPS vychází z počtu snímků děleného časem obou průchodů danou kamerou. Čas GPU pro NR zahrnuje jen vyhodnocení modelu, vzorky pocházejí z celé relace po první evaluaci. Mění se verze knihovny i způsob integrace, takže nelze oddělit jejich vliv.

[Full](evidence/nr/ab9full/report.md) dosáhl při chůzi 67,7 FPS oproti 65,5 (+3,34 %), shora 98,8 oproti 91,2 (+8,25 %). P95 snímku při chůzi klesl z 16,47–16,73 na 15,93–15,97 ms. Oba průchody Full měly medián modelu 8,04 ms, původní 8,27–8,28 ms. Shora původní hra dosáhla 87,7 a 94,7 FPS, Full v obou případech 98,8. Zisk v jednotlivých dvojicích proto kolísal od 4,29 do 12,56 %.

[Lite](evidence/nr/ab9lite/report.md) dosáhl při chůzi 88,6 FPS oproti 65,7 (+34,98 %), shora 152,1 oproti 85,9 (+77,08 %). P95 snímku při chůzi klesl z 16,40–16,41 na 12,60–12,78 ms. Medián vyhodnocení Lite byl 4,46–4,47 ms. Zisk shora zkresluje kolísání původní verze (76,8 a 94,7 FPS, P95 35,51 a 11,43 ms). Ve dvojici s rychlejším původním průchodem vychází 153,3 proti 94,7 FPS (+61,82 %). Ve všech osmi relacích byla aktivní správná varianta v plném rozlišení. Hra uvolnila feature i NGX a neztratila žádný vzorek časování NR. Fronta řadí testy postupně, další zátěž počítače může výsledky ovlivnit.

## Obraz

[Posuvník s 27 dvojicemi](evidence/nr/models.html) a [výřezy 1 : 1](evidence/nr/details.png) ukazují Újezd ve 14 h. Na každé ze tří kamer dostaly všechny tři modelové varianty identické herní RGB, konstantní hloubku 0,5 a nulové vektory pohybu. Po 30 opakováních se soubory PNG z Full shodovaly s původním výstupem včetně SHA-256. [Rozdíl RGB](evidence/nr/static9b/diff.json) mezi Full a Lite v absolutní hodnotě průměrně činil 4,79 z 255 z ulice, 5,15 ve třetí osobě a 4,11 shora. Lite na výřezech zvyšuje kontrast oken, aut a listí, na omítce je výraznější zrno. Shora zůstávají dobře rozlišitelné koleje, vozidla a přechody. Průměrný rozdíl měří míru změny, sám neurčuje kvalitu.

Volby „Ve hře“ párují vstup s výstupem ze stejného živého snímku včetně skutečné hloubky a pohybu, s odkazem na obraz s HUD. Každý režim běžel zvlášť, takže doprava a historie snímků se mohou lišit. Shoda statických výstupů nedokazuje stejnou stabilitu v pohybu. Oba spouštěče prošly samostatným testem s 480 snímky a vypnutou cestou k pomocnému procesu.

[Test obnovy ve Full](evidence/nr/resize9b.log) ověřil oddělené vykreslení HUD, chůzi, změnu rozlišení na 75 % a zpět, MSAA 4× → 1×, obnovu zařízení okna a návrat na 4×. První běh vypršel při čekání na zavření nastavení. Po úpravě automatizace na návrat přes záložku hry a zavření pauzy celý test prošel se stejnou binárkou.

[Kontrola menu](evidence/nr/controls2.log) prošla na Andělu s vylepšenou grafikou. Při nulové intenzitě byl rozdíl RGB od vstupu 0. Po přepnutí Lite → vypnuto → Lite → Full a změně profilu si [nový proces](evidence/nr/controls2-reload.log) načetl Full s hodnotami 80, 70, 55 a 100 %. [Náhled](evidence/nr/controls2/custom.png). Samostatný vliv nastavení pokožky na detail obličeje nebyl izolovaně změřen. Výkonnostní tabulky výše patří k předchozímu sestavení.
