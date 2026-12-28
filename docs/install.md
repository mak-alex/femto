# Installing femto on a BOOX Picco

Femto replaces the Picco's reading application and leaves everything else in flash alone: the bootloader, the partition table and BOOX's recovery application stay as shipped. The first installation is done over USB from a computer. Later updates need only the SD card.

BOOX does not publish the Picco's firmware. A backup of your own device is the only way back to the stock reader, so make one before installing.

> [!IMPORTANT]
> **Already running Femto?** Skip the USB flashing steps and go to [Updating](#updating). The [first release of this fork](https://github.com/mak-alex/femto/releases/tag/v0.2.0) and its OTA channel still need testing on physical hardware. The [desktop simulator](development.md#reader-and-simulator) works without a Picco.

## What you need

- A BOOX Picco and a USB-C data cable.
- A computer with [esptool](https://docs.espressif.com/projects/esptool/) 5 or later. With Nix, `nix shell nixpkgs#esptool` provides it.
- The `femto-picco.bin` image and matching `femto-picco.json` manifest from the same [mak-alex/femto release](https://github.com/mak-alex/femto/releases/latest). Alternatively [build them locally](development.md#firmware). The commands below assume the files are in your current directory.

Femto has been run on one Picco, an ESP32-S3 with 16 MB of flash. The commands below assume the stock partition layout, with the application at offset `0xE0000`. A device that has been repartitioned by other firmware needs a different offset.

## Check the image

Before a manual installation, verify the download on your computer. Run this in the directory containing both files. Check the printed version against the release you selected.

```sh
python3 - <<'PY'
import hashlib, json, pathlib
manifest = json.loads(pathlib.Path("femto-picco.json").read_text())
image = pathlib.Path("femto-picco.bin").read_bytes()
if (manifest["chip"] != "esp32s3" or manifest["image"] != "femto-picco.bin"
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

## 2. Install femto

```sh
esptool --chip esp32s3 --port /dev/ttyACM0 --after no-reset \
  write-flash --flash-mode keep --flash-freq keep --flash-size keep \
  0xe0000 femto-picco.bin
esptool --chip esp32s3 --port /dev/ttyACM0 --before no-reset --after watchdog-reset flash-id
```

The second command restarts the reader. An ordinary reset leaves this board waiting in its USB download mode, which is why the restart is a separate step. From a checkout of this repository, `./scripts/picco-flash femto-picco.bin` runs both commands.

## 3. Set up

Femto keeps its data in a `femto` directory on the SD card. Copy `.epub`, `.fb2`, `.fb2.zip`, `.fbz`, `.opub` or `.txt` books anywhere below it. Existing books can stay in other [card folders](picco-firmware.md#sd-card-and-reading-state). For a large omnibus, copying the unpacked `.fb2` avoids extracting it on the reader. See [book formats and limits](development.md#book-formats-and-limits).

To copy books over a USB data cable, choose **Settings → USB and network → USB storage → Connect**. The computer can read and change the entire card. After copying, eject the drive on your computer and wait for Picco to return to the library. See [USB storage](picco-firmware.md#usb-storage).

To install [Viy. The Black Book](https://github.com/mak-alex/femto/releases/download/v0.2.0/viy-black-book.fquest), copy `viy-black-book.fquest` directly into `/femto/games/` on the card. Create the folder if needed. If you already have the same campaign, replace its file under the existing filename. Two files with the same module ID and revision conflict. Keep `/femto/.saves/` for your progress. Eject the drive, then open [**Home → Games**](navigation.md#games) (Игры).

Picco scans automatically on first use with an empty library and after USB storage. If you changed files in a separate card reader, tap the middle of the reading page, then the house at the top left. Open All books (Все книги) and tap the refresh icon. If you replaced files while preserving sizes and timestamps, choose Settings → Library → Verify all books (Настройки → Библиотека → Управление → Полная проверка книг in portrait). The [library guide](navigation.md#browsing-the-library) covers browsing and INPX export.

Wi-Fi, a catalog and KOReader sync are set up on the device under Home → Settings → USB and network.

## Updating

### Switch from the original project or a build before v0.2.0

These builds check `eikopf/femto` for updates. Switch to the fork with one manual installation. Your books, save files and games stay on the card. Back up your card data before updating.

1. Download [the fork's release](https://github.com/mak-alex/femto/releases/latest) and [check the image](#check-the-image).
2. Open the SD card in a card reader or use [USB storage](picco-firmware.md#usb-storage) if available. Move any previous `/femto/firmware.bin` to your computer first. A valid file there takes priority over the image in `/update/`.
3. Create `update` at the root of the card if needed. Copy the verified `femto-picco.bin` to `/update/firmware.bin`. Keep the JSON manifest on your computer. Eject the drive safely and restart the reader with the card inserted.
4. Open **Settings → Firmware update** (**Настройки → Обновление прошивки**) and confirm the displayed package version. If it differs from the download, stop and check both paths. Otherwise, proceed to [installation](#install-the-update).

### Update this fork over Wi-Fi

Starting with v0.2.0, connect to Wi-Fi and choose **Settings → Firmware update → Check for updates**. Picco reads the latest `mak-alex/femto` manifest and offers **Download** for a newer version. Automatic checks only request the manifest. After download, Picco verifies the size, SHA-256 and embedded version before offering to install. OTA updates the reader application. [Game modules](#3-set-up) are separate files.

### Install the update

Keep the reader charged or plugged in throughout the installation. Choose **Install and restart** (**Установить и перезапустить**). BOOX recovery installs the image and shows `Update complete`. Tap **Restart**. Check the running version in **Settings**. See [Updates](picco-firmware.md#updates) for the full process.

## Returning to the stock firmware

Write the backup's application back to the same place:

```sh
dd if=picco-backup.bin of=stock-app.bin bs=65536 skip=14 count=231
esptool --chip esp32s3 --port /dev/ttyACM0 --after no-reset \
  write-flash --flash-mode keep --flash-freq keep --flash-size keep \
  0xe0000 stock-app.bin
esptool --chip esp32s3 --port /dev/ttyACM0 --before no-reset --after watchdog-reset flash-id
```

This has not been tested: the stock application has not been restored on the device femto was developed on.
