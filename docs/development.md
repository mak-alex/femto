# Build and run

Run these commands from the repository root. For a desktop trial, use Bash, Rustup with stable Cargo, Python 3 and a graphical session. Linux needs the C toolchain and window-system development libraries used by `minifb`. To use the project's pinned development environment, enter

```sh
nix-shell
```

`shell.nix` and the development shell in `flake.nix` use the same pinned nixpkgs revision. Examples with `cargo +stable` specifically use the Rustup proxy. The reader and firmware have separate Cargo lockfiles. The desktop exercises below do not require a connected Picco.

| Goal | Start here |
| --- | --- |
| Read the bundled FB2 or test a library | [Reader and simulator](#reader-and-simulator) |
| Play, translate or edit the sample adventure | [Games and World Builder](#games-and-world-builder) |
| Test the reader's web editor locally | [Picco workshop harness](#test-the-picco-workshop-in-a-browser) |
| Check a change | [Validation](#validation) and [campaign checks](#campaign-checks) |
| Build an application image | [Firmware](#firmware) |
| Preview the public website | [GitHub Pages](#github-pages) |

## Reader and simulator

To preview a book with Russian menus and a Cyrillic keyboard, run the launcher from a graphical session. If Rustup is on the path, the launcher locates Cargo and rustc in its installed stable toolchain. With a minimal Rustup installation, install that toolchain once with `rustup toolchain install stable --profile minimal`.

```sh
./scripts/run-simulator tests/fixtures/russian.fb2.zip
./scripts/run-simulator --library "$HOME/Documents"
./scripts/run-simulator --home --library "$HOME/Documents/picco"
./scripts/run-simulator tests/fixtures/sample.epub --language en
```

With no explicit book, the launcher looks under `--library` (default `output/books`). It tries loose FB2 first, followed by `.fb2.zip`, `.fbz`, `.epub`, `.opub` and `.txt`, and falls back to the sample EPUB. It loads DejaVu Serif and DejaVu Sans.

Add `--home` to open the [Home screen](navigation.md#home-screen) after loading the book. Without this option, the simulator starts on the reading page. When using the launcher with an explicit book, put the book first, as in `./scripts/run-simulator tests/fixtures/russian.fb2.zip --home`. For the bare simulator binary, also supply `--library DIRECTORY` to enable the portrait Home layout. On each launch with a library directory, the simulator loads any cached index and checks for new, changed and removed books in the background. The scan pauses while you edit or view book details. To refresh manually, choose All books (Все книги) on Home and tap the refresh icon.

When another window holds the state lock, `--separate-state-if-busy` lets this launcher use the first free numbered state file (`output/simulator-2.json`, then `simulator-3.json`, and so on). Each file has its own page indexes, settings and reading positions. The launcher prints the alternate filename. Direct simulator invocations default to English and exclusive use of the requested state file.

The CLI can inspect a book, search a directory or render a page. The `library` command scans files directly and prints matching metadata as JSON, with diagnostics on standard error.

```sh
cargo run --locked -- inspect tests/fixtures/sample.epub
cargo run --locked -- library output/books --search "фэнтези"
cargo run --locked -- render tests/fixtures/sample.epub \
  --font tests/fixtures/DejaVuSerif.ttf \
  --fallback-font tests/fixtures/DejaVuSans.ttf \
  --output output/sample
```

Open the native simulator in a graphical session:

```sh
cargo run --locked --features desktop --bin folioink-simulator -- \
  tests/fixtures/sample.epub --font tests/fixtures/DejaVuSerif.ttf \
  --fallback-font tests/fixtures/DejaVuSans.ttf
```

Click the middle of the page or press Tab, Escape or Enter to open the [reading controls](navigation.md#reading-controls). In portrait with a library, click the house in the upper left for Home. Use the arrows to move the selection and Enter to activate it. Tab or Escape goes back in a menu. Click the left or right third of the page or use the arrows to turn pages. In [Focus reading](navigation.md#focus-reading) these controls move one line at a time. B adds or removes a bookmark while reading. In a text field, Enter submits and Backspace deletes the last character. Q outside a text field saves and exits.

State defaults to `output/simulator.json` for books and `output/simulator-games.json` for the `--games` shortcut. Set `--state PATH` to isolate a session. `--library DIRECTORY` enables library browsing. The simulator shares the reader controls with the firmware. Physical e-paper waveforms, ghosting and contrast require a device.

For a terminal preview, use `read` with the same book and font arguments. It writes `output/display.png`; standard-input commands `n`, `p`, `b`, `+`, `-`, and `q` turn pages, toggle bookmarks, change font size, and exit. State defaults to `output/reader.json`. Each command's `--help` lists its options.

[Typography](typography.md) covers font and raster controls. [Navigation](navigation.md) covers reading positions, links, dictionaries, highlights, clippings, and the library cache.

## Games and World Builder

Run `./scripts/run-viy` to build **Viy · The Black Book** and open [Games](navigation.md#games). Select the game, choose a role and make a decision. Enter confirms a selection and Escape goes back. To try the native editor, open **Games → Workshop**. The [campaign guide](adventures.md) and [tactics guide](adventures-tactics.md) are in Russian.

| Command or folder | Purpose |
| --- | --- |
| `./scripts/run-viy` | Rebuild the sample under `output/viy-v3/games/` and use `output/viy-v3/reader.json`. |
| `./scripts/run-viy --v2` | Run the earlier **Three Nights** campaign with its own library in `output/viy/`. |
| `./scripts/run-simulator --games --library DIRECTORY` | Open an existing library. Use the directory containing `games/` as the root. |
| `games/*.fquest` | Playable modules in a library. Picco uses `/folioink/games/` on the card. |
| `.saves/` | Game saves and language preferences relative to that library. Windows sharing a library also share these files, even with separate reader state files. |

To open the full browser editor, first populate Cargo's cache. The Python server runs `cargo +stable build --offline` for the Rust game engine at startup.

```sh
cargo +stable build --locked -p folioink-rpg --example builder
./scripts/world-builder --state output/viy-v3/reader.json
```

The server listens on loopback and opens the sample project in a new tab. Keep the printed session URL private. Use **Save → ZIP** to keep the editable source and illustrations together, or **Build** to download a playable module. Save work before reloading or closing the tab. The editor's automatic interface language follows the chosen simulator profile. The game can have its own [language preference](game-languages.md).

To start from editable files, generate a **fresh** working copy once. Running the generator again at the same path replaces the JSON and bundled artwork.

```sh
python3 -B crates/folioink-rpg/examples/viy-v3/build.py output/story/example.fquest --json output/story/world.json
./scripts/world-builder output/story/world.json
```

After editing the files on disk, repack the project and run it in a separate test library.

```sh
python3 -B crates/folioink-rpg/pack.py output/story/world.json output/story/library/games/story.fquest
./scripts/run-simulator --games --library output/story/library --state output/story/reader.json
```

Keep your source JSON and `art/` directory outside the sample launcher's output path. The [World Builder guide](world-builder.md) covers browser downloads, paired translation fields, review flags, playtests and publishing to the card.

### Test the Picco workshop in a browser

On a Unix host, point the firmware HTTP handler at a disposable directory. This tests the reader's embedded HTML, JavaScript and Rust file operations without using a radio or a real SD card.

```sh
card=$(mktemp -d)
mkdir -p "$card/games"
cp "crates/folioink-rpg/tests/fixtures/Вий — Чёрная книга.fquest" "$card/games/"
cargo +stable run --locked -p folioink-rpg --example web-workshop -- "$card" en
```

Open the printed loopback address. Select **Viy** (the title may appear in Russian), choose **Side by side**, edit a translation, then choose **Check → Publish → Create copy**. Open **Games** and confirm a numbered copy appears alongside the original. Press Ctrl+C to stop the server. To play the new copy, run `./scripts/run-simulator --games --library "$card" --state "$card/reader.json"` from the same shell.

Use `ru` in place of `en` to check Russian defaults. The harness expires after ten idle minutes. On a physical reader use **Games → Workshop → In a browser** and join the network shown on the device. The reader's browser mode publishes copies to the card. The desktop editor handles artwork imports and browser playtests.

## Book formats and limits

The simulator, CLI and firmware use the same local book readers. Filename matching ignores ASCII case.

| File | How the reader opens it |
| --- | --- |
| `.epub` | Reflowable EPUB. A single XHTML chapter can be up to 2 MiB on the host or 1 MiB on Picco. |
| `.fb2` | UTF-8 by default. An XML declaration can select Windows-1251 or another supported ASCII-compatible encoding. Section titles supply the contents. Internal links can open notes. Images and covers are decoded on demand. |
| `.fb2.zip`, `.fbz` | A ZIP with up to 2,048 entries, exactly one of them an `.fb2`. Picco needs a writable card with space for the unpacked book and can [reuse one expanded archive](picco-firmware.md#sd-card-and-reading-state). |
| `.opub` | Picco converter format BFPE v3, up to 128 MiB. FolioInk reads the embedded chapter and paragraph tables, then loads text and images on demand. Other OPUB variants are unsupported. |
| `.txt` | UTF-8 by default. A byte-order mark selects UTF-16LE or UTF-16BE. An unmarked file that fails UTF-8 validation is retried as Windows-1251. Blank lines separate paragraphs. |

Opening an FB2 or TXT file scans it to build an index of byte ranges. FB2 starts a new range at a section or, in long sections, at a block boundary after 96 KiB. The maximum range is 1 MiB. Ordinary XML tokens have a 256 KiB limit. The index skips embedded binary data and records its location. FB2 tables flow as individual cells. TXT uses windows of at most 32 KiB and prefers paragraph boundaries. Both formats allow up to 128 MiB of source data and 4,096 ranges. Books with many short sections can reach the range limit first. These are input limits. Page layout, fonts and images also need working memory.

The simulator and Picco can start a [large FB2](navigation.md#fictionbook) from a 192 KiB prefix after identifying the file. A worker builds the complete section index and, for ZIPs, writes the expanded XML to disk. A desktop session uses a temporary file. Direct `Document::open` and library verification use the synchronous opener.

OPUB directories and the resulting list of reading sections each allow up to 4,096 entries. For chapters larger than 192 KiB, the reader consults paragraph boundaries at open time to split the chapter near 128 KiB intervals. Each chapter’s combined paragraph and run tables must fit in 256 KiB, and each section’s text and other records must fit in a separate 256 KiB read. The metadata limit is 16 KiB.

Book language and menu language are independent. FB2 uses the declared book language when available. The reader samples TXT and unlabelled FB2 for Russian letters. To override detection, open [Text style](typography.md#text-style) and cycle Hyphenation to Russian (Шрифт → Переносы → русский). The Russian keyboard cycles through lowercase and uppercase Cyrillic, Latin and symbols.

### Prepare one large FB2 archive on the computer

Use the following command with a local staging directory when preparing a new card. It writes a disposable copy of the expanded book with a validated section index and checksums for 32 KiB blocks at `staging/folioink/.index/last-fb2.cache`. It refuses to replace any existing file.

```sh
cargo +stable run --locked -p folioink-reader --example prepare-picco-archive -- book.fb2.zip staging/folioink
```

Keep the original archive in the card’s `folioink` directory alongside the hidden `.index` directory. Renaming the archive is fine. Repacking it changes its content ID. On a cache hit Picco checks the index up front and verifies the XML blocks it needs as you read. The extra copy saves decompression and XML indexing on the device. The first catalog scan still reads the original archive to calculate its content ID.


## Validation

Document each change alongside the code. Keep the [changelog](../CHANGELOG.md), [English README](../README.md), [Russian README](../README.ru.md), [Kazakh README](../README.kk.md) and relevant guides current. When the [FolioWake integration](foliowake.md) changes, update the documentation, changelogs and cross-links in both FolioInk and [FolioWake](https://github.com/mak-alex/foliowake). Clearly label features that require development builds and state which versions have shipped.

For a desktop change, run the workspace suite with the simulator and catalog features enabled. Some tests open loopback sockets. A library sweep and external interoperability tests have their own prerequisites and are skipped by default.

```sh
cargo +stable test --locked --workspace --features desktop,folioink-catalog/tailnet
```

Run the campaign checks below for changes to the game, packer or editor. For broader coverage the repository also provides

```sh
./scripts/check
./scripts/check-simulator
./scripts/check-headscale
```

`check` runs formatting, compilation, Clippy, Rust tests, and firmware host checks. It enters `nix-shell` if Cargo is unavailable.

`check-simulator` starts a private Xvfb display, exercises native input and persistence, and captures results under `output/simulator-smoke`. It does not interact with the user's desktop. Wayland runtime remains unqualified.

`check-headscale` starts a temporary local Headscale server and official Tailscale userspace peer. It exercises authenticated control, direct and relay traffic, TLS and catalogs. It does not use the system Tailscale daemon or install a kernel VPN. [Independent qualification](headscale-qualification.md) records the fixture's scope and separate migration mode.

`./scripts/check-kosync` uses rootless Podman to run the protocol, CLI and native menu fixtures against a disposable official KOReader server. The native fixture runs on a private Xvfb display. The CLI-only Headscale fixture also uses that server behind its official Tailscale peer. [KOReader sync](koreader-sync.md) covers configuration, commands and the independent position checks.

### Campaign checks

The campaign replay prints ending IDs, so the output contains spoilers. The runner uses a private library and reloads the final save on every route. With the default Cargo target directory, run

```sh
cargo +stable test --locked -p folioink-rpg
cargo +stable test --locked -p folioink-reader --lib ui::workshop::
cargo +stable test --locked -p folioink-rpg --example web-workshop
cargo +stable build --locked -p folioink-rpg --example builder --example play
python3 -B -m unittest discover -s crates/folioink-rpg/tests -p test_pack.py
python3 -B -m unittest discover -s tools/world-builder
python3 -B crates/folioink-rpg/examples/viy-v3/check_routes.py
```

By default the route check reads the packaged Viy fixture. To test a freshly generated campaign, pass the play executable and package path to the script. The reference campaign has 20 reachable endings.

```sh
python3 -B crates/folioink-rpg/examples/viy-v3/build.py output/replay/games/viy.fquest
python3 -B crates/folioink-rpg/examples/viy-v3/check_routes.py target/debug/examples/play output/replay/games/viy.fquest
```

For browser regression tests, install Playwright and Chromium in your development environment. Start `./scripts/world-builder --no-open`, then run `node tools/world-builder/smoke.cjs "$URL"` in a second terminal with `URL` set to the printed loopback address. The test writes screenshots and exports under `target/world-builder-smoke/`. The [gallery](screenshots/README.md) shows selected screens. Keep test profiles, personal books, saves, browser session addresses and device backups out of commits.

### Library refresh timings

These host measurements from 2026-12-27 time the scanner directly. Each run started with an empty FolioInk cache, refreshed the same folder twice, loaded the saved index and then verified every book. The operating system could cache filesystem reads. The test called `step_for` with a five-millisecond hashing budget and no delay between calls.

| Books | First refresh | Unchanged refresh | Load index only | Verify all books |
| --- | ---: | ---: | ---: | ---: |
| 359 FB2 files | 226.307 ms | 3.457 ms | 1.389 ms | 686.234 ms |
| 12 FB2.ZIP omnibuses | 43.921 ms | 0.168 ms | 0.089 ms | 678.659 ms |

The first refresh obtained metadata from FB2 previews for every book. The second reused all entries. Verification parsed each previewed book fully and found identical catalog metadata in all 371 cases. The timings exclude menu rendering, page layout and Picco SD card access. [Cache behavior](navigation.md#persistent-library-metadata-cache) explains when to use each operation.

### Library sweep

`crates/folioink-reader/tests/library_sweep.rs` opens every supported book directly in a directory, lays out each chapter page by page and attempts to decode the cover. It needs a library, so the routine checks skip it.

```sh
FOLIOINK_SWEEP_DIR=/path/to/books cargo test --release -p folioink-reader --test library_sweep -- --ignored --nocapture
```

A host sweep on 2026-12-27 laid out 485,181 pages across all 389 books. The 359 FB2 files produced 300,101 pages, 12 FB2 archives produced 172,597, 12 EPUBs produced 12,471 and six TXT files produced 12. The sweep logged 75 chapter warnings and refused five covers because of their dimensions. The largest archived FB2 unpacked to 27,309,449 bytes. Its 22,938 pages took 7.64 seconds to lay out with DejaVu Serif and the default layout settings. Peak resident memory for that test process was 7,120 KiB. These desktop figures exclude page rasterization and temporary disk usage.

Run on 2026-11-24 over the 110 EPUBs of one personal library, it first failed on 11 books. A second pass, which opened each book through the reader's controller, turned sixty pages, went to three places and drew the sleep page, found three more. All are fixed:

| Books | Failure | Fix |
| --- | --- | --- |
| 6 | HTML named entities such as `&nbsp;` in XHTML: the chapter did not parse | `quick-xml`'s `escape-html` feature |
| 5 | A chapter produced more than 16,384 parser events | Events have their own limit of 131,072; what a chapter keeps is still limited to 16,384 blocks, and now 32,768 spans |
| 3 | A navigation document over 128 KiB: the book did not open | 512 KiB |
| 2 | A line break after the `mimetype` entry: the book did not open | Trailing whitespace accepted |
| 2 | More than 256 archive entries: files past the limit were not found | 2,048 entries |
| 1 | A chapter source over 512 KiB | 1 MiB |
| 1 | A package file with an `opf:` prefix on every element: the book had no chapters, which the sweep at first counted as passing | Spine element names compared without their prefix |
| 1 | 419 spine items: the last 163 chapters were dropped without notice | 2,048 spine items |
| 2 | A title too long for the text sleep page when the cover cannot be shown: on the Picco that refuses to sleep | The title and author are wrapped and cut |

Some books failed for more than one reason. All 110 now pass on the host, with 5,810 chapters and 139,680 pages; the slowest chapter took 0.4 seconds there. Before the spine fixes the library had 5,146 chapters, of which the largest kept 3,116 blocks, 448 KiB of text and 6,285 spans. None of this was run on the Picco, where the larger limits also mean larger allocations: a chapter near them may exhaust memory where it was refused before.

Images inside the same books, counted by loading every chapter and rendering all 135,163 pages: 3,036 are shown and 1,194 are left out, of which 951 exceed the one megapixel a page image may have, 160 are GIF, 73 are SVG, 7 exceed 2 MiB encoded and 3 are missing from their archive. Sixty-seven of the 110 books have at least one image left out, often the cover page inside the book. Showing larger images on a page needs their decoding time measured on the Picco first, since a page is rendered in the event loop.

Covers in the same library: 106 books name one, and 98 decode on the host within the limits for an image decoded alone (`image::Limits::ALONE`). Of those, 55 are within the one megapixel a page image may have, which was the limit before; 21 are between one and 2.8 megapixels; and 22 are larger. Seven of the eight refused are progressive JPEGs over one megapixel, which need memory for every coefficient at once, or exceed four megapixels; one is in a format other than PNG and JPEG. The Picco has less memory than the limit allows for and refuses a cover it has no room for; with about 3.7 MiB in its largest free block while reading, that is expected above roughly 2.8 megapixels. This was not measured on the device.

## Firmware

```sh
./scripts/build-picco
FOLIOINK_PICCO_GRAYSCALE=0 ./scripts/build-picco
FOLIOINK_PICCO_RUSSIAN=1 ./scripts/build-picco
```

The default build renders four gray levels and writes `output/picco-grayscale`. `FOLIOINK_PICCO_GRAYSCALE=0` selects the one-bit build in `output/picco`. `FOLIOINK_PICCO_RUSSIAN=1` adds `-ru` to the output directory, embeds DejaVu Serif in place of Libron and defaults to Russian on first run. Both builds offer [English and Russian menus](navigation.md#language). The saved selection takes precedence over the default. Messages from external services or lower-level drivers may remain in their original language.

| File under the build output directory | Use |
| --- | --- |
| `folioink-picco.bin` | Application image for the Picco application slot |
| `folioink-picco.json` | Manifest with image length, SHA-256, target and build variant |
| `folioink-picco.elf` and `folioink-picco.debug.elf` | Stripped ELF and debugging symbols for this build |

Keep the manifest with its corresponding image. The firmware embeds the workshop files from `tools/world-builder/` at compile time. Rebuild after changing its HTML, CSS or JavaScript to test those changes on Picco. The desktop editor reads those files from the checkout.

Follow the [installation and backup steps](install.md) before using `./scripts/picco-flash`. This writes the default image, or the image given as its argument, to the application slot of a connected Picco. For the Russian grayscale build, pass `output/picco-grayscale-ru/folioink-picco.bin` explicitly. A Picco that already runs FolioInk is updated with `./scripts/picco-update` or from its SD card. See [Updates](picco-firmware.md#updates).

**Update channel.** From FolioInk 0.3.0 the [updater](../firmware/picco/src/update/release.rs) checks [mak-alex/folioink](https://github.com/mak-alex/folioink/releases/latest). For 0.2.0 and earlier, [start with the temporary 0.2.99 SD installer](install.md#updating) and download 0.3.0 over Wi-Fi. The public image is the Russian-default grayscale build without Bluetooth. OTA replaces the entire application, including build options. To keep custom options, build your own upgrade. [Picco firmware](picco-firmware.md) describes variants, device configuration, toolchain pins and recovery requirements. The [verification summary](status.md#folioink-status) lists hardware checks still needed.

[Qualification](qualification.md) distinguishes implementation from verified behavior. [Status history](status.md) and evidence files identify the source tested at each checkpoint. [Network diagnostics](diagnostics.md) describes counters and device logging.

### Test the Picco upload handler

Run the HTTP parser and file-handling tests without a board or network connection.

```sh
python3 -m unittest discover -s tests/firmware -p test_transfer.py
```

The harness compiles `firmware/picco/src/transfer.rs` with host Rust. It covers fragmented requests, Cyrillic filenames, cancellation, incomplete bodies, duplicates, rejected paths and request limits. The embedded page in `transfer.html` sends raw file bytes in a same-origin PUT to `/book`. The receiver streams in 8 KiB chunks and publishes the temporary file after a successful sync. The listener binds to the access point's own IPv4 address for a ten-minute session.

For the hardware check, follow [Send books over local Wi-Fi](picco-firmware.md#send-books-over-local-wi-fi). Check that a duplicate is refused and the previous Wi-Fi setting returns after closing. USB framebuffer capture is unavailable during the session to keep the displayed password out of diagnostics.

For USB storage changes, run `firmware/picco/tests/msc/run` with a host C compiler. It exercises TinyUSB against a simulated card. See [USB storage](picco-firmware.md#usb-storage) for the physical ejection procedure.

## GitHub Pages

The [FolioInk website](https://mak-alex.github.io/folioink/) uses Node.js 24 and Python 3 in CI. The page renderer and link checks work offline with no package installation. Staging the USB installer requires either GitHub Releases access or local copies of the pinned assets.

```sh
node site/build.mjs
node scripts/prepare-site-release.mjs
FOLIOINK_TEST_SITE_RELEASE=1 node --test site/install/*.test.mjs
node --check _site/assets/interactions.js
python3 scripts/check-site.py
python3 -m http.server 8000 --bind 127.0.0.1 --directory _site
```

Preview [English](http://127.0.0.1:8000/), [Russian](http://127.0.0.1:8000/ru/) and [Kazakh](http://127.0.0.1:8000/kk/). Edit [site](../site/). The PNGs in [site/screens](../site/screens/) are grouped by language in `en/`, `ru/` and `kk/`. Capture the reader in the simulator at 480 × 800. For `workshop.png`, launch `./scripts/world-builder`, open Viy, select the interface language and use **Side by side** at 1440 × 920. Keep the authored Russian text in the source column. Use the matching 1200 × 630 card for `social.png`. The offline check requires all three versions, checks image dimensions and rejects duplicate files or links to another language’s assets.

Check both directions between the FolioInk `#foliowake` section and [FolioWake’s Picco section](https://mak-alex.github.io/foliowake/#picco) in each language. When the firmware changes, check which features shipped and which still need a development build.

The [Pages workflow](../.github/workflows/pages.yml) checks site changes on pull requests. Only `main` in `mak-alex/folioink` can publish the generated `_site/` directory on push or manual dispatch. For the initial setup, choose **Settings → Pages → Build and deployment → Source → GitHub Actions**. To redeploy, open **Actions → FolioInk Pages → Run workflow** and select `main`. Firmware releases use a separate workflow.

### USB installer releases

[User instructions](usb-install.md#english) · [Picco pin](../site/install/pin.json) · [X4 preview pin](../site/install/pin-x4.json)

The Pages build downloads both fixed tags and validates the canonical manifests and ESP application images before staging them under `_site/install/`. The browser fetches only local copies from its own origin. A missing release asset, a mismatched descriptor, size or SHA-256 stops the build. Never commit the binary or put a flash backup under `_site/`.

Stage X4 Preview from `output/x4/` only. Starting with Preview 2, [version.txt](../firmware/x4/version.txt) sets the public ESP application version to the release tag. The separate developer build (`FOLIOINK_X4_DEBUG=1 scripts/build-x4`) writes to `output/x4-debug/`, uses version `x4-dev` and accepts simulated key presses and framebuffer requests over USB Serial/JTAG. Both builds use the project name `folioink-x4`. Keep the debug image, captures and device logs out of the public release and Pages.

For offline staging after `node site/build.mjs`, give the script both release directories. The local X4 build can use the checked-in manifest when only the image is available. Use `--check` for read-only checks on one model. A final optional argument to `--check` is the path to a private full backup.

```sh
node scripts/prepare-site-release.mjs output/releases/v0.3.2 output/x4
node scripts/prepare-site-release.mjs --check output/releases/v0.3.2
node scripts/prepare-site-release.mjs --check --model x4 output/x4
FOLIOINK_TEST_SITE_RELEASE=1 node --test site/install/*.test.mjs
```

To change Picco, verify the next stable application and replace `pin.json` with its matching unmodified `folioink-picco.json`.

For X4, use a dedicated `x4-preview-N` prerelease. The Picco OTA channel follows the latest stable release.

1. Set the preview tag in `firmware/x4/version.txt`. Run the [board checks and ordinary build](../firmware/x4/README.md#build). The X4 workflow runs host tests and compiles the Rust library. It does not publish a flash image.
2. Review the ESP project name, version, length and SHA-256. Set both `version` and `release_tag` in `pin-x4.json` to the preview tag and update the length and digest. Check the image locally with `--check --model x4` as above.
3. Publish the reviewed `folioink-x4.bin`, the exact pin as `folioink-x4.json`, [LICENSE](../LICENSE) and [DejaVu-LICENSE.txt](../tests/fixtures/DejaVu-LICENSE.txt) on the prerelease. Publish the assets before opening a Pages pull request that depends on them.
4. Run `node scripts/prepare-site-release.mjs` without local directories and repeat the installer tests. Verify that the [X4 installer](https://mak-alex.github.io/folioink/install/#x4) shows the new preview after deployment.

The USB installer cannot determine the X4 display controller from the ESP32-C3 revision or flash layout. The preview supports SSD1677 only. It requires the user to confirm that controller before writing. Identifying UltraChip variants requires a separate [panel bus probe](https://github.com/Free-Ink/freeink-sdk/blob/main/libs/hardware/XteinkDetect/src/XteinkDetect.cpp#L93-L181). A failed read alone cannot establish the panel type.

The Picco profile checks the exact six-record reference table and existing bootloader, recovery and application. X4 accepts the inspected CrossInk layout and two valid images. It checks both OTA selection records against the [ESP-IDF sequence checksum](https://github.com/espressif/esp-idf/blob/v5.5.2/components/bootloader_support/src/bootloader_common_loader.c#L60-L72), requires both states to be valid and uses [the higher sequence to select the slot](https://github.com/espressif/esp-idf/blob/v5.5.2/components/bootloader_support/src/bootloader_utility.c#L380-L450). The full readback must match the candidate, erased sector padding and every original byte outside that range. Host fixtures are synthetic. Passing these checks cannot confirm a successful boot, display operation or recovery on hardware.

### Check the Picco preview on mobile

The Pages check compares each of the four embedded preview images with its localized PNG. It also verifies that only Home is visible initially and that the stylesheet and script URLs carry their current content hashes. Run the optional browser test after changing the preview, layout or colors. With Playwright and its Chromium browser already installed, run `node scripts/check-site-mobile.cjs` after building the site. For a separate local installation, use the following commands from the repository root.

```sh
npm install --prefix target/site-qa --no-save playwright
target/site-qa/node_modules/.bin/playwright install chromium
node site/build.mjs
NODE_PATH="$PWD/target/site-qa/node_modules" node scripts/check-site-mobile.cjs
```

Set `CHROMIUM_PATH` to use an existing compatible Chromium executable. The test serves `_site/` through local request interception with the GitHub Pages URL structure. It checks all three languages at 320, 360 and 412 CSS pixels wide using the Pixel 7 profile. Scenarios include Chromium’s forced Auto Dark mode, blocked external images and JavaScript disabled. It samples the actual screenshot inside the bezel after scrolling down and back, then taps through all four screens when controls are available.

The pixel check catches a blank or nearly black display even when the PNG decoded successfully. It cannot assess text accuracy or reproduce every Android GPU and browser setting. Check the published URL on a physical phone as well, particularly when changing blending or transforms.

## Releases

For an ordinary contribution, push the reviewed branch to your fork. Check the destination with `git remote -v` before publishing. Building locally does not require a GitHub release.

For maintainers, [the release script](../scripts/release) changes the firmware manifest, lockfile and SDK configuration, runs the full check, commits the version and pushes **both** `main` and a `vX.Y.Z` tag to `origin`. Check that Actions is enabled for the repository and that the workflow can publish releases.

The [Release workflow](../.github/workflows/release.yml) builds the four-level grayscale image with `FOLIOINK_PICCO_RUSSIAN=1` and Bluetooth disabled. It checks the version against the tag, verifies the image length and SHA-256 against the manifest, and compares a fresh build of *Viy* with the checked-in campaign. The draft receives the release assets before publication as the latest release.

| Release asset | Consumer |
| --- | --- |
| `folioink-setup.bin` | One-time SD installer included in v0.3.0. The [setup script](../scripts/build-setup) builds 0.2.99 in a separate tree. Its application descriptor is readable by the older updater. Its own OTA client compares versions in the new channel. |
| `folioink-picco.json` | Picco checks the manifest via `releases/latest/download/`. |
| `folioink-picco.bin` | Picco downloads from the specific tag matching the manifest version. |
| `viy-black-book.fquest` | The user copies this optional campaign to the games folder on the card. |

Write release notes in Russian, English and Kazakh in `docs/releases/vX.Y.Z.md` before tagging. The [v0.3.0 template](releases/v0.3.0.md) uses `{{SHA256}}` and `{{BYTES}}` for the regular image and `{{SETUP_SHA256}}` and `{{SETUP_BYTES}}` for the temporary installer. The workflow fills these in after building. For later tags, the workflow can generate notes if no template is present. Check the published manifest, binary and campaign against the build outputs. Keep asset names stable for existing readers.
