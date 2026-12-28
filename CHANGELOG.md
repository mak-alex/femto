# Changelog

This log tracks user-facing changes in the [mak-alex fork](README.md).
The starting point is [eikopf/femto at `0abd775`](https://github.com/eikopf/femto/commit/0abd775b998f77c45ace6011b973cb72dee8e83a).
Earlier work and test reports are in the [upstream history](docs/status.md#upstream-history).

## Unreleased

- Browse [OPDS and FolioWake](docs/catalogs.md#on-the-reader) in the reader language. Development builds send `Accept-Language` and prefer matching OPDS 2 titles, author names and navigation labels.
- Select **Қазақша** in [Settings → Language](docs/navigation.md#language). The reader remembers the choice across restarts. Search by Kazakh genre names and enter Kazakh letters with the KK keyboard. Catalogs, network settings and the hotspot upload page follow the device language.
- Follow the illustrated Wiki in [English](https://github.com/mak-alex/femto/wiki/EN-Home), [Russian](https://github.com/mak-alex/femto/wiki/Home) or [Kazakh](https://github.com/mak-alex/femto/wiki/KK-Home).
- Explore the reader, games and [FolioWake](https://mak-alex.github.io/foliowake/#picco) on the [Femto website](https://mak-alex.github.io/femto/) in English, Russian and Kazakh, with localized screens and social previews.
- Play the development edition of *Viy. The Black Book* in Kazakh, Russian or English. [Change the game language](docs/game-languages.md) without losing a roll or saved progress. Both [workshops](docs/world-builder.md) can edit two translations of the same original, with independent review queues. The v0.2.0 download remains bilingual.
- Tap a [footnote](docs/navigation.md#quick-footnotes) in FB2, FB2.ZIP, EPUB or OPUB and page through its text without leaving the reading page. Compatible FolioWake servers also supply notes for online chapters.
- Add a [FolioWake home server](docs/foliowake.md#english) alongside OPDS sources. Browse, search, filter and read text online chapter by chapter as a guest.
- Pair once with a compatible FolioWake server by checking its certificate fingerprint. The reader remembers the device profile and offers author and series indexes, favorites and offline downloads of EPUB, FB2 and TXT books.

## [0.2.0](https://github.com/mak-alex/femto/releases/tag/v0.2.0) · 2026-12-28

First release of the mak-alex fork for the BOOX Picco. The firmware uses four gray levels, Russian on a fresh profile and no Bluetooth. The [release assets](https://github.com/mak-alex/femto/releases/tag/v0.2.0) include the firmware image, its manifest and a separate bilingual *Viy. The Black Book* adventure.

### Reading and the library

- Open FB2, single-book FB2.ZIP and FBZ archives, and Picco OPUB files in BFPE v3 format. Plain text now supports Windows-1251 and UTF-16 with a byte-order mark. See [formats and limits](docs/development.md#book-formats-and-limits).
- Start reading large [FictionBook](docs/navigation.md#fictionbook) files from complete sections near the beginning while a worker builds the rest of the index. Picco can reuse the last expanded archive on the SD card.
- Browse [authors, series and genres](docs/navigation.md#authors-series-and-genres). Combine series and genre filters, search in Cyrillic and sort by title, author or recent reads. A selected series opens in volume order, including fractional and Roman numbers.
- Edit genres, restore missing OPUB genres from a sidecar file, and [export a snapshot to INPX](docs/navigation.md#inpx-export). Routine scans reuse the metadata cache.
- Resume from the [Home screen](docs/navigation.md#home-screen) with a cover, chapter, reading progress and library counters. Open text, light, contents and bookmarks directly from the reading page.
- Swipe up from the bottom edge for Home or right from the left edge for Back. Vertical swipes adjust warmth on the left and brightness on the right. Tap the upper right corner to toggle a bookmark.
- Follow text one line at a time in [Focus reading](docs/navigation.md#focus-reading), or name bookmarks using the Cyrillic and Latin keyboard.

### Languages and adventures

- Switch between English and Russian in **Settings → Language**. The reader remembers the choice. [Russian hyphenation](docs/typography.md#text-style) follows the book language independently.
- Load turn-based adventures from `games/*.fquest`. The Rust engine supports skill checks, conversations, trade, initiative, companions, factions and events that react to player actions. Inspecting the map or inventory costs no game time.
- Try [Viy · The Black Book](docs/adventures.md) with three roles, a mystery that changes between runs and 20 endings. The module includes English translations for 863 Russian phrases. Change the [language of one game](docs/game-languages.md) and resume the same turn.
- Create or edit FQST 3 campaigns in the on-reader [World Builder](docs/world-builder.md). Compare source and translation, locate missing phrases, review changed lines, playtest a draft and publish a separate copy.
- Edit from a browser through the reader's temporary Wi-Fi hotspot. Save a JSON draft even if the connection drops. The desktop editor also imports artwork, exports ZIP projects and runs automated playthroughs.

### Catalogs, transfers and device behavior

- Manage multiple [OPDS 1.x and 2.0 sources](docs/catalogs.md#on-the-reader) on the reader. Direct downloads now include FB2, FB2.ZIP and TXT alongside EPUB when offered by the catalog.
- Mount the [entire SD card over USB](docs/picco-firmware.md#usb-storage) or [send books over local Wi-Fi](docs/picco-firmware.md#send-books-over-local-wi-fi) from a browser. Eject the USB drive before returning card ownership to the reader.
- Choose a network from the scan results and enter credentials with the on-screen keyboard. The book receiver and World Builder use separate hotspot sessions.
- Clear wake sources left by idle light sleep before arming the power button for deep sleep. This addresses unintended timer wakes after putting the reader to sleep.

### Compatibility and upgrades

- The online updater now checks [mak-alex/femto releases](https://github.com/mak-alex/femto/releases/latest). Earlier builds check `eikopf/femto` and require [one manual update](docs/install.md#updating) to switch channels. Start from the [backup procedure](docs/install.md) if the reader still runs stock BOOX software.
- Picco currently lists up to 512 books and 128 game modules. Allow space for one expanded FB2 archive. Its cache contains readable book text.
- Keep `femto/.saves/` with the games when moving cards. The engine still plays earlier FQST formats. The editors work with version 3. Changes to translations alone keep existing saves compatible. Changes to the original world can invalidate a save.
- The [verification summary](docs/status.md#fork-status) distinguishes host checks from tests still needed on Picco.
