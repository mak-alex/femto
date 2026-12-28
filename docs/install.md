# Installing FolioInk on a BOOX Picco

[English](https://github.com/mak-alex/folioink/wiki/EN-Installation) · [Русский](https://github.com/mak-alex/folioink/wiki/RU-Installation) · [Қазақша](https://github.com/mak-alex/folioink/wiki/KK-Installation) · [FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2)

**[Install over USB from the browser](https://mak-alex.github.io/folioink/install/)** · [Reader selection and backup](usb-install.md#english)

This page describes manual installation on Picco. For an original Xteink X4 with an SSD1677 display controller, see [X4 Preview 2](https://mak-alex.github.io/folioink/install/#x4). Picco flash commands and images are incompatible with X4.

| Installed on Picco | Start here |
| --- | --- |
| Stock BOOX application | Back up your own reader and install `folioink-picco.bin` over USB as described below. |
| Version 0.2.0 or earlier | [Use the temporary installer on the SD card](#updating) and then download 0.3.2 over Wi-Fi. |
| FolioInk 0.3.0 or later | [Check for updates directly over Wi-Fi](#update-over-wi-fi). |

> [!WARNING]
> **Experimental firmware.** The new images, migration and OTA channel still need testing on a physical Picco. The [desktop simulator](development.md#reader-and-simulator) works without one. Installing FolioInk replaces the stock reader application. The factory bootloader, partition table and recovery application remain in place. Keep a verified full backup of your own device. [Stock restoration](#returning-to-the-stock-firmware) is untested.

## What you need

- A BOOX Picco and a USB-C data cable.
- A computer with [esptool](https://docs.espressif.com/projects/esptool/) 5 or later. With Nix, `nix shell nixpkgs#esptool` provides it.
- The `folioink-picco.bin` image and matching `folioink-picco.json` manifest from the same [mak-alex/folioink release](https://github.com/mak-alex/folioink/releases/latest). Alternatively [build them locally](development.md#firmware). The commands below assume the files are in your current directory.

The original project tested one ESP32-S3 Picco with 16 MB of flash. The commands below assume the stock partition layout, with the application at offset `0xE0000`. A device that has been repartitioned by other firmware needs a different offset.

## Check the image

Before a first USB installation or a manual update of FolioInk, verify the download on your computer. Run this in the directory containing both files. Check the printed version against the release you selected.

```sh
python3 - <<'PY'
import hashlib, json, pathlib
manifest = json.loads(pathlib.Path("folioink-picco.json").read_text())
image = pathlib.Path("folioink-picco.bin").read_bytes()
if (manifest["chip"] != "esp32s3" or manifest["image"] != "folioink-picco.bin"
        or len(image) != manifest["bytes"]
        or hashlib.sha256(image).hexdigest() != manifest["sha256"]):
    raise SystemExit("Image and manifest do not match")
print(manifest["version"], len(image), "bytes")
PY
```

Stop on a mismatch. This checks for file damage. The image and manifest share a source, so verify the repository owner before downloading.

## 1. Back up the device

Connect the Picco. It appears as an Espressif USB JTAG/serial device, `/dev/ttyACM0` on most Linux systems.

```sh
esptool --chip esp32s3 --port /dev/ttyACM0 read-flash 0 0x1000000 picco-backup.bin
```

This reads all 16 MB and takes a few minutes. Keep the file somewhere safe. Reading it a second time and comparing the two files confirms the backup is sound.

## 2. Install FolioInk

```sh
esptool --chip esp32s3 --port /dev/ttyACM0 --after no-reset \
  write-flash --flash-mode keep --flash-freq keep --flash-size keep \
  0xe0000 folioink-picco.bin
esptool --chip esp32s3 --port /dev/ttyACM0 --before no-reset --after watchdog-reset flash-id
```

The second command restarts the reader. An ordinary reset leaves this board waiting in its USB download mode, which is why the restart is a separate step. From a checkout of this repository, `./scripts/picco-flash folioink-picco.bin` runs both commands.

## 3. Set up

FolioInk keeps its data in a `folioink` directory on the SD card. Copy `.epub`, `.fb2`, `.fb2.zip`, `.fbz`, `.opub` or `.txt` books anywhere below it. Existing books can stay in other [card folders](picco-firmware.md#sd-card-and-reading-state). For a large omnibus, copying the unpacked `.fb2` avoids extracting it on the reader. See [book formats and limits](development.md#book-formats-and-limits).

To copy books over a USB data cable, choose **Settings → USB and network → USB storage → Connect**. The computer can read and change the entire card. After copying, eject the drive on your computer and wait for Picco to return to the library. See [USB storage](picco-firmware.md#usb-storage).

To install [Viy. The Black Book](https://github.com/mak-alex/folioink/releases/download/v0.3.2/viy-black-book.fquest), copy `viy-black-book.fquest` directly into `/folioink/games/` on the card. Create the folder if needed. If you already have the same campaign, replace its file under the existing filename. Two files with the same module ID and revision conflict. Keep `/folioink/.saves/` for your progress. Eject the drive, then open [**Home → Games**](navigation.md#games) (Игры).

Picco scans automatically on first use with an empty library and after USB storage. If you changed files in a separate card reader, tap the middle of the reading page, then the house at the top left. Open All books (Все книги) and tap the refresh icon. If you replaced files while preserving sizes and timestamps, choose Settings → Library → Verify all books (Настройки → Библиотека → Управление → Полная проверка книг in portrait). The [library guide](navigation.md#browsing-the-library) covers browsing and INPX export.

Set up Wi-Fi and KOReader sync under **Home → Settings → USB and network**. On a trusted home network, choose **OPDS catalogs → Add FolioWake** to [read as a guest](foliowake.md#find-a-book-and-read-online). Pair over HTTPS to save books offline. If your server runs FolioWake 0.3.10 or later and has issued an OPDS password, set up [My catalog](foliowake.md#my-catalog) to download books without pairing.

## Updating

### Move from 0.2.0 or earlier

The older updater checks a different repository and accepts only images with its original version prefix. Use the temporary **0.2.99** build once to reach the new update service. It is only for readers already running the previous application.

1. Back up the entire SD card, including hidden files. Use a card reader or [USB storage](picco-firmware.md#usb-storage). Move any existing `/femto/firmware.bin`, `/folioink/firmware.bin` and `/update/firmware.bin` to your computer first. The old updater prioritizes the first path. FolioInk prioritizes the second.
2. Download [folioink-setup.bin · v0.3.0](https://github.com/mak-alex/folioink/releases/download/v0.3.0/folioink-setup.bin). Compare both values printed below with the **setup** entry in the [v0.3.0 release notes](https://github.com/mak-alex/folioink/releases/tag/v0.3.0). Stop on any mismatch. The `folioink-picco.json` manifest describes the regular image only.

   ```sh
   python3 -c 'from pathlib import Path; import hashlib; b=Path("folioink-setup.bin").read_bytes(); print(len(b), hashlib.sha256(b).hexdigest())'
   ```

3. If needed, create `update` at the root of the card. Copy the verified **setup** image to `/update/firmware.bin`. Eject safely and restart Picco with the card inserted.
4. Connect Picco to power. Open **Settings → Firmware update** (**Настройки → Обновление прошивки**). Check that the package shows **0.2.99**. Stop and check both paths if it differs. [Install and restart](#install-the-update).
5. Configure Wi-Fi again and [check for updates](#update-over-wi-fi). Download **0.3.2**, install it and confirm the version in **Settings**. [Move your files](#move-your-data) after the final restart.

### Update over Wi-Fi

Starting with FolioInk 0.3.0, subsequent updates need only this procedure. The temporary 0.2.99 installer also uses it to fetch the first regular release.

1. Back up the card, connect to power and join Wi-Fi. Open **Settings → Firmware update → Check for updates** (**Настройки → Обновление прошивки → Проверить обновления**). If a check has already finished, choose **Check again** or use the offered download.
2. Confirm the offered version. Choose **Download** (**Загрузить**) and wait for verification of the size, SHA-256 and embedded version. Automatic checks request only the manifest from [mak-alex/folioink](https://github.com/mak-alex/folioink/releases/latest).
3. Confirm the package version again, then [install the update](#install-the-update). OTA updates the reader application. [Games](#3-set-up) are separate downloads.

To update FolioInk manually after migration, [verify the regular image](#check-the-image). Move any old `/folioink/firmware.bin` to your computer first. Copy the verified `folioink-picco.bin` to `/update/firmware.bin`, eject safely and restart. Open **Settings → Firmware update** and check the package version before installing.

### Install the update

Keep Picco powered throughout. Choose **Install and restart** (**Установить и перезапустить**). BOOX recovery installs the image and shows `Update complete`. Tap **Restart**. Check the running version in **Settings**. See [Updates](picco-firmware.md#updates) for the full process.

If the menu still offers **Install and restart** after a successful restart, check the **running** version at the bottom of **Settings**. A valid package left on the card takes priority over network checks. Once the reader has booted successfully, move any leftover `/folioink/firmware.bin` and `/update/firmware.bin` to your computer, eject safely and restart before checking for updates. Never remove the card or interrupt power during recovery.

### Move your data

Create `/folioink/` at the root of the card if needed. Copy these items from the old data folder in your backup. Keep the backup until you have checked your library and opened a saved game.

| From the backup | Destination |
| --- | --- |
| Books and their subfolders | `/folioink/` |
| Custom fonts | `/folioink/fonts/` |
| Game packages | `/folioink/games/` |
| Hidden game saves | `/folioink/.saves/` |

Keep just one copy of each game revision. For the three-language *Viy*, replace the earlier file under its existing name. Books in other supported folders are also scanned, so avoid leaving duplicate book files elsewhere on the card.

FolioInk starts fresh settings, a new reading-state journal and new caches. Leave the old journal, caches, firmware and credential files in your backup. Reading positions, bookmarks, network settings and device pairings do not migrate automatically. Configure network services again. Eject safely and refresh **All books** if using a separate card reader.

## Returning to the stock firmware

Write the backup's application back to the same place:

```sh
dd if=picco-backup.bin of=stock-app.bin bs=65536 skip=14 count=231
esptool --chip esp32s3 --port /dev/ttyACM0 --after no-reset \
  write-flash --flash-mode keep --flash-freq keep --flash-size keep \
  0xe0000 stock-app.bin
esptool --chip esp32s3 --port /dev/ttyACM0 --before no-reset --after watchdog-reset flash-id
```

Restoring the stock application remains untested.
