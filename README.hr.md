# NetMon Widget

> [English](README.md) | [Русский](README.ru.md) | **Hrvatski**

Lagan desktop widget za nadzor mreže na sustavu Windows, nadahnut klasičnim **Network Monitor Gadgetom** (Windows 7) autora Sama Tuckera. Izrađen u Rustu pomoću `eframe` / `egui` i nativnog Win32 API-ja (ikona u sustavnoj traci, skočne obavijesti, plutajući opis, nativni tamni/svijetli kontekstni izbornik).

![Pregled sučelja — teme, plutajući opis i kontekstni izbornik](docs/screenshots/widget-overview-hr.png)

## Mogućnosti

- **8 vrsta senzora:**
  - `ping` — nativni ICMP Echo putem Win32 `IcmpSendEcho` (bez pokretanja vanjskih procesa); opcionalni `ping_count` (2–10) šalje kratku seriju i prikazuje gubitak paketa u opisu, svaki gubitak označava čvor žutim upozorenjem
  - `tcp` — provjera TCP povezivanja na port (zadani port `80`); uz `expect_text` čeka i pozdrav koji servis prvi šalje (SSH, SMTP, FTP, ...) i traži u njemu taj tekst
  - `udp` — šalje `payload_hex` (zadano prazan datagram) na `host:port` i uspijeva ako stigne bilo kakav UDP datagram prije `timeout_ms`. **Važno:** tihi UDP servisi (poput WireGuard / AmneziaWG ili Hysteria2 s obfuskacijom) ne odgovaraju na neautentificirane pakete i **ne mogu** se provjeravati na ovaj način; `udp` je namijenjen samo servisima koji vraćaju odgovor (DNS, QUIC pregovaranje verzije, poslužitelji igara itd.).
  - `http` / `https` — HTTP/HTTPS GET (očekuje `2xx`/`3xx`, zadani portovi `80`/`443`; opcionalna provjera `expect_status`, `expect_text`, `detail_prefix` za prikaz prvog odgovarajućeg retka pogreške do 160 znakova te `cert_warn_days` za upozorenje kada TLS certifikat istječe za manje od `N` dana)
  - `dns` — izravan UDP DNS upit prema DNS poslužitelju ili razrješavanje domene (zadani port `53`), uz opcionalni `expect_ip` (IPv4/IPv6 adrese odvojene zarezom)
  - `minecraft` — status Minecraft Java poslužitelja (Server List Ping): igrači online/ukupno, do 5 imena i verzija u opisu; bez porta koristi se SRV zapis `_minecraft._tcp`, inače `25565`
  - `bedrock` — status Minecraft Bedrock poslužitelja putem NetherNet LAN discoveryja, protokola na koji namjenski poslužitelji odgovaraju od verzije 1.26.70 (UDP `7551`, radi i izravno preko usmjerivača; potreban `enable-lan-visibility=true` u `server.properties`): igrači, verzija i ime svijeta u opisu
- **Nekritični čvorovi (`optional`):**
  - Koristite vrste `*_optional` (`ping_optional`, `tcp_optional`, `udp_optional`, `http_optional`, `https_optional`, `dns_optional`, `minecraft_optional`, `bedrock_optional`) ili `optional = true`.
  - Kada nisu dostupni, prikazuju **žuti minus** umjesto crvenog križića i **ne označavaju** ikonu u trayu kao grešku (idealno za pisače, prijenosna računala itd.).
- **Otpornost na kratke prekide i upozorenje na kašnjenje:**
  - `fail_threshold` — broj uzastopnih neuspjeha prije označavanja čvora nedostupnim i slanja obavijesti.
  - `warn_ms` — prag kašnjenja (ms) iznad kojeg se uspješna provjera označava žutim upozorenjem.
  - `auto_warn = true` — čvorovi bez `warn_ms` dobivaju prag sami: 3× medijan kašnjenja u zadnjih 60 provjera, barem +20 ms (nakon 20 odgovora); `warn_ms = 0` isključuje upozorenje.
  - Opcionalni kompaktni prikaz kašnjenja (`ms`) izravno u popisu čvorova.
- **Teme boja:** 13 ugrađenih tema — prema sustavu (prati svijetlu/tamnu temu Windowsa), klasična tamna/svijetla, teme u stilu VS Codea: Dark Modern, Light Modern, Dark+, Light+, Monokai, Solarized Dark/Light, Tomorrow Night Blue, High Contrast te Nord — plus vlastite teme iz mape `themes/` (izvorni TOML ili bilo koja base16/base24 shema). Pogledajte [Teme boja](#teme-boja).
  - Dosljedno se primjenjuju na glavni widget, prozore postavki i uređivanja (uključujući naslovnu traku), plutajući opis i nativni owner-drawn kontekstni izbornik.
  - Boje teksta s kontrastom ispod WCAG AA automatski se korigiraju, pa i palete niskog kontrasta ostaju čitljive.
- **Plutajući opis i povijest dostupnosti:**
  - Prikazuje se u zasebnom Win32 prozoru pa ga uska širina widgeta nikad ne odsijeca.
  - Prikazuje cilj, trenutno stanje, kašnjenje (ms), vrijeme provjere te postotak dostupnosti za **Sesiju**, **Dan**, **Tjedan** i **Mjesec** (sprema se u `netmon_history.dat`).
  - Navodi koliko dugo stanje traje: „Nedostupan • od 03:12 (2 h 15 min)”, od prve neuspjele provjere ispada ili od oporavka.
  - Mali stupčasti grafikon zadnjih 60 rezultata: visina stupca je kašnjenje, žuto od `warn_ms` naviše, crveni stupac pune visine je neuspjela provjera; ispod su minimum, medijan i maksimum kašnjenja. Čuva se samo u memoriji.
- **Dnevnik događaja (`netmon_events.log`):**
  - Svaka promjena stanja zapisuje se kao redak uz konfiguraciju: `2026-12-13 03:12:05  DOWN   NAS (192.168.4.10, ping) — Timeout`, zatim `UP … — 4 ms, down 2 h 15 min`. Bilježe se i gubitak mreže, spavanje i buđenje. Bilježe se svi čvorovi, s `notify` ili bez.
  - Izbornik u trayu → **Otvori dnevnik događaja**. Nakon 1 MB datoteka se premješta u `netmon_events.log.1`.
- **Skočne obavijesti i način "Ne uznemiravaj":**
  - Zadano isključeno (`notify = false`). Kad je uključeno, šalje Windows obavijesti u trayu pri padu i oporavku čvora.
  - Obavijesti koje stignu unutar 3 sekunde spajaju se u jednu po smjeru: „Nedostupnih čvorova: 3” s popisom NAS, Proxmox, Pi-hole.
  - Ako samo računalo izgubi mrežu (isključen Wi-Fi, izvučen kabel: nijedan aktivan adapter nema pristupnik), padovi čvorova se ne bilježe i stiže jedna obavijest „Nema mreže”. Kad se veza vrati, stiže „Mreža je ponovno dostupna” i još 30 sekundi padovi se zanemaruju dok se DHCP, DNS i tuneli ne podignu. Opis ikone u trayu za to vrijeme glasi „Nema mreže”.
- **Ovisnosti čvorova (`depends_on`):**
  - Navedite čvor preko kojeg je ovaj dostupan (usmjernik, VPN pristupnik, WAN): `depends_on = "Router"`, ili ga odaberite u prozoru za uređivanje čvora. Rade i lanci: NAS → preklopnik → usmjernik.
  - Dok je taj čvor nedostupan, ovisni čvorovi prikazuju sivi križić, ne prebacuju ikonu u trayu u stanje pada i ne šalju vlastite obavijesti: stiže jedna obavijest „Router nedostupan” s brojem ovisnih čvorova. Opis alata navodi pravi uzrok.
  - Obavijest o padu ovisnog čvora čeka sljedeći rezultat roditelja, pa redoslijed završetka provjera nije važan. Roditelju zadajte interval koji nije dulji od intervala ovisnih čvorova, inače takva obavijest može kasniti do jednog intervala roditelja.
  - Ako je obavijest o padu potisnuta, ne stiže ni obavijest o oporavku tog čvora. Čvor koji ostane nedostupan nakon oporavka roditelja javlja se tada.
  - Veza ide po imenu čvora; preimenovanje u prozoru za uređivanje ažurira veze na njega.
  - Brzo utišavanje obavijesti na **15 min**, **1 sat** ili **do isključivanja**, kao i **Pauza provjera**.
- **Brzo uređivanje i dijagnostika:**
  - Dvoklik na bilo koji čvor otvara uređivanje.
  - Kontekstni izbornik: **Uredi**, **Kloniraj...**, **Kopiraj adresu**, **Otvori u pregledniku**, **Dijagnostika (`ping -t` / `tracert`)**, **Dodaj čvor / grupu**, **Osvježi sada**, **Opći interval provjere**, **Uvijek na vrhu**.
  - **Ne provjeravaj host** (desni klik na čvor): pauza na 1 / 4 / 12 sati ili do nastavka — za računala ugašena preko noći. Čvor na pauzi prikazan je prigušeno s ikonom pauze i ne broji se ni kao dostupan ni kao pao; pauza preživljava ponovno pokretanje.
  - Sklopive grupe (`collapsed`) klikom na zaglavlje grupe sa sažetim indikatorom stanja.
  - Povlačenje i ispuštanje (drag-and-drop) za promjenu redoslijeda čvorova i grupa u stvarnom vremenu.
  - Izbornik ikone u trayu, gumbi **Minimiziraj u tray** (`—`) / **Zatvori** (`×`) i opcija **Sakrij s programske trake**.
- **Prilagodljivi intervali i prijenosnost:**
  - Vlastiti `interval_sec` po čvoru.
  - Unaprijed definirane veličine (`XS`/`S`/`M`/`L`/`XL`), slobodna promjena veličine mišem s bilo kojeg ruba ili kuta i klizač prozirnosti pozadine.
  - **Izblijedi kad je sve OK** (`fade_when_ok`, zadano isključeno): cijeli widget, zajedno s rubom i sjenom prozora, postaje gotovo nevidljiv (`faded_opacity`, 0.05–0.6), npr. da ne smeta pri gledanju filma. Vraća se kad je kritični čvor nedostupan, nema mreže, provjere su pauzirane ili je pokazivač iznad njega.
  - Praćenje položaja po monitoru s magnetskim lijepljenjem uz rubove zaslona i automatskim vraćanjem nakon ponovnog spajanja monitora. Položaj se pamti relativno prema svom monitoru pa preživljava promjenu rasporeda zaslona (npr. glavni monitor ugašen pri pokretanju).
  - **Pozadinsko automatsko ažuriranje (tjedno):** provjerava GitHub Releases, preuzima `netmon_widget.exe` u pozadini i primjenjuje ga pri ponovnom pokretanju.
  - **Višejezično sučelje:** hrvatski (`Hrvatski`), engleski (`English`) i ruski (`Русский`).
  - **Pokretanje sa sustavom Windows** (`HKCU\...\Run` vezan uz putanju izvršne datoteke), što omogućuje pokretanje više neovisnih instanci iz zasebnih mapa.
  - Automatsko ponovno učitavanje `netmon_widget.toml` pri vanjskom uređivanju te uvoz/izvoz `Network.csv` (uključujući kodiranje Windows-1251).

![Dijalozi postavki i uređivanja čvora](docs/screenshots/widget-dialogs-hr.png)

## Početak rada

### Opcija 1: Gotova binarna datoteka

1. Preuzmite `netmon_widget.exe` sa stranice [Releases](https://github.com/pnr36p/netmon_widget/releases).
2. Smjestite `netmon_widget.exe` u zasebnu mapu i pokrenite ga.
   - Pri prvom pokretanju automatski stvara početni `netmon_widget.toml` (ili učitava `netmon_widget.example.toml` / `Network.csv` ako se nalaze uz izvršnu datoteku).

### Opcija 2: Izgradnja iz izvornog koda

Zahtijeva Rust `1.85+` na sustavu Windows:

```powershell
git clone https://github.com/pnr36p/netmon_widget.git
cd netmon_widget
Copy-Item netmon_widget.example.toml netmon_widget.toml
cargo build --release
```

Izvršna datoteka nalazit će se na `target\release\netmon_widget.exe`.

Pokretanje jediničnih testova:

```powershell
cargo test
```

## Konfiguracija (`netmon_widget.toml`)

Konfiguracija se pohranjuje **uz `.exe`** i automatski se ponovno učitava pri promjenama. Pogledajte [`netmon_widget.example.toml`](netmon_widget.example.toml) za čisti početni predložak:

```toml
interval_sec = 5
opacity = 0.88
fade_when_ok = true  # neobvezno: izblijedi dok nema grešaka (faded_opacity = 0.12)
always_on_top = true
auto_warn = true     # neobvezno: čvorovi bez warn_ms upozoravaju na 3× svog medijana (barem +20 ms)
language = "hr"      # "ru" | "en" | "hr"
theme = "system"     # "system" | "dark" | "light"
                     # "dark-modern" | "light-modern" | "dark-plus" | "light-plus" | "monokai" | "solarized-dark" | "solarized-light" | "tomorrow-night-blue" | "high-contrast" | "nord"
                     # ili naziv datoteke vlastite teme iz themes/, npr. "gruvbox-dark"
size = "xs"          # "xs" | "s" | "m" | "l" | "xl"

[[sections]]
name = "Lokalna mreža"

[[sections.checks]]
name = "Usmjerivač"
host = "192.168.1.1"
type = "ping"
timeout_ms = 1500
notify = true        # neobvezno: skočne obavijesti pri promjeni stanja (zadano false)

[[sections.checks]]
name = "Mrežni pisač"
host = "192.168.1.50"
type = "ping_optional"

[[sections]]
name = "Internet"

[[sections.checks]]
name = "DNS Cloudflare"
host = "1.1.1.1"
type = "dns"         # zadani port: 53

[[sections.checks]]
name = "GitHub HTTPS"
host = "github.com"
type = "https"       # zadani port: 443
interval_sec = 15    # neobvezno: vlastiti interval provjere (sek)
cert_warn_days = 14  # neobvezno: žuto upozorenje ako TLS certifikat istječe za < 14 dana
```

> **Napomena o privatnosti:** `netmon_widget.toml`, `Network.csv` i `netmon_history.dat` isključeni su putem [`.gitignore`](.gitignore) kako osobni hostovi i IP adrese nikad ne bi bili poslani u repozitorij.

## Teme boja

![Ugrađene teme boja](docs/screenshots/themes-gallery.png)

Temu odaberite u **Postavke → Tema** ili parametrom `theme` u `netmon_widget.toml`:

| `theme` | Tema |
|---|---|
| `system` | Klasična tamna ili svijetla, prema Windowsu |
| `dark` / `light` | Klasična tamna / svijetla (izgled Windows 7 gadgeta) |
| `dark-modern` / `light-modern` | Dark Modern / Light Modern (zadane u VS Codeu) |
| `dark-plus` / `light-plus` | Dark+ / Light+ |
| `monokai` | Monokai |
| `solarized-dark` / `solarized-light` | Solarized Dark / Solarized Light |
| `tomorrow-night-blue` | Tomorrow Night Blue |
| `high-contrast` | High Contrast |
| `nord` | Nord |

### Vlastite teme

Datoteke tema stavite u mapu `themes/` pokraj `netmon_widget.toml` (gumb **Postavke → Otvori mapu s temama** stvara je i otvara). Pojavit će se na popisu **Postavke → Tema** ispod ugrađenih. ID teme je naziv datoteke bez nastavka: `themes/gruvbox-dark.yaml` → `theme = "gruvbox-dark"`. Mapa se ponovno čita pri pokretanju, pri otvaranju postavki i pri automatskom ponovnom učitavanju `netmon_widget.toml`. Greške u datotekama (nepoznat ključ, neispravna boja, nedostaje osnovna boja) prikazuju se u postavkama ispod odabira teme. U `themes/` se nalaze dva primjera: `gruvbox-dark.yaml` i `nord-aurora.toml`.

**base16 / base24 sheme.** U `themes/` stavite bilo koju `.yaml` shemu iz [tinted-theming/schemes](https://github.com/tinted-theming/schemes): stotine gotovih paleta, uključujući Nord, Dracula, Gruvbox, Catppuccin, Tokyo Night i One Dark. Podržani su i trenutni (`palette:`) i stari ravni (`scheme:` / `base00:`) format. Preslikavanje: `base00` pozadina, `base01` skočni prozori i kontrole, `base02` odabir, `base03` obrubi, `base04` sporedni tekst, `base05` tekst, `base06` naslovi, `base0D` naglasak i zaglavlja sekcija, `base0B` / `base0A` / `base08` — dostupan / upozorenje / nedostupan.

**Izvorni TOML format.** Polazi od ugrađene teme i nadjačava bilo koji podskup boja:

```toml
# themes/nord-aurora.toml
name = "Nord Aurora"   # naziv u postavkama; zadano je naziv datoteke
extends = "nord"       # bilo koja ugrađena osim system/dark/light; zadano dark-modern
# dark = true          # false = svijetle naslovne trake i kontrole (osnova light-modern)

[colors]
accent    = "#B48EAD"
header_bg = "#B48EAD"
header_fg = "#2E3440"
```

| Ključ | Gdje se koristi |
|---|---|
| `bg` | pozadina widgeta, kartice odjeljaka u postavkama |
| `surface` | ploče dijaloga |
| `popup` | opis, kontekstni izbornik, padajući popisi |
| `control` | gumbi, padajući popisi, polja za unos, staze klizača |
| `border` | obrubi widgeta i skočnih prozora, razdjelnici |
| `fg` / `fg_strong` / `fg_muted` | tekst / naslovi / sporedni tekst i neaktivne ikone |
| `accent` | naslov widgeta, poveznice, kvačice u izborniku |
| `header_bg` / `header_fg` / `header_bg_hover` | zaglavlja sekcija i glavni gumb (boja pri prelasku izračunava se ako nije zadana) |
| `hover` / `selection` | redak pod pokazivačem / redak koji se povlači i istaknuta stavka izbornika |
| `ok` / `warn` / `err` | tekst statusa: dostupan / upozorenje / nedostupan |

## Licenca

Objavljeno pod [MIT licencom](LICENSE).
