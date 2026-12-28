# FolioInk X4 Preview 2 · Xteink X4

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша)

[folioink-x4.bin](https://github.com/mak-alex/folioink/releases/download/x4-preview-2/folioink-x4.bin) · [folioink-x4.json](https://github.com/mak-alex/folioink/releases/download/x4-preview-2/folioink-x4.json) · ESP32-C3 · SSD1677 · 16 MiB

## English

**Experimental firmware for the original seven-button X4.** Confirm the SSD1677 display controller first. Stop if the controller is unknown, UC8179 or UC8279. X3, X4 Pro, X4 Classic and BOOX Picco require different firmware.

- Tap **Power** above the side rocker to sleep. Leave the card inserted and tap again to resume on the same screen. To shut down, hold for at least 1.5 seconds while awake and release. Use a writable microSD to save progress.
- On Home, press **Back** and choose **Settings → Display**. **Fast** speeds up repeated menu moves. Single page turns take about the same time in both modes. Choose **Full refresh → Auto** to clear the screen based on which areas change. The defaults remain **Normal** and every 10 changed frames.
- The reader now aligns letters to the pixel grid and uses an index to find EPUB chapters.

For installation or an update, open the [USB installer](https://mak-alex.github.io/folioink/install/#x4) in desktop Chrome. Choose **Xteink X4** and check that the page lists **Preview 2**. Back up the card separately. Follow the [backup and installation steps](https://github.com/mak-alex/folioink/blob/main/docs/usb-install.md#english). Only the verified two-slot flash layout is accepted. X4 has no Wi-Fi updates.

Sleep, wake and shutdown were confirmed on one physical X4. Browser writes were tested in an emulator. Restoring the original firmware remains unverified.

## Русский

**Экспериментальная прошивка для первой X4 с семью кнопками.** Сначала убедитесь, что контроллер экрана — SSD1677. Если модель неизвестна или указаны UC8179 либо UC8279, остановитесь. Для X3, X4 Pro, X4 Classic и BOOX Picco нужны другие прошивки.

- Коротко нажмите **Питание** над боковой качелькой для сна. Оставьте карту в читалке. Ещё одно нажатие вернёт вас на тот же экран. Для выключения на активном экране удерживайте кнопку не менее 1,5 секунды и отпустите. Для сохранения прогресса нужна microSD с доступом к записи.
- На главной нажмите **Назад** и выберите **Настройки → Экран**. Быстрый режим ускоряет серию нажатий в меню. Время отдельного перелистывания почти не меняется. В режиме **Очистка → Авто** частота очистки зависит от изменений отдельных участков экрана. По умолчанию выбраны обычная скорость и очистка раз в 10 изменившихся кадров.
- Буквы выровнены по пиксельной сетке. Для поиска глав в EPUB читалка использует индекс.

Для установки или обновления откройте [установщик по USB](https://mak-alex.github.io/folioink/ru/install/#x4) в Chrome на компьютере. Выберите **Xteink X4** и проверьте, что на странице указана **Preview 2**. Отдельно скопируйте содержимое карты. Следуйте [инструкции по резервному копированию и установке](https://github.com/mak-alex/folioink/blob/main/docs/usb-install.md#русский). Поддерживается только проверенная разметка памяти с двумя разделами приложения. Обновлений по Wi-Fi на X4 нет.

Сон, пробуждение и выключение проверены на одной физической X4. Запись из браузера проверяли в эмуляторе. Восстановление исходной прошивки не проверяли.

## Қазақша

**Алғашқы жеті түймелі X4 үлгісіне арналған тәжірибелік микробағдарлама.** Алдымен экран контроллерінің SSD1677 екенін тексеріңіз. Түрі белгісіз болса немесе UC8179, UC8279 деп көрсетілсе, орнатпаңыз. X3, X4 Pro, X4 Classic және BOOX Picco үшін басқа микробағдарлама қажет.

- Ұйқы режиміне өту үшін бүйірдегі қос түйменің үстіндегі **Қуат** түймесін қысқа басыңыз. Картаны шығармаңыз. Қайта бассаңыз, сол экранға ораласыз. Құрылғыны өшіру үшін ояу кезде түймені кемінде 1,5 секунд басып тұрып, жіберіңіз. Оқу орнын сақтау үшін microSD картасына жазуға рұқсат қажет.
- Басты бетте **Артқа** түймесін басып, **Баптаулар → Экран** тармағын таңдаңыз. **Жылдам** режимінде түймелерді қатарынан басқанда мәзірдегі таңдау тезірек ауысады. Бір бетті аудару уақыты екі режимде де шамалас. **Тазарту → Авто** экран аймақтарындағы өзгерістерді ескереді. Әдепкіде жылдамдық **Қалыпты** болады, экран кескін 10 рет өзгергенде тазарады.
- Әріптер пиксель торына тураланады. EPUB тарауларын табу үшін индекс қолданылады.

Орнату не жаңарту үшін компьютердегі Chrome браузерінен [USB орнатқышын](https://mak-alex.github.io/folioink/kk/install/#x4) ашыңыз. **Xteink X4** үлгісін таңдап, бетте **Preview 2** көрсетілгенін тексеріңіз. Картадағы файлдарды бөлек көшіріңіз. [Сақтық көшірме жасау және орнату нұсқаулығын](https://github.com/mak-alex/folioink/blob/main/docs/usb-install.md#қазақша) орындаңыз. Қолданбаға екі бөлім бөлінген, тексерілген жад кестесі ғана қолдау табады. X4 құрылғысында Wi-Fi арқылы жаңарту жоқ.

Ұйқы режимі, ояту және өшіру бір нақты X4 құрылғысында тексерілді. Браузер арқылы жазу эмуляторда тексерілді. Бастапқы микробағдарламаны қалпына келтіру тексерілген жоқ.
