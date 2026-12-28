# Femto for BOOX Picco

**English** · [Русский](README.ru.md) · [Қазақша](README.kk.md) · [Wiki](https://github.com/mak-alex/femto/wiki/EN-Home) · **[Explore Femto](https://mak-alex.github.io/femto/)** · [Download](https://github.com/mak-alex/femto/releases/latest) · [Screenshots](docs/screenshots/README.md) · [Changelog](CHANGELOG.md) · [Build guide](docs/development.md)

Read your own books, play a turn-based adventure and write the next one. Femto runs on the pocket-sized BOOX Picco and in a desktop simulator. Your library and game saves work offline without an account.

> **Femto + [FolioWake](https://github.com/mak-alex/foliowake)** · [Explore the home server](https://mak-alex.github.io/foliowake/#picco)
>
> Keep your collection on a home server. On Picco, open **OPDS catalogs → Add FolioWake** to search the collection and start reading over Wi-Fi. Tap an underlined note to read it in place. Pair once to save books for a trip. [Connect the two apps](docs/foliowake.md#english).
>
> **Versions.** Femto 0.2.0 supports standard OPDS catalogs. The native FolioWake source and pop-up notes are in the development build. FolioWake 0.3.7 supports guest reading. Pairing and online notes require the updated server.

This fork builds on [eikopf/femto](https://github.com/eikopf/femto), an open-source reader written in Rust. It expands the library with FictionBook and Picco OPUB, adds English, Russian and Kazakh controls, and brings a game engine and a campaign editor to the reader.

**The screenshots show the development build.** It adds Kazakh to the reader, the keyboard, *Viy* and both editions of World Builder. The 0.2.0 firmware and game release include English and Russian.

| Resume reading | Browse by author | Play *Viy* | Translate a scene |
| :---: | :---: | :---: | :---: |
| [![Home with reading progress and shortcuts](site/screens/en/home.png)](docs/navigation.md#home-screen) | [![Books on the SD card](site/screens/en/library.png)](docs/navigation.md#browsing-the-library) | [![The captain’s yard in Viy](site/screens/en/viy.png)](docs/navigation.md#games) | [![Original passage and English translation](site/screens/en/translations.png)](docs/game-languages.md) |

> [!WARNING]
> **Experimental firmware.** Try the desktop simulator first. Installing Femto replaces the stock reading application. Check the partition layout and verify a full backup of your own Picco before writing anything. The [restore procedure](docs/install.md#returning-to-the-stock-firmware) remains unverified.

## Try it on a computer

From the repository root in a graphical session, use Rust stable via rustup, Bash and Python 3. The desktop editor uses `cargo +stable` in offline mode, so fetch the dependencies once while online.

```sh
rustup toolchain install stable --profile minimal
rustup run stable cargo fetch --locked
./scripts/run-simulator tests/fixtures/sample.epub --home --language en
```

Click to tap, drag to swipe, or use the arrow keys, Enter and Esc. Press **Q** outside a text field to save and quit. The launchers default to Russian on a fresh profile. Change **Settings → Language** (**Настройки → Язык**) to save your choice. In development builds, select **Қазақша** for Kazakh or use `--language kk` for one launch. The book’s language stays unchanged.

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
- **Metadata.** Tap **ⓘ** to [edit genres](docs/navigation.md#editing-genres). You can [recover missing OPUB genres](docs/navigation.md#restoring-opub-genres) from original FB2 or EPUB files. The library menu also lets you [export an INPX catalog](docs/navigation.md#inpx-export).
- **[Typography](docs/typography.md#text-style).** Preview fonts, size, margins, spacing, hyphenation, stroke weight and edge darkness. Load fonts from the card. Russian text supports automatic hyphenation, and library search treats `е` and `ё` alike.
- **[Reading tools](docs/navigation.md#reading-controls).** Jump by chapter or percentage, preview footnotes, follow links and return, use [Focus reading](docs/navigation.md#focus-reading) or look up a word offline in [StarDict](docs/navigation.md#offline-dictionary-backend). Keep [named bookmarks](docs/navigation.md#bookmarks), highlights and [clippings](docs/navigation.md#saved-clippings). Show progress and battery charge in the status line, or the cover during sleep.
- **Optional networking.** Manage [OPDS 1.x and 2.0 catalogs](docs/catalogs.md#on-the-reader), search and download books over Wi-Fi. Development builds request localized catalogs and select the matching language for multilingual OPDS 2 titles. [KOReader sync](docs/koreader-sync.md) shares positions manually or automatically on opening a book and before sleep. If both devices advanced, you choose which position to keep. A [Tailscale-compatible client](docs/device-network.md) can reach private services.

## Games and World Builder

*Viy. The Black Book* is a single-player mystery inspired by Nikolai Gogol. Choose one of three roles, question witnesses, trade and fight by initiative. Clues and witnesses vary between runs. Time advances with your actions, so you can study the map or your notes without spending a turn. There are 20 endings.

Open **Games → Workshop** to create a campaign or edit a copy of an FQST 3 game. Use **Hero → Game language** to change a game's language independently of the reader. Switch languages on the same turn when the module includes a translation. [Try the three-language version of Viy](https://github.com/mak-alex/femto/wiki/EN-Games) with `./scripts/run-viy --language kk`.

[![World Builder with the original scene, its translation and the game preview](site/screens/en/workshop.png)](docs/world-builder.md)

| Where to edit | How it works |
| --- | --- |
| On the reader | Edit, translate, check and playtest offline. Publish a copy before restarting to keep your draft. |
| From a phone or computer | On Picco choose **Games → Workshop → In a browser**, start the hotspot and follow the connection details on screen. Save JSON in the browser or publish a copy to the card. The hotspot closes after ten idle minutes. |
| On the desktop | Run `./scripts/world-builder`. Choose **Game text → Side by side** to translate in context. Import artwork, run a playtest and export the source ZIP or a playable `.fquest`. The server listens only on this computer. |

[Game shelf](docs/navigation.md#games) · Russian guides to [playing and writing campaigns](docs/adventures.md), [tactics](docs/adventures-tactics.md), [game languages](docs/game-languages.md) and [World Builder](docs/world-builder.md)

## On a Picco

The [first release of this fork](https://github.com/mak-alex/femto/releases/tag/v0.2.0) uses four gray levels, Russian by default and no Bluetooth. Choose **Настройки → Язык → English** to change the language. A saved preference takes priority. This image, the new update channel and the workshop hotspot still need testing on a physical Picco.

| Currently on the reader | How to install |
| --- | --- |
| Stock BOOX software | Follow the [backup and first installation guide](docs/install.md) before writing the application over USB. |
| Original Femto or a development build of this fork before v0.2.0 | The old updater checks `eikopf/femto`. [Install the fork once from the SD card](docs/install.md#updating) using `femto-picco.bin` from [mak-alex/femto](https://github.com/mak-alex/femto/releases/latest). |
| This fork from v0.2.0 onward | Connect to Wi-Fi and use **Settings → Firmware update → Check for updates**. Download and installation are separate choices. |

**Add an adventure.** Copy [viy-black-book.fquest](https://github.com/mak-alex/femto/releases/download/v0.2.0/viy-black-book.fquest) to `/femto/games/` on the SD card. If you already have *Viy. The Black Book*, replace it under its existing filename. Two files with the same module ID and revision conflict. Keep `/femto/.saves/` for your progress.

### Books and files

1. Choose **Settings → USB and network → USB storage → Connect**. [USB storage](docs/picco-firmware.md#usb-storage) exposes the whole card. Copy books under `/femto/` and game packages directly into `/femto/games/`. Keep `/femto/.saves/` when moving cards.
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

The [on-screen keyboard](docs/navigation.md#on-screen-keyboard) cycles through EN, KK and RU in development builds. In the Kazakh layout, the top row contains **Ә І Ғ Қ Ң Ү Ұ Ө Һ**. Tap **?123** for digits and punctuation. OPDS addresses and passwords start in Latin.

In menus, the page buttons move the selection, the power button selects, and holding a page button goes back. You can configure gestures, page buttons and screen orientation.

## Limits and development

- Picco lists up to 512 books and 128 games. FictionBook archives must contain one FB2 and need free space for expansion. EPUB supports reflowable text, images, lists and a subset of CSS. Fixed layouts and embedded fonts are unsupported. See [book formats and limits](docs/development.md#book-formats-and-limits).
- Upstream tested HTTPS updates on hardware and plain HTTP catalogs and sync locally and over a tailnet. Its HTTPS catalog and sync tests were on a computer. See [qualification](docs/qualification.md) for scope.
- [Architecture](docs/architecture.md) · [Building and testing](docs/development.md) · [Picco hardware and firmware](docs/picco-firmware.md) · [Diagnostics](docs/diagnostics.md)

## Credits and license

Thanks to the [Femto contributors](https://github.com/eikopf/femto) for the original reader, firmware and simulator. This fork retains the [MIT license](LICENSE). Bundled fonts and vendored libraries have their own [licenses](docs/licenses) and [dependency notes](docs/dependencies.md).
