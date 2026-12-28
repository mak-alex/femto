//! One boot for USB mass storage. The reader closes its files, unmounts
//! FAT and leaves the instructions on the e-paper before requesting it.
//! There is no reader, VFS mount or serial console in the transfer boot.
use crate::{
    Reader, ReaderUi, StateJournal,
    input::ChargerRegisters,
    panel::Screen,
    power, storage,
    usb_session::{Exit, Outcome},
};
use esp_idf_svc::{
    hal::{
        gpio::{PinDriver, Pull},
        i2c::{I2cDriver, config::Config as I2cConfig},
        peripherals::Peripherals,
    },
    sys,
};
use folioink_picco_board::battery::{Charger, Sample};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn folioink_storage_prepare();
    fn folioink_storage_take() -> bool;
    fn folioink_storage_finish(status: i32);
    fn folioink_storage_result() -> i32;
    fn folioink_msc_start(card: *mut sys::sdmmc_card_t) -> i32;
    fn folioink_msc_poll() -> i32;
    fn folioink_msc_busy() -> bool;
    fn folioink_msc_stop();
}

/// Consume the one-shot request before doing any fallible initialization.
/// Failure always restarts in reader mode, even if the driver never started.
pub fn boot() -> Option<Outcome> {
    if !unsafe { folioink_storage_take() } {
        return Outcome::from_code(unsafe { folioink_storage_result() });
    }
    unsafe { sys::esp_log_level_set(c"*".as_ptr(), sys::esp_log_level_t_ESP_LOG_NONE) };
    let outcome = transfer().unwrap_or(Outcome::StartFailed);
    unsafe {
        folioink_storage_finish(outcome as i32);
        sys::esp_restart()
    }
}

fn transfer() -> Result<Outcome, String> {
    power::release_holds()?;
    let p = Peripherals::take().map_err(|e| e.to_string())?;
    // Same active-low peripheral rail as panel::probe, no panel reset.
    let mut rail = PinDriver::output(p.pins.gpio0).map_err(|e| e.to_string())?;
    rail.set_low().map_err(|e| e.to_string())?;
    let key = PinDriver::input(p.pins.gpio2, Pull::Up).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(50));
    let driver = storage::raw_card(
        p.sdmmc1,
        p.pins.gpio42,
        p.pins.gpio41,
        p.pins.gpio40,
        p.pins.gpio39,
        p.pins.gpio44,
        p.pins.gpio43,
        p.pins.gpio38,
    )?;
    // This is the sole owner of I2C0 on this boot. A board without a
    // recognized charger can still eject over USB or use the power key.
    let mut charger = I2cDriver::new(p.i2c0, p.pins.gpio7, p.pins.gpio8, &I2cConfig::new())
        .ok()
        .and_then(|mut bus| {
            Charger::detect(&mut ChargerRegisters(&mut bus)).map(|chip| (chip, bus))
        });
    let mut exit = Exit::default();
    let mut sample_at = Duration::ZERO;
    // C keeps a pointer to this writable copy only until stop. The HAL
    // driver owning its SD host stays alive throughout. All disk callbacks
    // are synchronous on this task, serviced by folioink_msc_poll.
    let mut card = *driver.card();
    if unsafe { folioink_msc_start(&mut card) } != sys::ESP_OK {
        return Ok(Outcome::StartFailed);
    }
    let start = Instant::now();
    let outcome = loop {
        let status = unsafe { folioink_msc_poll() };
        if !matches!(status, 0 | 1) {
            break Outcome::from_code(status).unwrap_or(Outcome::IoError);
        }
        let elapsed = start.elapsed();
        if exit.manual(elapsed, key.is_low(), unsafe { folioink_msc_busy() }) {
            break Outcome::Manual;
        }
        if let Some((chip, bus)) = charger.as_mut()
            && elapsed >= sample_at
        {
            sample_at = elapsed + Duration::from_millis(750);
            let register = chip.status(&mut ChargerRegisters(bus)).ok();
            if exit.unplugged(Sample::from_readings(None, register).power) && status == 1 {
                break Outcome::Detached;
            }
        }
    };
    unsafe { folioink_msc_stop() };
    drop(driver);
    if outcome == Outcome::Manual {
        let _ = power::wait_for_release();
    }
    Ok(outcome)
}

/// No handoff is armed if a save or driver shutdown fails.
pub fn prepare(
    reader: &mut Reader,
    ui: &ReaderUi,
    screen: &mut Screen,
    journal: Option<&mut StateJournal>,
    plane: &mut [u8],
    busy: bool,
) -> Result<(), String> {
    let lang = ui.language();
    if screen.storage.is_none() {
        return Err(lang
            .tr3(
                "Вставьте карту памяти",
                "Insert an SD card",
                "SD картасын салыңыз",
            )
            .into());
    }
    if busy || ui.is_busy() || ui.is_scanning() || screen.catalog.is_busy() {
        return Err(lang
            .tr3(
                "Дождитесь конца операции",
                "Finish the current task first",
                "Алдымен ағымдағы істі аяқтаңыз",
            )
            .into());
    }
    power::wait_for_release()?;
    let store = journal.ok_or(lang.tr3(
        "Карта только для чтения",
        "Cannot save to SD card",
        "SD картасына жазылмады",
    ))?;
    crate::record_book_position(reader);
    store.save(&reader.state).map_err(|e| {
        format!(
            "{}: {e}",
            lang.tr3("Ошибка записи", "Save failed", "Сақталмады")
        )
    })?;
    let levels = if cfg!(feature = "grayscale") { 4 } else { 2 };
    let pixels = ui
        .render_usb_storage(reader, levels)
        .map_err(|e| e.to_string())?;
    crate::pack_pixels(&pixels, reader.state.rotation, plane)?;
    drop(pixels);
    screen.present_clean(plane)?;
    screen.prepare_sleep()
}

/// Called only after all card owners have been dropped.
pub fn enter() -> ! {
    unsafe {
        folioink_storage_prepare();
        sys::esp_restart()
    }
}

pub fn warning(outcome: Outcome, lang: folioink_reader::ui::Language) -> Option<&'static str> {
    match outcome {
        Outcome::StartFailed => Some(lang.tr3(
            "Ошибка подключения USB",
            "USB storage failed to start",
            "USB жинақтауышы іске қосылмады",
        )),
        Outcome::Timeout => Some(lang.tr3(
            "Компьютер не найден",
            "No USB host detected",
            "USB хосты табылмады",
        )),
        Outcome::IoError => Some(lang.tr3(
            "Ошибка USB. Проверьте карту",
            "USB error. Check SD card",
            "USB қатесі. Картаны тексеріңіз",
        )),
        Outcome::Detached => Some(lang.tr3(
            "Связь по USB прервана",
            "USB connection lost",
            "USB байланысы үзілді",
        )),
        Outcome::Ejected | Outcome::Manual => None,
    }
}
