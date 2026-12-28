# Installing femto on a BOOX Picco

Femto replaces the Picco's reading application and leaves everything else in flash alone: the bootloader, the partition table and BOOX's recovery application stay as shipped. The first installation is done over USB from a computer. Later updates need only the SD card.

BOOX does not publish the Picco's firmware. A backup of your own device is the only way back to the stock reader, so make one before installing.

> [!IMPORTANT]
> **Choose the image before installing.** For the features described in this fork, [build the firmware from this checkout](development.md#firmware). The [upstream release](https://github.com/eikopf/femto/releases/latest) and the Wi-Fi update channel both provide the original project’s firmware. Installing that image replaces the fork. If you only want to try the reader or a game, use the [desktop simulator](development.md#reader-and-simulator) without connecting a Picco.

## What you need

- A BOOX Picco and a USB-C data cable.
- A computer with [esptool](https://docs.espressif.com/projects/esptool/) 5 or later. With Nix, `nix shell nixpkgs#esptool` provides it.
- A locally built `femto-picco.bin`. The default build writes `output/picco-grayscale/femto-picco.bin`. For Russian by default with embedded DejaVu Serif, build with `FEMTO_PICCO_RUSSIAN=1` and use `output/picco-grayscale-ru/femto-picco.bin`. The commands below assume the image is in your current directory.

Femto has been run on one Picco, an ESP32-S3 with 16 MB of flash. The commands below assume the stock partition layout, with the application at offset `0xE0000`. A device that has been repartitioned by other firmware needs a different offset.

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

On a build with [Games](navigation.md#games), use the same USB mode to copy an adventure such as [Вий.fquest](../crates/femto-rpg/tests/fixtures/Вий.fquest) directly into `/femto/games/` on the card. Create the folder if needed. Leave the package intact. Eject the drive, then open **Home → Games** (Игры). Each additional adventure uses one file.

Picco scans automatically on first use with an empty library and after USB storage. If you changed files in a separate card reader, tap the middle of the reading page, then the house at the top left. Open All books (Все книги) and tap the refresh icon. If you replaced files while preserving sizes and timestamps, choose Settings → Library → Verify all books (Настройки → Библиотека → Управление → Полная проверка книг in portrait). The [library guide](navigation.md#browsing-the-library) covers browsing and INPX export.

Wi-Fi, a catalog and KOReader sync are set up on the device under Home → Settings → USB and network.

## Updating

**To stay on this fork**, build the desired revision and copy its `femto-picco.bin` to `/update/firmware.bin` on the SD card. The update directory is at the root of the card. If a previous USB upload left a valid `/femto/firmware.bin`, the installer gives that file priority. Check for it before proceeding.

**To switch to upstream**, choose **Settings → Firmware update → Check for updates** over Wi-Fi, then **Download** if a newer release is available. Automatic checks retrieve only the release manifest. The reader never downloads or installs an application image as part of a check.

After verifying the image's source, choose **Install and restart**. BOOX recovery installs the image and shows `Update complete`. Tap **Restart**. Keep the reader charged or plugged in throughout the installation. See [Updates](picco-firmware.md#updates) for the full process.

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
