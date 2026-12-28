<div align="center">
  <img src="site/logo.svg" width="116" height="116" alt="FolioInk logo">
  <h1>FolioInk</h1>
  <p><strong>English</strong> · <a href="README.ru.md">Русский</a> · <a href="README.kk.md">Қазақша</a></p>
  <p><strong>Open-source firmware for BOOX Picco and Xteink X4</strong></p>
  <p>Read EPUB and FB2 books from microSD or step into a turn-based mystery. On Picco, find the next book in a series on your home server and save it for the road.</p>
  <p><a href="https://mak-alex.github.io/folioink/install/">Install&nbsp;over&nbsp;USB</a> · <a href="https://github.com/mak-alex/folioink/releases">Downloads</a> · <a href="#try-it-on-a-computer">Simulator</a> · <a href="CHANGELOG.md">What's&nbsp;new</a></p>
  <p><a href="https://mak-alex.github.io/folioink/">Website</a> · <a href="https://github.com/mak-alex/folioink/wiki/EN-Home">Wiki</a> · <a href="docs/screenshots/README.md">Screenshots</a> · <a href="docs/development.md">Build&nbsp;guide</a></p>
  <p><strong><a href="https://mak-alex.github.io/foliowake/">FolioWake&nbsp;for&nbsp;Picco</a></strong> · <a href="docs/foliowake.md#english">Connect&nbsp;your&nbsp;reader</a> · <a href="https://mak-alex.github.io/foliowake/#picco">Catalog&nbsp;and&nbsp;footnotes</a></p>
</div>

<p align="center">
  <a href="docs/navigation.md#home-screen"><img src="site/screens/en/home.png" width="31%" alt="Resume a book on BOOX Picco"></a>
  <a href="docs/navigation.md#browsing-the-library"><img src="site/screens/en/library.png" width="31%" alt="Browse by author on BOOX Picco"></a>
  <a href="docs/usb-install.md#using-x4-preview"><img src="site/screens/en/x4.png" width="31%" alt="Recent books and button controls on Xteink X4"></a>
</p>

<p align="center"><em>From the simulators · Picco Home and library · X4 Home</em></p>

## Choose your reader

- **BOOX Picco · [Stable 0.3.2](https://github.com/mak-alex/folioink/releases/latest).** Browse by author, series or genre. Tap a footnote to read it in place. Play *Viy. The Black Book* or write your own adventure in World Builder.
- **Xteink X4 · [Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2).** Read offline with physical buttons and play *Viy. The Third Toll*. This experimental build requires the original seven-button ESP32-C3 model with an SSD1677 display controller, a matching 16 MiB layout and two confirmed boot records.

> [!WARNING]
> Installing FolioInk replaces the stock reading application. Try the [simulator](#try-it-on-a-computer) first. Check [compatibility and backups](docs/usb-install.md#english), verify two matching full reads of your device and back up the card separately. [Stock restoration](docs/install.md#returning-to-the-stock-firmware) remains unverified.

**Upgrading Picco from 0.2.0 or earlier?** [Start with the SD card](#on-a-picco). FolioInk uses a new update address and a new folder for your data.

### X4 Preview 2

[Install Preview 2 over USB](https://mak-alex.github.io/folioink/install/#x4) · [Display controls](firmware/x4/README.md#english)

[Set up X4](docs/usb-install.md#using-x4-preview) to read EPUB, FB2, FB2.ZIP, FBZ, TXT and Picco OPUB (BFPE v3) directly from microSD. ZIP archives must contain one FB2. Adjust the refresh interval, choose a Home layout and remap buttons. Press **Back** on Home and select **Sections → Games** to play. The catalog, workshop and Wi-Fi update instructions below apply to Picco.

The reader aligns letters to the pixel grid. Moving through a list now sends smaller updates to the display. In **Settings → Display → Full refresh → Auto**, repeated changes in one area trigger a full refresh. The default stays at 10 changed frames.

Under **Settings → Display → Speed**, choose **Normal** (default) or **Fast** independently of Auto. **Fast** speeds up repeated arrow presses in menus. Single page turns take about the same time in both modes. If faint traces remain, choose **Refresh now**.

Tap **Power** above the side rocker to sleep. Tap again to return to the same screen. To shut down, hold **Power** for at least 1.5 seconds while awake, then release. For settings, press **Back** on Home and choose **Sections → Settings**.

## Connect Picco to your home library

[FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) + [FolioWake 0.3.10 or later](https://github.com/mak-alex/foliowake/releases/latest)

Add folders or ZIP + INPX archives to [FolioWake](https://github.com/mak-alex/foliowake). On your home Wi-Fi, choose **OPDS catalogs → Add FolioWake** on Picco. Enter the server address to read as a guest without a password. [Pair over HTTPS](https://github.com/mak-alex/folioink/wiki/EN-FolioWake) to save EPUB, FB2 or TXT books for a trip.

**Already have an OPDS password?** Set up [My catalog](docs/foliowake.md#my-catalog) with the feed URL ending in `/opds/v2` or `/opds`, username `foliowake` and the catalog password. Use `admin` only in the NAS web interface.

HTTP sends books and passwords unencrypted. Use it only on a trusted network. Picco does not send positions, bookmarks or notes back to FolioWake.

## Try it on a computer

The Picco simulator lets you read, play and write adventures offline without an account. The reader, keyboard, *Viy* and World Builder support English, Russian and Kazakh.

From the repository root in a graphical session, use Rust stable via rustup, Bash and Python 3. The desktop editor uses `cargo +stable` in offline mode, so fetch the dependencies once while online.

```sh
rustup toolchain install stable --profile minimal
rustup run stable cargo fetch --locked
./scripts/run-simulator tests/fixtures/sample.epub --home --language en
```

Click to tap, drag to swipe, or use the arrow keys, Enter and Esc. Press **Q** outside a text field to save and quit. The launchers default to Russian on a fresh profile. Change **Settings → Language** (**Настройки → Язык**) to save your choice. Select **Қазақша** for Kazakh or use `--language kk` for one launch. The book’s language stays unchanged.

| Try next | Command |
| --- | --- |
| Browse your books | `./scripts/run-simulator --home --library "$HOME/Documents"` |
| Open a specific book | `./scripts/run-simulator /path/to/book.fb2` |
| Try the bundled FictionBook archive | `./scripts/run-simulator tests/fixtures/russian.fb2.zip` |
| Play *Viy. The Black Book* | `./scripts/run-viy --language en` |
| Open World Builder in a browser | `./scripts/world-builder` |

See [simulator setup](docs/development.md#reader-and-simulator) for the Nix environment, state files and command-line tools.

## Reading and library

- **Books on the card.** Open `.epub`, `.fb2`, `.fb2.zip`, `.fbz`, `.txt` and Picco `.opub` (BFPE v3). For [large FB2 books](docs/navigation.md#fictionbook), you can start reading when the opening sections fit in the initial preview. The rest is indexed in the background.
- **[Home](docs/navigation.md#home-screen) and [library](docs/navigation.md#browsing-the-library).** Resume from the cover, check reading statistics or tap **Opened** for recent books. Search by title or author, sort by title, author or recent use, and browse authors, series, genres and folders. Series open in volume order.
- **[Picco 0.3.2 · Home layouts](docs/home.md#english).** Under **Settings → Home**, choose **Now reading**, **Shelf** or **Classic** (default). Adjust cover visibility, title length and the first two shortcuts.
- **Metadata.** Tap **ⓘ** to [edit genres](docs/navigation.md#editing-genres). You can [recover missing OPUB genres](docs/navigation.md#restoring-opub-genres) from original FB2 or EPUB files. The library menu also lets you [export an INPX catalog](docs/navigation.md#inpx-export).
- **[Typography](docs/typography.md#text-style).** Preview fonts, size, margins, spacing, hyphenation, stroke weight and edge darkness. Load fonts from the card. Russian text supports automatic hyphenation, and library search treats `е` and `ё` alike.
- **[Reading tools](docs/navigation.md#reading-controls).** Jump by chapter or percentage, preview footnotes, follow links and return, use [Focus reading](docs/navigation.md#focus-reading) or look up a word offline in [StarDict](docs/navigation.md#offline-dictionary-backend). Keep [named bookmarks](docs/navigation.md#bookmarks), highlights and [clippings](docs/navigation.md#saved-clippings). Show progress and battery charge in the status line, or the cover during sleep.
- **Optional networking.** Manage [OPDS 1.x and 2.0 catalogs](docs/catalogs.md#on-the-reader), search and download books over Wi-Fi. FolioInk requests localized catalogs and selects the matching language for multilingual OPDS 2 titles. [KOReader sync](docs/koreader-sync.md) shares positions manually or automatically on opening a book and before sleep. If both devices advanced, you choose which position to keep. A [Tailscale-compatible client](docs/device-network.md) can reach private services.

## Games and World Builder

*Viy. The Black Book* is a single-player mystery inspired by Nikolai Gogol. Choose one of three roles, question witnesses, trade and fight by initiative. Clues and witnesses vary between runs. Time advances with your actions, so you can study the map or your notes without spending a turn. There are 20 endings.

Open **Games → Workshop** to create a campaign or edit a copy of an FQST 3 game. Use **Hero → Game language** to change a game's language independently of the reader. Switch languages on the same turn when the module includes a translation. [Try the three-language version of Viy](https://github.com/mak-alex/folioink/wiki/EN-Games) with `./scripts/run-viy --language kk`.

<details>
<summary>Play Viy on Picco and translate a scene</summary>

| Play *Viy* | Translate a scene |
| :---: | :---: |
| [![The captain’s yard in Viy](site/screens/en/viy.png)](docs/navigation.md#games) | [![Original passage and English translation](site/screens/en/translations.png)](docs/game-languages.md) |

</details>

[![World Builder with the original scene, its translation and the game preview](site/screens/en/workshop.png)](docs/world-builder.md)

| Where to edit | How it works |
| --- | --- |
| On the reader | Edit, translate, check and playtest offline. Publish a copy before restarting to keep your draft. |
| From a phone or computer | On Picco choose **Games → Workshop → In a browser**, start the hotspot and follow the connection details on screen. Save JSON in the browser or publish a copy to the card. The hotspot closes after ten idle minutes. |
| On the desktop | Run `./scripts/world-builder`. Choose **Game text → Side by side** to translate in context. Import artwork, run a playtest and export the source ZIP or a playable `.fquest`. The server listens only on this computer. |

[Game shelf](docs/navigation.md#games) · Russian guides to [playing and writing campaigns](docs/adventures.md), [tactics](docs/adventures-tactics.md), [game languages](docs/game-languages.md) and [World Builder](docs/world-builder.md)

## On a Picco

[FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) uses four gray levels, Russian on a fresh profile and no Bluetooth. Choose **Настройки → Язык → English** to switch. The reader remembers your preference. This image, the update channel and the workshop hotspot still need testing on a physical Picco.

| Currently on the reader | How to install |
| --- | --- |
| Stock BOOX software | Follow the [backup and first installation guide](docs/install.md) before writing the application over USB. |
| [Version 0.2.0 or earlier](docs/install.md#updating) | Back up the card. Verify [folioink-setup.bin · v0.3.0](https://github.com/mak-alex/folioink/releases/tag/v0.3.0) and copy it to `/update/firmware.bin`. In **Settings → Firmware update**, confirm **0.2.99** and install. This temporary build lets you download FolioInk **0.3.2** over Wi-Fi. |
| [Temporary installer or FolioInk 0.3.0 and later](docs/install.md#update-over-wi-fi) | Connect Picco to power and Wi-Fi. Choose **Settings → Firmware update → Check for updates**. Verify the offered version and choose **Download**. After verification, choose **Install and restart**. At `Update complete`, tap **Restart**. |

**Move your library.** Copy books, `fonts/`, `games/` and the hidden `.saves/` folder from your backup into `/folioink/` at the root of the card. Set up Wi-Fi and network services again. [Migration details](docs/install.md#move-your-data).

**The game updates separately.** Copy the three-language [viy-black-book.fquest](https://github.com/mak-alex/folioink/releases/download/v0.3.2/viy-black-book.fquest) to `/folioink/games/` on the SD card. If you already have *Viy. The Black Book*, replace it under its existing filename. Two files with the same module ID and revision conflict. Keep `/folioink/.saves/` for your progress.

### Books and files

1. Choose **Settings → USB and network → USB storage → Connect**. [USB storage](docs/picco-firmware.md#usb-storage) exposes the whole card. Copy books under `/folioink/` and game packages directly into `/folioink/games/`. Keep `/folioink/.saves/` when moving cards.
2. Eject the drive on the computer. The library refreshes automatically. Existing books in other [card folders](docs/picco-firmware.md#sd-card-and-reading-state) open read-only. You can also [send books via local Wi-Fi](docs/picco-firmware.md#send-books-over-local-wi-fi).
3. After using a separate card reader, open **All books** and tap refresh. The first scan identifies each file. Later scans skip unchanged files. If you replaced a book and kept its size and timestamp, use **Verify all books**.

| While reading | Default action |
| --- | --- |
| Swipe up from the bottom edge | Home |
| Swipe right from the left edge | Back |
| Slide vertically along the left or right edge | Warmth on the left, brightness on the right |
| Tap the top right corner | Toggle a bookmark |
| Press a page button, tap either side below the corner or swipe horizontally away from the edges | Turn the page |
| Tap the middle | Reading controls, including font and light |
| Touch and hold | Frontlight controls |
| Side switch | Light on or off |
| Power button | Sleep or wake |

The [on-screen keyboard](docs/navigation.md#on-screen-keyboard) cycles through EN, KK and RU on Picco and in the simulator. In the Kazakh layout, the top row contains **Ә І Ғ Қ Ң Ү Ұ Ө Һ**. Tap **?123** for digits and punctuation. OPDS addresses and passwords start in Latin.

In menus, the page buttons move the selection, the power button selects, and holding a page button goes back. You can configure gestures, page buttons and screen orientation.

## Limits and development

- Picco lists up to 512 books and 128 games. FictionBook archives must contain one FB2 and need free space for expansion. EPUB supports reflowable text, images, lists and a subset of CSS. Fixed layouts and embedded fonts are unsupported. See [book formats and limits](docs/development.md#book-formats-and-limits).
- Upstream tested HTTPS updates on hardware and plain HTTP catalogs and sync locally and over a tailnet. Its HTTPS catalog and sync tests were on a computer. See [qualification](docs/qualification.md) for scope.
- [Architecture](docs/architecture.md) · [Building and testing](docs/development.md) · [Picco hardware and firmware](docs/picco-firmware.md) · [Diagnostics](docs/diagnostics.md)

## Credits and license

Thanks to the [eikopf/femto](https://github.com/eikopf/femto) contributors for the original Rust reader, firmware and simulator. They retain copyright in the original code. FolioInk contributors hold copyright in their changes. Both the original code and the changes are available under the [MIT license](LICENSE).

Bundled fonts and vendored libraries have their own [licenses](docs/licenses) and [dependency notes](docs/dependencies.md).
