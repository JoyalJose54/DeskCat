<div align="center">

<img src="docs/images/banner.png" alt="Desk Cat - a pixel-art cat that lives on your Windows desktop" width="100%">

<br>

<a href="release/DeskCat.exe"><img src="https://img.shields.io/badge/Download-DeskCat.exe-ffd68c?style=for-the-badge&logo=windows&logoColor=1c1830&labelColor=ffd68c" alt="Download DeskCat.exe"></a>

<br><br>

<img src="https://img.shields.io/badge/Rust-2021-b7410e?style=flat-square&logo=rust&logoColor=white" alt="Rust">
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square&logo=windows&logoColor=white" alt="Windows 10 | 11">
<img src="https://img.shields.io/badge/single%20exe-~2%20MB-6b5bd6?style=flat-square" alt="Single exe, about 2 MB">
<img src="https://img.shields.io/badge/runtime%20deps-none-2f6b3a?style=flat-square" alt="No runtime dependencies">
<img src="https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square" alt="MIT license">

<br><br>

**A tiny ginger Persian who walks along your taskbar, naps when you're away,<br>
chases your cursor, guards your study sessions and delivers files to your phone.**

<br>

<img src="docs/images/showcase.gif" alt="Walk, zoomies, dance, sleep, eat and swat animations" width="100%">

</div>

<br>

## ✨ Highlights

<table>
<tr>
<td width="50%" valign="top">

**🐾 A real little roommate**
Always on the move: walks up and down the taskbar, breaks into a run now and then, and naps only when you leave the PC (turn on *Lazy cat* if you'd rather he sits and loafs). Click to pet him, double-click to make him jump, or pick him up and drop him.

**🍣 Needs and moods**
Feed him fish when he's hungry. Ignore him for too long and he sulks in a corner with his back to you until you make up.

**📱 Phone delivery**
Drop any file on him: he grabs the parcel, runs off the edge of the screen and sends it to your phone with [NectarLink](https://github.com/JoyalJose54/nectarlink). Phone offline? It's queued and sent when it reconnects.

**🔔 Phone alerts**
Incoming calls, messages and low phone battery, announced by the cat. Read-only: he never sends, replies or answers anything.

</td>
<td width="50%" valign="top">

**📚 Study buddy**
A 25/5 or 50/10 focus timer. During focus he sits quietly next to your window, and glares at you if YouTube or Instagram shows up.

**🎧 Music that's actually playing**
He dances only while sound is really coming out of Spotify (or any app you choose), reading Windows' per-app volume meters, and he knows the song name.

**🖥️ PC mood**
Notices the charger, a low battery, a hot CPU, full RAM and an almost-full disk.

**🧶 Games, toys and outfits**
Laser pointer, yarn ball, cardboard box, a mouse friend he follows around, and eight outfits (Santa hat automatically all December).

**🙈 Hides when you need him to**
One click on his tray icon (or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>H</kbd>) hides him and his toys. He also steps away on his own while a video is full screen (YouTube, Netflix, VLC…), but stays for games and other full-screen apps.

</td>
</tr>
</table>

<div align="center">
<img src="docs/images/screenshots.png" alt="Petting, file delivery, study timer, phone call alert, cardboard box and mouse friend" width="100%">
</div>

<br>

## 🚀 Getting started

1. Download **[`release/DeskCat.exe`](release/DeskCat.exe)** and put it anywhere, for example `Documents\DeskCat`.
2. Double-click it. The cat drops in from the top of the screen.
3. Right-click him for everything else.

> [!NOTE]
> The exe isn't code-signed, so Windows SmartScreen may say *"Windows protected your PC"*. Click **More info → Run anyway**.

Want him every day? Right-click → **Start with Windows**. He waits about 12 seconds after you log in so the desktop can finish loading.

<br>

## 🖱️ Controls

| Action | What happens |
| --- | --- |
| **Click** | Pet him: hearts and a purr |
| **Double-click** | He jumps |
| **Drag** | Pick him up; let go and he drops back down |
| **Drop files on him** | He delivers them to your phone via NectarLink |
| **Right-click** | The menu: study timer, Kitty's stuff (feeding, play, games & toys, fun stuff, outfits, size), phone alerts, settings |
| **Esc** | Ends the laser-pointer game |
| **Tray icon: click** | Hide him / bring him back |
| **Tray icon: right-click** | The same menu, even while he's hidden |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>H</kbd> | Hide / show from anywhere |

> [!TIP]
> While he's hidden he's completely quiet: no sounds, no phone alerts, no mischief. A full-screen video hides him automatically (games don't); bring him back during one and he stays out until it ends.

<details>
<summary><b>📋 The full menu</b></summary>

<br>

| Menu | Contents |
| --- | --- |
| **Hide / Show** | Tuck him (and any toys) away, or bring him back |
| **Study timer** | Start 25/5 or 50/10, finish a session or skip a break, today's total |
| **Kitty's stuff → Feed him a fish** | A fish drops where your mouse is and he runs over to eat it |
| **Kitty's stuff → Play** | He chases your cursor and pounces at it |
| **Kitty's stuff → Games & toys** | Laser pointer · Yarn ball · Cardboard box · Mouse friend |
| **Kitty's stuff → Fun stuff** | Sounds · Mischief · Dance to music (Spotify only / any app) · PC mood · Lazy cat · Hide while a video is full screen |
| **Kitty's stuff → Outfit** | Auto (seasonal) · Classic · Santa hat · Party hat · Crown · Flower · Sunglasses · Bow · Headphones |
| **Kitty's stuff → Size** | Small, normal or big |
| **Phone alerts** | Connection status, on/off, show message text, setup help, test alert |
| **Send files to** | Pick which NectarLink device he delivers to, or choose files from a dialog |

</details>

<br>

<div align="center">
<img src="docs/images/outfits.png" alt="Outfits: classic, Santa hat, party hat, crown, flower, sunglasses, bow, headphones" width="100%">
</div>

<br>

## 📱 NectarLink setup

**Sending files** works out of the box. The cat uses the Explorer *Send to* shortcut that NectarLink creates for each paired device, then falls back to NectarLink's local API, then to `nectarlink-desktop.exe --share`.

**Phone alerts** need two switches in NectarLink on the PC:

```
Settings › Connection › Local automation API          → ON
                         └ Notifications and messages → ON
```

The cat reads `%LOCALAPPDATA%\Nectarlink\api-token.json` and only ever sends `GET` requests to `127.0.0.1`. Right-click → **Phone alerts** shows whether he's connected.

> [!TIP]
> Getting every message twice (once from the cat, once from NectarLink)? On NectarLink's Home screen choose **Pause pop-ups**, or set noisy apps to **No pop-ups**. The cat keeps working, because he reads NectarLink's feed rather than its pop-ups.

<br>

## ⚙️ Configuration

Everything lives in `%APPDATA%\DeskCat\`:

| File | What's in it |
| --- | --- |
| `settings.json` | All options (see below), editable by hand |
| `stats.json` | Food, love and today's study time. Needs keep ticking while the app is closed |
| `log.txt` | What he did and any errors. Right-click → **Open log** |

<details>
<summary><b>settings.json reference</b></summary>

<br>

| Key | Default | Meaning |
| --- | --- | --- |
| `name` | `"Kitty"` | His name in the menu |
| `size` | `3` | `2` small · `3` normal · `4` big |
| `floor_offset` | `0` | Pixels above the taskbar he walks on (raise for a dock) |
| `walk_speed` / `run_speed` | `1.4` / `5.5` | Pixels per frame |
| `sleep_after` | `90` | Seconds without keyboard or mouse input before he naps |
| `hunger_hours` | `5` | Hours from full to starving |
| `outfit` | `"auto"` | `auto`, `none`, `santa`, `party`, `crown`, `flower`, `sunglasses`, `bow`, `headphones` |
| `sounds` / `mischief` / `dance` / `pc_mood` | `true` | Feature switches |
| `hide_in_fullscreen` | `true` | Hide automatically while a full-screen **video** is in front |
| `video_apps` | VLC, MPC-HC, PotPlayer, mpv, Media Player… | Player apps that count as video when full screen |
| `video_sites` | YouTube, Netflix, Prime Video, Hotstar… | Browser tab-title words that count as video (a browser playing sound counts too) |
| `lazy` | `false` | `true` = he sits, loafs and sulks in a corner like before; `false` = keeps walking and running |
| `dance_to` | `"spotify"` | `"spotify"` or `"any"` |
| `focus_minutes` / `break_minutes` | `25` / `5` | Default study timer |
| `distractions` | YouTube, Instagram, Netflix… | Window-title words he glares at during focus |
| `phone_alerts` / `alert_show_text` | `true` | Phone alerts, and whether to show message text |
| `alert_ignore_apps` | `[]` | App names to ignore, e.g. `["Gmail"]` |
| `nectarlink_device` | `""` | Device to deliver files to (empty = first one) |
| `meows` | a list | Things he says at random |

</details>

<br>

## 🛠️ Building from source

<details open>
<summary><b>On Windows</b></summary>

<br>

```powershell
# Rust from https://rustup.rs, then:
cargo build --release
# -> target\release\DeskCat.exe
```

The icon, the "Desk Cat" version info and the DPI-aware manifest are compiled in by `build.rs` with `windres`. On the GNU toolchain (MSYS2 / mingw-w64) that happens automatically. On MSVC the app builds without them and uses the default icon.

</details>

<details>
<summary><b>Cross-compiling from Linux</b></summary>

<br>

```bash
sudo apt install mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release --config .cargo/windows.toml
```

</details>

<details>
<summary><b>Regenerating the art</b></summary>

<br>

All sprites are drawn procedurally by [`tools/draw_cat.py`](tools/draw_cat.py) (Pillow), then packed into small 1× sprite sheets that are embedded in the exe and scaled up at runtime:

```bash
python3 tools/build_assets.py   # rewrites assets/atlas_*.png, props and icon
```

</details>

<br>

## 🧩 How it works

```mermaid
flowchart LR
    subgraph exe[DeskCat.exe]
        direction TB
        APP[app.rs<br/>state machine · physics · behaviour]
        GFX[gfx.rs<br/>software renderer · fontdue text]
        WIN[win.rs<br/>layered windows · menus · tray · drag & drop]
        MED[media.rs<br/>volume meters + media controls]
        PC[pcmon.rs<br/>CPU · RAM · battery · disk]
        PH[phone.rs<br/>NectarLink alerts + file sending]
    end
    APP --> GFX --> WIN
    MED -. thread .-> APP
    PH -. thread .-> APP
    PC --> APP
    PH <--> NL[(NectarLink<br/>127.0.0.1)]
    MED <--> WINAPI[(Core Audio ·<br/>WinRT media)]
```

| Module | Responsibility |
| --- | --- |
| [`app.rs`](src/app.rs) | The cat: states, physics, the behaviour "brain", toys, study timer, PC mood, alerts, drawing, menu |
| [`win.rs`](src/win.rs) | Win32 layer: per-pixel-alpha layered windows, message pump, popup menus, tray icon, global hotkey, full-screen detection, file drop, sounds, registry |
| [`gfx.rs`](src/gfx.rs) | Premultiplied BGRA images, nearest-neighbour scaling, shapes, word-wrapped text |
| [`media.rs`](src/media.rs) | Per-app audio peak meters (Core Audio) and song info (Windows media controls), on its own thread |
| [`phone.rs`](src/phone.rs) | Minimal HTTP client for NectarLink's local API, the alert watcher, file sending |
| [`pcmon.rs`](src/pcmon.rs) | CPU from `GetSystemTimes`, RAM, power status, free disk space |
| [`settings.rs`](src/settings.rs) | `settings.json`, `stats.json` and the log |
| [`sim.rs`](src/sim.rs) / [`simtest.rs`](src/simtest.rs) | A non-Windows stand-in for `win.rs` plus a scenario test harness |

**Design notes**

- **Click-through by design.** Every window is a layered window with per-pixel alpha, so clicks fall through the transparent parts. Only the cat and his speech bubble catch the mouse.
- **No busy loop.** The app sleeps in `MsgWaitForMultipleObjects` between frames (about 30 fps), so it stays light on the CPU.
- **Pixel-perfect art.** Sprites are stored at 1× and scaled by whole numbers, never smoothed.
- **One instance only.** A named mutex prevents a second cat. The Startup entry is a registry `Run` value that always points at wherever the exe currently lives.

<br>

## 🧪 Testing

The cat's logic doesn't depend on Windows. On Linux, `cargo run --release` builds against [`sim.rs`](src/sim.rs) and runs [`simtest.rs`](src/simtest.rs), which drives the real `App` on a simulated screen. It covers petting, feeding, file delivery, Spotify playing and pausing, the study timer and distraction detection, PC mood, phone alerts against a **fake NectarLink server**, the laser, yarn, box, mouse friend, sulking, hiding (menu, tray, hotkey, full-screen auto-hide) and the menu. Screenshots are written to `/tmp/simshots`.

<br>

## 🔒 Privacy

- **Phone alerts are read-only.** Only `GET` requests to NectarLink on `127.0.0.1`. Nothing leaves your PC.
- **Distraction detection** only checks the title of the window you're using, and only while a study session is running.
- **Nothing is collected or uploaded.** Settings and stats stay in `%APPDATA%\DeskCat`.

<br>

## 🙏 Credits

- Pixel art drawn in code by [`tools/draw_cat.py`](tools/draw_cat.py), modelled on my real ginger Persian.
- Text is rendered with [fontdue](https://github.com/mooman219/fontdue), using Segoe UI with a bundled **DejaVu Sans Bold** fallback ([Bitstream Vera license](https://dejavu-fonts.github.io/License.html)).
- Windows APIs via [windows-rs](https://github.com/microsoft/windows-rs).
- Phone features via [NectarLink](https://github.com/JoyalJose54/nectarlink).

<div align="center">

<br>

<img src="docs/images/icon.png" alt="Desk Cat icon" width="72">

**MIT licensed** · made with 🧡 and too much catnip

</div>
