# DLSS 5 Neural Rendering ve Streets of Prague

**Aktualizace 28. 12. 2026** — [Přímá integrace podepsané DLL 310.9.16, Full a Lite](dlss5-signed-vulkan.md) popisuje novější cestu přes Vulkan NGX na zařízení hry. Níže zůstává původní postup s modelem 310.8 z NeuralScreen 2.6.5 pro reprodukci srovnání.

## Původní integrace s modelem 310.8

Zachovat Vulkan. Na Windows x64 s RTX 5060 Ti 16 GB a ovladačem 621.40 funguje průběžné zpracování hry před HUD na dvou zařízeních Vulkan vytvořených přes wgpu 30.0.2 na stejné fyzické kartě. Experiment používá samostatný proces, systémové NGX a lokální model NeuralScreen 2.6.5. Všechny příkazy zpracování obrazu používají Vulkan. DX12, zachytávání obrazovky, Super Resolution a Frame Generation se tohoto testu neúčastní.

**Omezení pro nasazení** — standardní volání systémového NGX selhalo při vytvoření feature 18. Živá implementace proto předává textury pomocnému procesu. V něm se spouští místní model s neplatným podpisem NVIDIA. Oddělený proces brání načtení DLL do hry, sám o sobě neposkytuje bezpečnostní izolaci. Spouštět pouze ve vlastním důvěryhodném testovacím prostředí. Před vydáním získat podporované rozhraní, podepsaný runtime a ověřit práva k distribuci.

### Spuštění na tomto počítači

Z kořene projektu spustit `.local-rust/nr-target/Play-DLSS-NR.cmd`. Spouštěč respektuje místní frontu, používá banku `.codex-attachments/native-dec23` a vlastní profil `.local-rust/nr-target/profile`. Hra se otevírá v okně 1152 × 720 v kvalitě High se synchronizací obrazu. V souboru `profile/last-run.log` potvrzuje text `DLSS NR Vulkan pre-HUD frame` první zpracovaný snímek. `DLSS NR disabled` znamená návrat k původní scéně. Lokální spouštěč, binární soubory a model nejsou součástí repozitáře.

Při vlastním spuštění připravené nativní hry přidat `--dlss-nr` k obvyklým parametrům. Vynecháním volby se vrátí původní renderer. Pro okamžité porovnání bez použití GPU otevřít místní soubor `docs/evidence/nr/paired.html`.

### Co je hotové

- [x] Ověřit veřejná rozhraní, spustit statický test a reprodukovat výsledek ve sdílené frontě.
- [x] Přidat volitelný modul do místního forku `dlss_wgpu` a oddělit jeho sestavení od sestavení hry.
- [x] Zapojit přepínač `--dlss-nr`, sdílení obrazů, synchronizaci GPU, obnovu při změně rozlišení a návrat k původní scéně při chybě.
- [x] Připojit hloubku světa, pohyb kamery a objektů, detailní animace a následnou kompozici HUD.
- [x] Zachytit oba obrazy ze stejného snímku a porovnat průchod městem se zapnutým a vypnutým NR.
- [ ] Před veřejnou distribucí nahradit testovací přístup oficiálním SDK a runtime.

## Výzkum

- [NVIDIA, 3D-Guided Neural Rendering](https://developer.nvidia.com/blog/whats-new-for-game-developers-dlss-5-with-3d-guided-neural-rendering-nvidia-ace-updates-and-new-rtx-kit-capabilities/) popisuje barvu, pohybové vektory, intenzitu a maskování. NR upravuje materiály a světlo. SR, RR a generování snímků jsou samostatné funkce.
- [Streamline 2.14](https://github.com/NVIDIA-RTX/Streamline/blob/main/changelog.txt) zmiňuje sl.dlss_nr. V [kontrolované verzi veřejných hlaviček NGX](https://github.com/NVIDIA/DLSS/blob/9981c6350dc58c0ce21f024fd65e31e851c31689/include/nvsdk_ngx_defs.h) má číslo 18 stále označení Reserved18. Jména parametrů a rozhraní tohoto pokusu se mohou změnit.
- [Omniverse RTX](https://github.com/NVIDIA-Omniverse/ovrtx/blob/main/docs/sensors/cameras/render_modes/dlss_nr.rst) uvádí experimentální podporu na Blackwell. O použitelnosti konkrétního runtime rozhoduje místní test.
- [dlss_wgpu 6.0.1](https://docs.rs/crate/dlss_wgpu/6.0.1) odpovídá wgpu 30. [Výchozí revize](https://github.com/bevyengine/dlss_wgpu/tree/b35069de8640bfae383e65a46b7d16058b2994d2) nabízí Vulkan SR a RR. Lokální kopie zachovává licence Apache-2.0 a MIT. Nový modul se sestavuje volitelně bez výchozí vazby na statický SDK.
- [OptiScaler, nativní Vulkan](https://github.com/wilsjo2/OptiScaler-DLSSNR-PreSR-Multipass/blob/a8a7a950c9fc1fe553a28bc607149a1178fe1a95/docs/NR-VULKAN.md), [volání modelu](https://github.com/wilsjo2/OptiScaler-DLSSNR-PreSR-Multipass/blob/a8a7a950c9fc1fe553a28bc607149a1178fe1a95/OptiScaler/dlssnr/DlssNrFeature_Vk_Model.cpp) a [rozšíření zařízení](https://github.com/wilsjo2/OptiScaler-DLSSNR-PreSR-Multipass/blob/a8a7a950c9fc1fe553a28bc607149a1178fe1a95/OptiScaler/dlssnr/DlssNr_VkExtensions.h) poskytly referenci pro parametry a formáty. Autoři odlišují nativní Vulkan od předání textury do D3D12 a upozorňují na neověřené chování při hraní.
- [NeuralScreen](https://github.com/perseval-BLR/NeuralScreen/blob/main/TECHNICAL.md) popisuje oddělený proces a požadavek na jeho název. Lokální balík obsahuje model 310.8.0.0. SHA-256 je `DCC0DC2414AEDEC4A8E084647070383BE068554042587180C20C784D4772D36F`. Shoda s místním manifestem neurčuje původ souboru. Authenticode hlásí HashMismatch.

## Co proběhlo na kartě

1. Vulkaninfo potvrdilo VK_NVX_binary_import, VK_NVX_image_view_handle, VK_KHR_push_descriptor a VK_KHR_buffer_device_address. Při vytváření zařízení se aktivuje také bufferDeviceAddress.
2. Systémové _nvngx.dll úspěšně provedlo Init_Ext2 a GetCapabilityParameters. CreateFeature1 přes ovladač vrátilo 0xBAD0000B (UnableToInitializeFeature). Při přímé inicializaci modelu v běžném procesu přišlo 0xBAD00002 (PlatformError).
3. Samostatný testovací proces se jménem nvngx.dll podle dokumentace NeuralScreen dokázal inicializovat přímo nvngx_dlssnr.dll. Vulkan CreateFeature1 i EvaluateFeature vrátily 1 (úspěch). V adresáři NeuralScreen se nic nemění. Jde o lokální experiment s nezdokumentovaným chováním.
4. [Rust](../rust/vendor/dlss_wgpu/src/neural_rendering.rs) spravuje zařízení, přechody textur, příkazy a synchronizaci. [C++](../rust/vendor/dlss_wgpu/src/nr_bridge.cpp) volá NGX. Přetížené metody Set mají v MinGW jiné pořadí než v MSVC. Test proto spoléhá na konkrétní rozložení virtuálních metod Windows x64. Před nasazením nahradit stabilními vazbami SDK. V přímém režimu se ukončí model a uvolní parametry. Úklid systémového jádra dokončí konec procesu, protože druhé Shutdown1 při vývoji havarovalo.
5. [Test](../rust/vendor/dlss_wgpu/nr-probe/src/main.rs) načte RGBA8 PNG a převede hodnoty na RGBA16F v rozsahu 0–1 bez linearizace. Má samostatný výstup RGBA16F, konstantní hloubku 0,5 v R32F a nulové vektory RG16F. Texturu výstupu explicitně inicializuje kvůli sledování prvního čtení ve wgpu. Reset historie proběhne v prvním snímku. Následuje 30 opakování téhož vstupu, vždy se stejnou kamerou. Při uložení do PNG je alfa nastavena na 255.

### Výsledky 1152 × 720

**Kontrolní měření přes společnou frontu** má pro pohled z ulice přednost před původní tabulkou. Tři běhy po 30 měřených vyhodnoceních stejného PNG měly medián / p95 v ms postupně 5,081 / 5,858, 4,525 / 8,093 a 4,754 / 9,996. Všechny výstupy mají stejný SHA-256 jako původní výsledek. Logy jsou v `docs/evidence/nr/queued-eye*.png.log`. Výhradní slot držel během všech tří běhů pomocný proces přes `scripts/game-lock.mjs`, protože sandbox nemohl zapisovat do společné cache. Test DLL běžel uvnitř sandboxu. Časy zahrnují čekání CPU. Nelze z nich určit příčinu dřívějších výkyvů.

Spouštěč nyní po sestavení žádá přes [queued.mjs](../rust/vendor/dlss_wgpu/nr-probe/queued.mjs) o slot `bench` ve společné frontě. Když se nemůže zaregistrovat, test se nespustí. Při běžném spuštění ponechat výchozí sdílený adresář fronty.

Původní běhy níže proběhly mimo frontu a mohly sdílet GPU s dalšími testy.

| Pohled | Medián / p95 v ms, první běh | Medián / p95 v ms, fork | Průměrná absolutní změna RGB z 255 |
|---|---:|---:|---:|
| Smíchov z ulice | 13,114 / 15,086 | 11,027 / 18,654 | 10,166 |
| Smíchov shora | 7,550 / 18,308 | 15,552 / 29,114 | 5,354 |

Každý čas zahrnuje záznam příkazů na CPU, odeslání a čekání na GPU. Nezahrnuje načtení PNG, vytvoření modelu, první vyhodnocení, čtení výsledku ani vykreslení hry. Další kontrolní běh z ulice měl medián 7,263 ms a p95 78,354 ms při bajtově stejném PNG. Rozptyl je velký. Nelze z toho odvozovat FPS ani náklady v 1080p. Rozdíl RGB měří rozsah změny, ne kvalitu. Výsledná PNG se mezi oběma běhy pro každý pohled shodují bajt po bajtu.

Z ulice je změna vidět na omítce, oknech, obloze, autech a zeleni. Změnily se i drobné detaily výlohy a odstín trávy. Shora zůstávají přechody a cyklopruhy čitelné, přínos pro navigaci je malý. Lokální srovnání je v `docs/evidence/nr/compare.html`, protokoly v `eye.png.log` a `top.png.log` vedle něj. Záznamy se neverzují.

## Opakování lokálního testu

Použít PowerShell 7 z kořene projektu. Nastavit NEURALSCREEN_HOME na kořen místní instalace NeuralScreen. Nastavit DLSS_INCLUDE na adresář s hlavičkami NGX z výše uvedené revize a VULKAN_INCLUDE na adresář obsahující vulkan/vulkan.h. Skript potřebuje cestu k existující DLL NeuralScreen a podepsanému _nvngx.dll aktuálního ovladače. Použít pouze lokální testovací prostředí. Výstupní adresář musí existovat a cílové PNG musí být nové.

```powershell
$env:CARGO_HOME = "$PWD/.local-rust/cargo"
$env:RUSTUP_HOME = "$PWD/.local-rust/rustup"
$env:RUSTUP_TOOLCHAIN = "1.100.1-x86_64-pc-windows-gnullvm"
$env:PATH = "$env:CARGO_HOME/bin;$PWD/.local-rust/llvm-mingw-20261117-ucrt-x86_64/bin;$env:PATH"
$env:DLSS_INCLUDE = "$PWD/.local-rust/nr-sdk"
$env:VULKAN_INCLUDE = "C:/Program Files/Epic Games/UE_5.9/Engine/Source/ThirdParty/Vulkan/Include"
$env:CARGO_TARGET_DIR = "$PWD/.local-rust/nr-target"
$driver = (Get-Item C:/Windows/System32/DriverStore/FileRepository/nv*/_nvngx.dll).FullName
# Pokud je instalováno více verzí, vybrat soubor aktivního ovladače.
$model = Join-Path $env:NEURALSCREEN_HOME 'native/nvngx_dlssnr.dll'
./rust/vendor/dlss_wgpu/nr-probe/run.ps1 -Driver $driver -Model $model `
  -InputPng docs/evidence/2026-12-27-walk/verified/smichov-eye.png `
  -OutputPng docs/evidence/nr/repeat.png
```

Jako vstup lze použít i jiný 8bitový RGBA PNG bez animace. Skript kontroluje hash testovaného modelu a sestaví samostatný projekt s vlastním Cargo.lock. Nevkládat DLL do hry, balíčků ani zdrojového stromu.

## Živá integrace pro Windows

Výchozí volba `--gpu-backend auto` ponechává výběr na wgpu. `--dlss-nr` vybere Vulkan a cestu Source. Výslovný požadavek na DX12 v kombinaci s NR vrací chybu při zpracování voleb. Bez přepínače se nevytvářejí prostředky NR. [Příprava zařízení](../rust/crates/sop-render/src/nr_share.rs) kontroluje výrobce a podporu rozšíření. [Hostitel](../rust/crates/sop-native/src/native_nr.rs) spouští samostatný proces, který volí stejnou fyzickou kartu podle Vulkan UUID. Při startu modelu hra zobrazuje původní scénu. Po úspěšné inicializaci aktivuje NR bez restartu.

### Pořadí práce na GPU

1. [Renderer](../rust/crates/sop-render/src/source_scene.rs) dokončí svět včetně barevných úprav do RGBA8 ve skutečném rozlišení světa. Při 100% měřítku vytvoří mezitexturu navíc. Vstupy modelu neobsahují text HUD, minimapu ani dialogy. Značky vykreslené jako geometrie ve světě, například písmeno M u metra a kroužek na zemi, zůstávají součástí scény.
2. [Shader](../rust/shaders/dlss_nr_motion.wgsl) vybere nejbližší vzorek uložené Depth32Float, a to i při MSAA. Hloubka má běžný rozsah 0–1, blízká rovina je 0. Pohyb míří z aktuálního pixelu do předchozího snímku, kladné Y dolů. Souřadnice jsou v pixelech světa, měřítka NGX mají hodnotu 1. Kamera nemá subpixelový jitter. U oblohy se uplatní pouze rotace kamery.
3. [Pohyb objektů](../rust/crates/sop-render/src/dlss_nr/motion.rs) využívá poslední odeslané transformace aut včetně řízeného vozidla, autobusů, jednotlivých článků tramvají, nákladních aut, zásahových vozidel, kol, lodí, lanovky, vrtulníků a postav. Párování používá skupinu, identitu a číslo části. Test hloubky v místních mezích objektu omezuje přenos na popředí a pozadí. V jednom snímku se uplatní až 2 048 pohybujících se objemů. Při výpadku identity, velkém skoku nebo překročení limitu se použije pohyb kamery.
4. [Detailní postavy](../rust/crates/sop-render/src/dlss_nr/skin.rs) využívají stávající geometrii hráče a jednotlivých modelů chodců. [Shader](../rust/shaders/dlss_nr_skin.wgsl) u nejvýše 32 postav přepočte vrcholy ze současných a minulých matic kostí včetně korekce kvantovaných vah. Změnu modelu, střih a nepřítomnost v předchozím snímku vynechá. Pohyb zakryté části testuje vůči nejbližší hloubce. U vzdálenějších postav se počítá jen pohyb těla. Samostatnou rotaci kol, průhlednost a odrazy odhad pohybu nepokrývá přesně.
5. [Vulkan](../rust/crates/sop-render/src/nr_share.rs) sdílí čtyři vyhrazené alokace OPAQUE_WIN32. Vstupní a výstupní RGBA16F jsou oddělené. R32F a RG16F uchovávají hloubku a pohyb. Pomocný proces čte a zapisuje přímo sdílené obrazy. Dva binární semafory Vulkan a bariéry EXTERNAL předávají vlastnictví oběma směry. Každý snímek dostává potvrzení o odeslání příkazů přes rouru. Na cestě za běhu nejsou žádné synchronní kopie do RAM ani CPU čekání na dokončení obou GPU front.
6. [Session](../rust/crates/sop-render/src/dlss_nr.rs) čeká na potvrzení zařazení výsledku, teprve poté zapojí návratový semafor. Převod zpět do RGBA8, převzorkování pro displej a vykreslení HUD proběhnou ve stejném snímku. Chyba inicializace nebo komunikace ponechá původní barvu a deaktivuje NR pro daný renderer. Při střihu, teleportu nebo změně cíle se historie resetuje. Nové rozlišení vyžaduje nový proces. První start začne ihned, při změnách se čeká na ustálení rozměrů po dobu 450 ms. Změna počtu vzorků při stejných rozměrech vymění vazbu hloubky a zahodí předchozí pózu. Při překročení limitu se zpracování pozastaví do návratu k podporované velikosti.
7. Rozpočet účtuje 24 B/pixel za sdílené obrazy, 8 B/pixel za samostatnou hloubku a pohyb, 295 056 B za transformace a 344 064 B za dvojice póz. RGBA8 při 1:1 přidává 4 B/pixel, při škálování je v původní ceně. Počítá se i vyhrazená kapacita CPU historie. Interní alokace ovladače a modelu v pomocném procesu do rozpočtu prostředků hry nevstupují.

### Sestavení a kontrola

Po nastavení prostředí a cest jako u statického testu vytvořit nový soukromý adresář. [Skript](../rust/vendor/dlss_wgpu/nr-probe/prepare-live.ps1) sestaví lokální fork v režimu release. Zkontroluje hash modelu a podpis systémového ovladače. Worker při spuštění znovu porovná oba soubory s očekávanými otisky. Při aktualizaci ovladače sestavit nový adresář. Vstupy modelu mají nejvýše 4 096 pixelů na každé ose. Větší rozlišení ponechá původní scénu. Kontrola konzistence lokálních souborů neověřuje důvěryhodnost modifikované knihovny.

```powershell
./rust/vendor/dlss_wgpu/nr-probe/prepare-live.ps1 -Driver $driver -Model $model -Destination .local-rust/nr-target/nr-live
```

Skript nastaví `SOP_NR_HOME` pro aktuální PowerShell. Při dalším spuštění použít absolutní cestu k tomuto adresáři, případně ponechat `nr-live` vedle spustitelného souboru hry. Lokální spouštěč `.local-rust/nr-target/Play-DLSS-NR.cmd` používá vlastní profil a sdílenou frontu hry. Pro sestavení na jiném počítači použít standardní herní sestavení z kořene projektu v samostatném terminálu bez `CARGO_TARGET_DIR` pomocného procesu. Výslednou binárku lze umístit i vedle adresáře `nr-live`.

```powershell
node scripts/rust-worktree.mjs cargo build --release --locked -p sop-native --bin sop-native
```

Následující příklady používají lokální kopii binárky. Pracovní profil a cestu k datům upravit podle instalace.

```powershell
$game = '.local-rust/nr-target/sop-nr.exe'
$map = '.codex-attachments/native-dec23'
node scripts/rust-look.mjs --bin $game --map $map --size 1152x720 --out docs/evidence/nr/repeat-live --spots andel@14 --views eye,third,overhead --quality high --life --dlss-nr --nr-pair
node scripts/rust-compare.mjs --baseline $game --candidate $game --dlss-nr --mode thorough --spot andel --map $map --size 1152x720 --quality high
node scripts/rust-compare.mjs --baseline $game --candidate $game --dlss-nr --mode thorough --spot andel --map $map --size 1920x1080 --views eye,overhead --quality high --out docs/evidence/nr/repeat-full-hd
node scripts/rust-nr-check.mjs --bin $game --map $map --out docs/evidence/nr/repeat-resize
node scripts/rust-nr-check.mjs --bin $game --map $map --out docs/evidence/nr/repeat-missing --missing
```

Všechny tyto příkazy používají výhradní slot `bench`. Při ověřování v omezeném prostředí držel slot pomocný proces přes `scripts/game-lock.mjs`, hra i model běžely v sandboxu. `--nr-pair` je pouze pro diagnostické snímky. Vypíše dvojici `.nr-input.png` a `.nr-output.png` ve stejném rozlišení světa vedle konečného snímku s HUD. JSON obsahuje rozsah hloubky, počet pixelů s pohybem přes 0,05 pixelu a rozdíl RGB. Příkaz k zachycení scénu znovu vykreslí se stejnou kamerou. Nulový pohyb je u takto zastavené scény správný. Pole `previous_motion` ukazuje předchozí vyhodnocení, pokud historie zůstala platná. `shared_lighting.dlss_nr` uvádí také stav procesu, počty snímků, resetů a pohybujících se objektů. Běžné hraní tento přenos do RAM neprovádí. `rust-compare` používá stejnou binárku a stejný backend pro oba průchody. První běží bez NR, kandidát s NR. `--mode thorough` střídá pořadí ABBA. Volba `SOP_NR_TIMINGS=1` zapíná časové značky ve workeru a srovnávací skript ji nastaví automaticky.

### Ověření

V synchronním prototypu s konstantní hloubkou a nulovým pohybem prošlo 154 vyhodnocení při 1152 × 720 a 658 při 864 × 540 s HUD 1152 × 720. Původní porovnání `docs/evidence/nr/live.html` pochází ze dvou samostatných běhů. Počty snímků při skriptovaných kontrolách nejsou měřením FPS.

Samostatná kontrola nového přenosu stejným vstupním snímkem ve frontě ověřila shodu PNG s dodatečnou synchronizací CPU i bez ní po 5, 31 a 60 snímcích. Běh 60 snímků na GPU trval 269 ms, se synchronizací každého kroku 358 ms. Tento test přenosu používal pevnou hloubku a neobsahoval vykreslení hry. Záznamy jsou v `docs/evidence/nr/mailbox-*.log`.

První hra s novými vstupy zvládla pohled z ulice, třetí osoby i shora při 4× MSAA. Při prvním spuštění se projevilo přetečení zásobníku v asynchronní přípravě rendereru. Oprava používá jedinou inicializaci zařízení a alokuje stav NR na haldě.

### Porovnání snímků

Lokální soubor `docs/evidence/nr/paired.html` nabízí devět srovnání. Přetažením čáry se porovnává přesný vstup a výstup v témže snímku. Volba „Porovnat HUD“ ukáže, co přidala hra po NR. Ve složkách `pairs6`, `hd6` a `rain6` jsou původní PNG a JSON. Tyto důkazy stejně jako binárky zůstávají mimo git.

| Scéna při High a 4× MSAA | Rozlišení světa | Změna RGB z ulice | Ve třetí osobě | Shora | Samotné NR na GPU, medián / p95 |
|---|---:|---:|---:|---:|---:|
| Anděl za dne | 1152 × 720 | 8,80 | 9,78 | 6,59 | 4,35 / 4,94 ms |
| Újezd za dne | 1920 × 1080 | 8,04 | 8,33 | 5,54 | 8,37 / 9,75 ms |
| Újezd v dešti ve 22 h | 1152 × 720 | 8,09 | 7,39 | 5,06 | 4,35 / 4,80 ms |

Rozdíl je průměr absolutních změn tří barevných kanálů na škále 0–255. Výpočty nad PNG nezávisle potvrdily údaje z rendereru. Časy pocházejí z 94, 59 a 62 vyhodnocení po prvním studeném průchodu. Zahrnují všechny tři kamery, nejde o délku herního snímku. Na Újezdě se změnilo zastínění oken, fasád a vzdálených stromů, v dešti zeslábla modrá záře oblohy a zůstaly viditelné odrazy. Na Andělu zůstávají koleje, křižovatka a vozidla shora dobře rozlišitelné. U části malých nápisů ve světě obraz ztrácí ostrost.

### Kontroly pohybu a synchronizace

- Ve frontě na skutečném zařízení Vulkan se test `vulkan_depth_and_motion_pixels` shodl pro jeden i čtyři vzorky. Na ploše 128 × 128 s hloubkou 0,9900165 měla změna o jeden metr odpovídat 6,4 pixelu. V RG16F vyšlo pro auto −6,3984 px vodorovně, pro kameru +6,3984 px a pro pohyb kloubu −6,3984 px svisle. Druhá postava za viditelným povrchem měření nezměnila.
- Tentýž test simuloval ztrátu pomocného procesu po odeslání vstupů na GPU, ještě před potvrzením výstupu. Renderer nepřidal čekání na návratový semafor. Po dalším snímku souhlasilo všech 16 384 původních pixelů včetně alfy, stav hlásil jediný pokus o spuštění a vypnuté NR. Záznam je v `docs/evidence/nr/resize7.log`.
- Průchod Andělem v `pairs6` zahrnoval až 348 pohybujících se objemů a 24 detailních postav v jednom snímku. U pohledu shora mělo v předchozím snímku 2 914 pixelů pohyb nad 0,05 px. Při opakovaném vykreslení stejné pózy byl pohyb nulový.
- V poslední kontrole `resize7` při chůzi z první osoby zaznamenala předchozí textura pohybu 758 506 pixelů se změnou přes 0,05 px. Největší vektor měl délku 20,80 px. Při skrytém rozhraní se výstup před HUD a uložený herní obraz shodly v RGB na všech 829 440 pixelech. Se zapnutým HUD se změnilo 152 752 pixelů mimo kontrolní oblast uprostřed scény, uvnitř se nezměnil žádný.
- V nabídce hry proběhl přechod 1152 × 720 → 864 × 540 → 1152 × 720. Obrazovka a HUD zůstaly v 1152 × 720. Šest kliknutí vyvolalo jen dvě nové inicializace modelu, v předchozí verzi jich bylo šest. Při změně 4× MSAA → 1 vzorek se vyměnila hloubka a resetovala historie bez restartu procesu. Testovací příkaz `gpu_destroy` vyvolal obnovu zařízení daného okna. Nový renderer znovu aktivoval NR s jedním vzorkem, zachoval stav fyziky a následně zvládl návrat na 4× MSAA. Rozpočet textur při kontrolách souhlasil. V protokolu `docs/evidence/nr/resize7/run.log` jsou čtyři úspěšná vytvoření, čtyři uvolnění a čtyři ukončení modelu.
- Jednotkové testy ověřují také párování při změně pořadí, dva články tramvaje, oddělené skupiny se stejným ID, střih kamery, ořez poblíž kamery, rozpočet, obě verze shaderů a protokol pomocného procesu. GPU test je označený `ignored`, aby ho běžný běh testů nespustil mimo výhradní slot. Vytvořit jej lze pomocí `node scripts/rust-worktree.mjs cargo test --release --locked -p sop-render --lib dlss_nr`. Cestu k vypsanému testovacímu souboru lze předat přes `--render-tests <TEST_EXE>` skriptu `rust-nr-check.mjs`, který jej spustí pod společným zámkem.

### Spuštění a návrat k původnímu obrazu

- Při nastavení `SOP_NR_HOME` na neexistující adresář hra jednou nahlásila nedostupný model. Poté vykreslila scénu s HUD z ulice i shora a normálně skončila. Kombinace `--dlss-nr --gpu-backend dx12` se odmítla před otevřením okna. Viz `docs/evidence/nr/missing7/run.log` a `cli-dx12.log`.
- Kontrola lokálního spouštěče s `SOP_NR_LAUNCH_SMOKE=1` použila samostatný testovací profil, vypnutý zvuk, přeskočení úvodní nabídky a limit 480 snímků. Záznam `docs/evidence/nr/launcher7.log` potvrzuje Vulkan, aktivní model, vykreslování pohybu, uvolnění NGX a ukončení hry s kódem 0. Od spuštění pomocného procesu k prvnímu zpracovanému snímku uplynulo 2,73 s. Během načítání se objevil delší interval 265 ms ještě před prvním výsledkem NR. Rychlost chůze měří až samostatný test níže.
- Kontroly samostatného forku, tří testů pomocného procesu, osmi CPU testů rendereru pro NR a 28 testů porovnávacího skriptu prošly. Webová hra prošla příkazem `cargo check --release --locked -p sop-web --target wasm32-unknown-unknown` po doplnění chybějícího přenosu `texting` ze sdílené pózy chodce. Kód pro Vulkan NR se do WebAssembly nesestavuje.

### Výkon za chůze

Anděl ve 14 h, jasno, provoz a chodci, High, 4× MSAA, Vulkan, prezentace Immediate. Čtyři samostatné procesy v pořadí A–B–B–A držely jeden výhradní slot. V obou rolích byla tatáž binárka `next6-nr.exe`, SHA-256 `61c4e10162713a287b0f6a403ac1cc43d8bc948cf19a24c1eb61f10a7c51b1a4`. Lišil se přepínač NR a jeho diagnostika. Dvojice prošly kontrolou trasy i počtu zaparkovaných vozidel. Každý průchod z ulice obsahoval 19 detailních fasád. Časy startu nejsou v měřených úsecích. První start byl pomalejší, celkem 39,53 s do běžícího světa proti 13,12–13,17 s u dalších tří startů.

| Pohled při 1152 × 720 | FPS bez NR v A1 / A2 | FPS s NR v B1 / B2 | Celková rychlost bez → s NR | Změna | Změna p95 snímku v obou dvojicích |
|---|---:|---:|---:|---:|---:|
| Z ulice | 138,2 / 146,9 | 110,3 / 110,7 | 142,6 → 110,5 FPS | −22,51 % | +1,10 / +1,52 ms |
| Shora | 241,9 / 261,3 | 179,2 / 179,6 | 251,6 → 179,4 FPS | −28,68 % | +1,28 / +1,45 ms |

Celková rychlost je součet snímků dělený součtem dob chůze pro stejnou kameru a režim. S NR šlo o 4 863 snímků za 44,02 s z ulice a 6 748 za 37,61 s shora. Ani jeden úsek nevykázal držený snímek. Časové značky na GPU pomocného procesu pokryly 7 772 a 7 848 vyhodnocení po prvním snímku, včetně změn kamery mimo měřenou chůzi. Medián vyšel 3,786 a 3,785 ms, p95 pak 4,494 a 4,472 ms. Ani jeden vzorek se nezahodil. Čas modelu se s ostatní prací může překrývat, proto ho nelze jednoduše přičíst k době herního snímku.

Výsledek platí pro tuto kartu a verzi hry v době měření. Současné změny hry v jiných relacích během porovnání neovlivní již uloženou testovací binárku. Fronta odděluje další herní testy, nevylučuje veškerou zátěž systému. Podrobnosti jsou v `docs/evidence/nr/ab6/report.md` a `results.json`. Pozdější úprava čekání na ustálení rozměrů se týká výměny cíle.

### Průchod ve Full HD

Druhé měření na Andělu použilo stejnou trasu, kamery a nastavení. Na obou stranách byla finální binárka `next7-nr.exe`, shodná s `sop-nr.exe`, SHA-256 `c7936e56202cce534a1f46ceab53128f95775b49f27b5843cdeb6cc5fb85d2b3`. Všech osm záznamů kamer potvrdilo skutečné rozlišení světa 1920 × 1080. Oba průchody s NR zpracovávaly celý tento rozměr. Při změnách kamer se počet instancí modelu nezměnil. Výhradní místo ve frontě se drželo od prvního do posledního procesu.

| Pohled při 1920 × 1080 | FPS bez NR v A1 / A2 | FPS s NR v B1 / B2 | Celková rychlost bez → s NR | Změna | Změna p95 snímku v obou dvojicích |
|---|---:|---:|---:|---:|---:|
| Z ulice | 113,7 / 122,9 | 64,6 / 64,6 | 118,3 → 64,6 FPS | −45,38 % | +5,08 / +6,31 ms |
| Shora | 229,6 / 263,6 | 93,5 / 93,5 | 246,6 → 93,5 FPS | −62,10 % | +2,60 / +3,22 ms |

S NR se změřilo 2 787 snímků za 43,13 s z ulice a 3 541 za 37,89 s shora. Bez NR to bylo 5 184 za 43,82 s a 9 278 za 37,62 s. Kontrola trasy a populace prošla v obou pořadích. V žádném měřeném úseku hra nedržela starý snímek. Měřené p95 celého snímku s NR z ulice dosáhlo 16,63 a 16,66 ms. Na hranici 60 FPS tedy zbývá jen malá rezerva. Při požadavku na stabilních 60 FPS začít s nižším rozlišením světa a ponechat plné rozlišení HUD.

Samotný model měl ve dvou relacích medián 8,338 a 8,342 ms na GPU. Hodnoty p95 byly 9,273 a 9,210 ms. Zachytilo se všech 4 228 a 4 246 vyhodnocení po prvním snímku včetně změn kamer. Oba běhy skončily úspěšným uvolněním a ukončením modelu. První start hry do běžícího světa trval 33,12 s, další 13,23, 13,19 a 14,54 s. Podklady jsou v `docs/evidence/nr/ab7hd/report.md` a `results.json`.

### Před případným vydáním

Získat podporované rozhraní NVIDIA pro NR, podepsaný model a podmínky distribuce. Zopakovat testy s oficiálním runtime, včetně obnovy zařízení a atypických rozlišení. Ověřit jemné deformace v pohybu, zakrytí účastníků provozu a odrazy ve skle. Zachovat výchozí stav vypnuto a web i ostatní backendy bez závislosti na NGX.
