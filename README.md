# Kaiser

YouTube Music ka unofficial API client (Rust), ek chhota CLI aur desktop app.
Bina sign-in ke sab chalta hai; account jodna optional hai. YouTube is client ko
support nahi karta; uske badlaav se koi bhi cheez kabhi bhi toot sakti hai.

## Zaroorat

- Rust (1.100 par banaya aur test kiya)
- Gaane bajane ke liye kisi doosre program ki zaroorat nahi. `ffplay` sirf CLI ke
  `play` ke liye.

## Desktop app

```powershell
cargo run -p kaiser-app
```

Upar navigation, neeche tairta hua player. Kuch na baj raha ho to player chhupa
rehta hai.

- **Now playing**: neeche player par (gaane ka naam, cover ya khaali jagah) ya
  lyrics button par click karein. Bada album cover aur gaane ke saath chalte
  lyrics. Kisi line par click karne se gaana wahin chala jaata hai. Band karne
  ke liye `Esc` ya upar ka teer.

- **Home**: upar haal ka gaana ("Continue listening"), phir "Jump back in" aur
  tumhari sunne ki history se bane sections ("More like ...", artists, albums).
  YouTube ka region wala feed sabse neeche button se khulta hai; jab tak history
  khali hai, wahi dikhta hai. Cookie wala YouTube Music session connected ho to
  account ka apna home dikhta hai.
- **Recommendations** (home, autoplay, explore, search dropdown): sirf album
  cover wale gaane, kyunki video ke thumbnail mein kuch bhi ho sakta hai. Video
  se shuru karo to uska asli gaana dhoondh ke milte-julte gaane aate hain.
  Settings ke *Suggestions* mein *Music videos* on karne se videos bhi aate hain.
  Home ke card pe cross ("Not interested") gaana, artist ya album hata deta hai.
- **Explore**: charts (kisi bhi country ke, upar se chunein), top artists, moods
  aur genres. Home aur moods ka region YouTube aapke IP se leta hai, wo badalta
  nahi.
- **Queue** (Up next): gaana hatayein, ya grip pakad ke order badlein
  (keyboard: `Alt` + ↑↓, `Delete`).
- **Sleep timer** (player mein chaand): 15 se 60 minute, ya ye gaana khatam hone
  par.
- **Output device** (player mein speaker box): kis speaker ya headphone pe baje.
  Chuna hua device nikal jaye to system default pe, wapas lage to usi pe.
  Windows device ke naam sirf microphone permission ke saath deta hai, isliye app
  apne hi page ko wo permission pehli baar menu kholne pe deti hai; mic kabhi
  khulta nahi.
- **Offline** (Library mein tab): neeche dekhein.
- **Band karna**: window band karne pe gaana chalta rehta hai; app ghadi ke paas
  (tray) se wapas kholein ya *Quit* karein. Window ka size, jagah aur queue agli
  baar wahi milte hain.
- **Search**: likhte hi box ke neeche seedhe gaane aur artists aate hain; click
  ya ↑↓ aur Enter se wahin se chalao. Enter akela poore results kholta hai:
  All, Songs, Artists, Albums. Playlist kholne ke liye uska
  music.youtube.com link search box mein paste karein.
- **Gaane ka menu**: kisi gaane par right-click (phone par dabaye rakhein): like,
  dislike, hide, playlist me jodna/hatana, library me save, "Listen again" me
  pin, link copy, download, play next, queue, radio, album, artist aur info.
  Ye sab sirf is device par hota hai; YouTube account me kuch nahi badalta.
- **Library**: liked aur saved songs, recently played, albums aur playlists. Ye sirf
  aapke computer par `%APPDATA%\dev.kaiser.player\` mein `library.json` aur
  `playlists.json` (imports) mein rehta hai. Test ke liye `KAISER_DATA_DIR` se
  dusra folder de sakte hain.
- **Import**: Spotify ya YouTube Music ki playlist laayein (neeche dekhein).
- **Settings** (upar kone ka icon): popup khulta hai. Baayein
  search aur sections:
  - *Playback*: autoplay (queue khatam hone par milte-julte gaane), gaane pehle
    se tayyar karna (gapless), crossfade (3 se 12 second), wahin se shuru karna,
    close karne pe tray mein rehna.
  - *Suggestions*: music videos on/off, aur jo "Not interested" kiya uski list.
  - *Equalizer*: 10 bands aur presets. On hone par audio app ke andar se hokar
    aata hai (`stream://`), kyunki YouTube ka media server app ko seedha audio
    process karne ki ijazat (CORS) nahi deta.
  - *Lyrics*: gaane ke saath scroll, text ka size.
  - *YouTube*, *Spotify*: apna account jodna (neeche dekhein).
  - *Discord*, *Keyboard shortcuts*, *About*.

Look ek hi hai, **Sheesha**: chal rahe gaane ka cover dhundhla karke background
mein, upar halke transparent panels, aur accent rang cover se. Background har
gaane pe ek hi baar, ek chhoti 64×64 picture mein banta hai, isliye screen pe
koi bada live blur nahi chalta (sirf player bar ka). Theme options filhaal hata
diye gaye hain; purana code `crates/kaiser-app/themes-later/` mein rakha hai.

Video aur playlist ke naamon se emoji screen par hata diye jaate hain (© ® ™
rehte hain).

Windows par system ka title bar band hai: minimize, maximize aur close app ke
apne buttons hain, aur header ki khali jagah se window khiskti hai. Maximize
button par Windows 11 wala snap menu nahi aata (Win + arrow chalta hai).

Screen ka code `crates/kaiser-app/ui/` mein sada HTML, CSS aur JavaScript hai;
badlaav ke baad app band karke dobara `cargo run` karein. App chalti rahe to
build `Access is denied` se fail hota hai, aur window band karna kaafi nahi:
tray icon pe right click karke *Quit* karein.

## Offline

- Kisi gaane, album ya playlist pe download button dabayein. Sab **Library →
  Offline** mein milta hai, aur bina internet ke bajta hai. Internet na ho to app
  seedha wahin khulti hai.
- **Sabse zyada sune gaane apne aap download hote hain**: kam se kam 2 baar sune
  hue, default 25 (Settings → Playback: Off, 10, 25, 50, 100). "Ek baar sunna" =
  30 second ya chhote gaane ka aadha. List se girne wale auto download hat jaate
  hain; haath se kiye hue kabhi nahi. Haath se hataya gaana dobara apne aap nahi
  aata.
- Files `%APPDATA%\dev.kaiser.player\offline\` mein, lagbhag 3-4 MB per gaana.
- Lyrics, recommendations aur search ko internet chahiye.
- **Premium ke bina download karna YouTube ke terms ke khilaaf hai.** Files sirf
  apne use ke liye rakhein.

## Speed aur memory

- Lambi lists mein sirf screen wali rows draw hoti hain; peeche ke purane pages
  (8 se zyada), radio ke purane gaane (50 se zyada) aur caches apne aap chhoot
  jaate hain.
- Tray mein band karne pe page "hidden" ho jaata hai aur WebView2 se memory
  chhodne ko kaha jaata hai; gaana aur crossfade chalte rehte hain.
- Home ke recommendations disk pe 6 ghante tak taaza maane jaate hain, isliye
  dobara kholne pe turant dikhte hain.

## Icon

Logo `crates/kaiser-app/ui/js/logo.js` mein shapes ki tarah likha hai. Upar
kone wala logo aur chalti app ka window icon chal rahe gaane ke rang mein bante
hain. `.exe` ki apni file ka icon (`crates/kaiser-app/icons/`) build ke waqt
tay hota hai, isliye wo hamesha asli neele rang mein rehta hai.

## Discord Rich Presence

Gaana chalte waqt aapki Discord profile par "Listening to Kaiser" dikhta hai:
gaane ka naam, artist, cover, bacha hua time aur do buttons: "YouTube
Music" aur "Support creator" (ye https://github.com/abdullahk71/Kaiser
kholta hai). Default mein **band** hai.

**Settings → Discord** mein badal sakte hain (preview ke saath):

- teeno lines apne shabdon mein; `{title}`, `{artist}`, `{album}` gaane se bharte
  hain
- heading: Listening to, Playing, Watching ya Competing in
- member list mein app ka naam, pehli ya doosri line
- cover, time bar, dono buttons (aur gaane wale ka text) on/off; pause par bhi
  dikhana
- naam, artist aur cover pe click se gaana, artist aur album khulta hai (purana
  Discord ise ignore karta hai)

Bas **Settings → Discord** mein checkbox on karein. Kaiser ki Discord
Application ID app mein pehle se hai (`ui/js/discord.js`); Discord par jo naam
dikhta hai wo us application ka naam hai, jo Developer Portal mein badalta hai.

- Discord desktop app usi computer par chalti honi chahiye; browser wala Discord
  kaam nahi karta.
- Pause karne par status hat jaata hai, jab tak "Keep showing while paused" on
  na ho.
- Button sirf dusron ko dikhta hai, aapko apni profile par nahi.
- Jo bhi aapki Discord activity dekh sakta hai, wo gaane bhi dekhega.

## Account jodna (optional)

Login aapke **default browser** mein hota hai; app password nahi dekhti. Tokens
is computer par Windows ki encryption (DPAPI) se band `*.secret` files mein
rehte hain. Linux par ye sada file hai jise sirf aapka user padh sakta hai.

### YouTube (Google sign-in)

Google ki official **YouTube Data API**, sirf padhne ki permission. Liked music
aur playlists **Import** page se copy hoti hain (matching ki zaroorat nahi).

1. https://console.cloud.google.com par project banayein.
2. **YouTube Data API v3** enable karein.
3. OAuth consent screen banayein; publishing status "Testing" mein apna Gmail
   **Test users** mein jodein.
4. **Create credentials → OAuth client ID → Desktop app**.
5. Client ID aur client secret Kaiser ke **Settings → YouTube** mein paste karke
   **Sign in** dabayein.

- "Testing" project ka sign-in Google 7 din mein khatam kar deta hai; dobara
  Sign in karein.
- Google "unverified app" ki chetavani dikha sakta hai (aapka apna project hai).
- Din ki quota 10,000 units hai; 50 gaane par 1-2 unit lagte hain.
- "Liked music" matlab wo liked videos jinki category Music hai.

### YouTube Music ka poora session (cookies)

Apna home, radio aur private playlists app ke andar chahiye to iska koi official
raasta nahi hai. Settings se music.youtube.com browser mein kholein, F12 →
Network → koi `youtubei` request → `Cookie` header copy karke paste karein.

**Ye YouTube ke terms ke khilaf hai** aur account par rok lag sakti hai; doosra
account behtar hai. Ye cookies aapke poore Google session ke barabar hain, inhe
kisi ko na dein. Ye sirf music.youtube.com ko jaati hain; audio bina account ke
hi aata hai.

### Spotify

1. https://developer.spotify.com/dashboard par app banayein (Web API). Spotify ke
   abhi ke niyam mein app banane wale ko **Premium** chahiye, aur app ko maalik
   aur 5 aur log hi use kar sakte hain.
2. Redirect URI mein bilkul yahi jodein: `http://127.0.0.1:8898/callback`
3. Client ID **Settings → Spotify** mein paste karke **Connect** dabayein.
4. **Import** page par apni playlists aur Liked songs se chunein.

## Import

Link aur file ke liye sign-in nahi chahiye. App mein **Import** page, ya CLI se:

```powershell
cargo run -p kaiser-cli -- import "https://open.spotify.com/playlist/<id>"
cargo run -p kaiser-cli -- import Playlist1.json --limit 20
```

| Source | Kya milta hai |
|---|---|
| Spotify playlist/album link (public) | sirf pehle 100 gaane |
| YouTube Music playlist link (public/unlisted) | poori playlist, exact gaane |
| Spotify "Download your data" (`Playlist1.json`, `YourLibrary.json`) | private playlists aur liked songs |
| CSV (playlist exporter tools, Google Takeout) | jo file mein ho |

- Spotify ke gaane naam, artist aur length se match hote hain. Shak ho to gaana
  chhod diya jaata hai aur "not found" mein dikhta hai.
- Pehle 60 gaane lagbhag ek per second, phir har 3 second par ek. App mein mil
  chuke gaane `matches.json` mein yaad rehte hain, dobara search nahi hote.
  Bahut zyada searches par YouTube thodi der ke liye
  rok deta hai (HTTP 403/429); tab import ruk jaata hai aur baad mein
  **Continue** kar sakte hain.
- Spotify link wala raasta unke public embed page ko padhta hai. Ye official API
  nahi hai, kabhi bhi toot sakta hai, aur Spotify ke terms automated reading
  mana karte hain. File wala raasta is par nirbhar nahi.
- File formats aur account wale responses abhi hamare likhe hue namoonon par
  test hue hain, asli export files ya asli accounts par nahi.

## Platforms

| Platform | Haalat |
|---|---|
| Windows | chalta hai aur test kiya gaya hai |
| Linux | code ka dhaancha tayyar hai, **build aur test nahi kiya** |
| Android | APK banta hai; LDPlayer (Android 9) par gaana, background playback, download aur bina internet playback chalta dekha, **asli phone par test nahi kiya** |

- Android par bhi wahi stream request chalti hai, kisi bahar ke program ke bina.
  HTTPS ke liye app shuru hote hi phone ka certificate checker Rust ko dena
  padta hai (`MainActivity.trustPhone`), warna koi request nahi jaati.
- Abhi APK sirf 64-bit ke liye banta hai (`aarch64` phone, `x86_64` emulator).
- Screen band ho ya doosri app khuli ho, gaana chalta rahe, iske liye
  `PlaybackService` (foreground service) hai. Wo notification aur lock screen
  par gaana aur previous/play/next buttons dikhata hai. Gaana page hi bajata
  hai (`ui/js/phone.js` app ko batata hai kya chal raha hai), isliye equalizer
  aur crossfade waise hi chalte hain.
- App ko recent apps se hata do to page aur app ka process dono khatam ho jate
  hain (Tauri aakhri window jaate hi exit karta hai). Isliye tab
  `CarryOnService` alag process (`:player`) mein wahi queue Android ke
  `MediaPlayer` se aage bajata hai, aur app dobara kholne par page wahi se
  wapas le leta hai. Us dauraan equalizer, crossfade, autoplay radio aur
  "recently played" nahi chalte; queue khatam hone par gaana ruk jata hai.
  Downloaded gaane par ye chalta dekha hai, **YouTube se seedhe stream hone
  wale gaane par abhi test nahi hua** (test ke waqt connection block tha).
- Kuch phones (Xiaomi, Oppo, Vivo wagera) battery bachane ke liye phir bhi app
  band kar sakte hain; tab phone ki battery settings mein Kaiser ko "no
  restrictions" do.
- Linux par WebKitGTK ko AAC bajane ke liye GStreamer plugins chahiye.
- Phone jaisi chaudai ka layout (neeche tabs) pehle se hai.

## Commands

```powershell
cargo run -p kaiser-cli -- search songs "daft punk" --pages 2
cargo run -p kaiser-cli -- search artists "daft punk"
cargo run -p kaiser-cli -- search albums "daft punk"
cargo run -p kaiser-cli -- suggest daft
cargo run -p kaiser-cli -- album MPREb_K8qWMWVqXGi
cargo run -p kaiser-cli -- artist UCRr1xG_2WIDs18a6cIiCxeA
cargo run -p kaiser-cli -- playlist PL979721712CED57BB --pages 2
cargo run -p kaiser-cli -- radio khnokW3Mw24
cargo run -p kaiser-cli -- lyrics khnokW3Mw24
cargo run -p kaiser-cli -- url khnokW3Mw24
cargo run -p kaiser-cli -- play khnokW3Mw24
```

- `--json` kisi bhi command ke saath poora data deta hai.
- Terminal mein non-English naam kharab dikhein to pehle `chcp 65001` chalayein.

## Stream URL

Stream URL hamari apni request se aata hai: pehle visitor id, phir `/player`
request YouTube ke visionOS app ke naam se. Visitor id do tareekon se milti hai
jo ek doosre par nirbhar nahi: youtube.com ka home page (cookies ke saath), ya
YouTube Music ko ek chhoti si request (bina page, bina cookies). Ek rok de ya
shak kare to doosra.
Jo URL milta hai wo seedha bajta hai: na player JavaScript chalana padta hai, na
PO token. App mein aam taur pe 0.3 second ke aas paas.

- Home page Chrome ke naam se khulta hai; Firefox se kholne par lagbhag har
  chauthi URL kat jaati thi.
- Har URL ka aakhri byte maang kar jaancha jaata hai. YouTube kuch visitors ko
  shuru ka hissa hi deta hai ya "not a bot" poochta hai, aur ye har gaane pe
  nahi, **visitor pe** tay hota hai. Isliye aisa hote hi naya visitor (4 koshish
  tak). Jawab 10 second mein na aaye to wahi dobara. Jo gaana hata diya gaya ho ya
  age restricted ho, uske liye dobara nahi.
- Jo visitor gaana de de, wo `visitor.json` mein 24 ghante tak rakha jaata hai,
  taaki agli baar app kholne pe wahi chale.
- Ek visitor sab gaanon ke liye rakha jaata hai. **Naye visitor baar-baar lana hi
  wo cheez hai jisse Google network pe rok lagata hai** (`google.com/sorry`),
  isliye ek minute mein 5 se zyada nahi, rok lagne pe 2 minute koi naya nahi,
  aur shak wala visitor tab tak rehta hai jab tak naya mil na jaye.
- Request mein kya jaata hai (client ka naam, version, device), ye yt-dlp ka
  network traffic dekh kar samjha gaya tha; code apna hai.
- **Ye ek hi raasta hai.** Dec 2026 mein Android VR, iOS, Android aur TV wali
  pehchaan bhi naapi, kisi ne poori file nahi di. YouTube ne visionOS wali band ki
  to gaane tab tak nahi bajenge jab tak naya raasta na banayein.

`scripts/test_direct.ps1` alag-alag gaanon ka URL maang kar ginta hai ki kitne
chale. Har gaane pe naya visitor banta hai, isliye ginti chhoti rakhein.

## Lyrics

Web player sirf sada text deta hai. Har line ka time YouTube Music ki Android
app wali request se aata hai, isliye lyrics ke liye wahi ek request mobile
client ke naam se jaati hai. Wo na mile to sada text dikhta hai, jo gaane ke
saath scroll nahi hota.

## Code ka layout

| Jagah | Kaam |
|---|---|
| `crates/kaiser-api/src/request/` | request banana aur bhejna |
| `crates/kaiser-api/src/parse/` | JSON aur HTML padhna; network nahi |
| `crates/kaiser-api/src/stream/` | stream URL, visitor aur cache |
| `crates/kaiser-api/src/client.rs` | in sab ko jodta hai |
| `crates/kaiser-api/src/*account.rs`, `oauth.rs` | connected accounts |
| `crates/kaiser-api/src/model.rs` | public types |
| `crates/kaiser-api/src/library.rs` | likes, recent aur saved cheezein |
| `crates/kaiser-api/src/offline.rs` | download kiye gaane aur sunne ki ginti |
| `crates/kaiser-api/tests/fixtures/` | asli responses, identifiers hataye hue |
| `crates/kaiser-cli/` | CLI |
| `crates/kaiser-app/` | app (Tauri); `ui/js/api.js` hi Rust se baat karta hai |

## YouTube ne kuch badla to

1. Error `could not read the response` hai to naya response capture karein:

   ```powershell
   cargo run -p kaiser-cli -- capture songs "daft punk" --out crates/kaiser-api/tests/fixtures/search_songs.json
   ```

   Kinds: `songs`, `artists`, `albums`, `album`, `artist`, `playlist`, `player`,
   `radio`, `suggestions`, `feed` (`FEmusic_home` jaisi id; mood page ke liye
   `id:params`). Agle page ke liye `--next-page`.
2. `cargo test` chalayein. Jo test fail ho, wahi `parse/` ki file theek karni hai.
   Kuch tests saved values (naam, ginti) check karte hain, jo naye capture mein
   badal sakti hain.
3. Gaane na bajein par baaki sab chale, to `request/device.rs` ki client
   pehchaan (version, device) purani ho gayi hogi.

Fixtures commit karne se pehle ek baar dekh lein. `capture` IP, visitor ID aur
session tokens hatata hai, lekin YouTube naye field jod sakta hai. Lyrics ke
responses save na karein, wo copyrighted text hai.

## Abhi shaamil nahi

Premium aur app ka installer.

## Licenses

Direct libraries: reqwest, serde, serde_json, thiserror, clap (MIT OR
Apache-2.0), sha1, sha2, getrandom (MIT OR Apache-2.0) aur tokio (MIT). Unki dependencies bhi permissive hain (MIT,
Apache-2.0, BSD, ISC, Zlib, Unicode-3.0).

App: tauri, tauri-build aur windows-sys (MIT OR Apache-2.0). Inki dependencies mein paanch
MPL-2.0 crates hain (cssparser, cssparser-macros, selectors, dtoa-short,
option-ext); unhe badle bina use karne par hamare code par asar nahi padta.
Tray icon ke liye tray-icon aur muda (MIT OR Apache-2.0), aur app ki doosri copy
rokne ke liye tauri-plugin-single-instance (MIT OR Apache-2.0; Linux par saath
mein zbus, MIT). Windows par webview ki settings ke liye webview2-com (MIT) aur
windows-core (MIT OR Apache-2.0). Window Microsoft WebView2 mein chalti hai.

CLI ka `play` alag se installed `ffplay` (FFmpeg) chalata hai; wo app ke saath
nahi aata.
