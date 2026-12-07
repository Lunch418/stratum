# Stratum Modern

Среда визуального моделирования, совместимая со Stratum 2000: схема из блоков,
у каждого блока - код на языке Stratum, модель считается по тактам и рисует в
своих окнах. Ядро на Rust, IDE на React, десктопная оболочка на Tauri.

Проект неофициальный и с авторами Stratum 2000 не связан. Файлов оригинала
здесь нет: библиотека, примеры и справка написаны заново.

## Скачать и запустить

Берите файл со страницы Releases.

| Система | Файл | Что делать |
| --- | --- | --- |
| Windows 10/11 | `Stratum.Modern_<версия>_x64-portable.exe` | запустить, установка не нужна |
| Windows 10/11 | `..._x64-setup.exe` или `..._x64_en-US.msi` | обычный установщик |
| Debian, Ubuntu | `..._amd64.deb` | `sudo apt install ./Stratum*.deb` |
| Другие Linux | `..._amd64.AppImage` | `chmod +x`, запустить |
| macOS 10.15+ | `..._universal.dmg` | перетащить в "Программы" |

Сборки не подписаны. Windows покажет SmartScreen ("Подробнее" -> "Выполнить в
любом случае"), на macOS в первый раз откройте через "Открыть" в контекстном
меню.

На Windows нужен WebView2. Он есть в Windows 11 и в обновлённой Windows 10;
если нет, программа даст ссылку на загрузку (установщики ставят его сами).

На стартовом экране можно создать проект с готовым окном модели или открыть
пример: синусоиду, мяч, светофор, RC-цепь, хищников и жертв, решение
уравнения. Всё это лежит в `Документы/Stratum`, меняйте смело.

Открыть проект из командной строки:

```sh
stratum-modern ~/stratum/solar_system
```

## Что умеет

- Открывает проекты Stratum 2000 (`.spj`, `.cls`, `.vdr`, `.stt`) и
  экспортирует обратно. Свой формат - текстовый, его удобно держать в git.
- Редактор схемы и связей, редактор кода (Monaco) с подсказками по функциям,
  редактор графики имиджей.
- Отладка: шаг назад, условные точки останова, графики переменных, профиль
  такта. Код можно менять, не останавливая модель.
- 2D и 3D графика, окна, мышь и клавиатура, DBF с подмножеством SQL, звук,
  AVI, Ogre 3D.
- Встроенная справка по языку и среде (F1).

Поведение ядра сверяется с оригиналом в Wine. Что совпало, а что нет, честно
записано в [docs/verification.md](docs/verification.md), список пунктов
интерфейса - в [docs/audit.md](docs/audit.md).

Чего нет: OLE, QBE и баз кроме dBASE, записи AVI, текстур и загрузки v3d в
родном 3D. Вызовы неподдержанных функций не роняют модель - IDE показывает их
списком.

## Библиотека имиджей

Своя базовая библиотека вшита в программу ([library/](library/)): `LGSpace`
(окно модели), `Button`, `CheckBox`, `HSlider`, `NumberIn`, `NumberView`,
`Lamp`, `Oscilloscope`, `Rectangle`, `Ellipse`, `Line`, `Text`. Часть имён
совпадает с оригинальными, но переменные совместимы не полностью.

Если у вас установлен Stratum 2000, его библиотека подхватится сама и будет в
приоритете. Порядок для каждого имиджа:

1. папки из `STRATUM_LIBRARY` (разделитель как в `PATH`);
2. если переменная не задана - `fixtures/library` и установленный Stratum
   (`Program Files\Stratum`, под Wine - `~/.wine32/...`);
3. своя библиотека.

Примеры и проекты, созданные со стартового экрана, берут свою библиотеку
первой (свойство проекта `modern_library`).

## Сборка из исходников

Нужны Rust stable и Node.js 22. На Linux ещё `libwebkit2gtk-4.1-dev`,
`libgtk-3-dev`, `librsvg2-dev`; на Windows - C++ Build Tools; на macOS - Xcode
Command Line Tools.

```sh
cd app
npm ci
npx tauri build                 # Linux: .deb и .AppImage
npx tauri build --bundles msi   # Windows
npx tauri build --bundles dmg   # macOS
```

Результат - в `app/src-tauri/target/release/`. Релизы собирает workflow
`release`: вручную он отдаёт артефакты, по тегу `v*` - черновик релиза.

Без десктопной оболочки, прямо в браузере:

```sh
cd app && npm ci && npm run build
cd ../core && cargo build --release
./target/release/stratum play ../examples/01-sine
```

Для фронтенда есть `npm run dev` (API проксируется на порт 8765).

## CLI

```sh
stratum run PROJECT --ticks 100 --watch ИМИДЖ.переменная
stratum render PROJECT --ticks 50 --out out/      # окна модели в SVG
stratum info PROJECT                              # что внутри проекта
stratum convert PROJECT DIR                       # в текстовый формат
stratum convert PROJECT DIR --to stratum2000      # и обратно
```

Тесты: `cd core && STRATUM_SKIP_CORPUS=1 cargo test` (так же гоняет CI). Без
этой переменной нужен локальный корпус из оригинала, см. ниже.

## Локальный сервер и токен

IDE разговаривает с ядром по HTTP на `127.0.0.1`. Чтобы туда не могли писать
посторонние страницы из браузера, при каждом запуске создаётся токен, и ядро
печатает ссылку с ним. Без токена API отвечает 401, чужие `Host` и `Origin`
получают 403, изменения принимаются только POST. Скриптам токен можно
передавать в `X-Stratum-Token`.

## Корпус оригинала (для разработки)

Для сверки с оригиналом нужна ваша копия Stratum 2000. Всё производное
остаётся локально и в репозиторий не попадает.

```sh
make corpus STRATUM="путь/к/Stratum"   # по умолчанию ~/.wine32/...
make help HELPDECO=path/to/helpdeco    # SC3.HLP -> docs/help
make lang texts                        # таблицы языка и тексты моделей
make check                             # прогнать парсеры по корпусу
```

[helpdeco](https://github.com/pmachapman/helpdeco) собирается из исходников
(`make -C helpdeco/gcc`), ещё нужны Pillow и ImageMagick.

## Документация

- Форматы: [cls](docs/formats/cls.md), [spj](docs/formats/spj.md),
  [vdr](docs/formats/vdr.md), [свой формат](docs/formats/native.md)
- [Семантика языка](docs/lang/semantics.md) - начните с неё, две фазы
  переменных и `~` неочевидны
- [Карта кода](docs/MAP.md), [ход работы](PROGRESS.md),
  [техническое задание](stratum-modern-tz.md)

## Лицензия

MIT, см. [LICENSE](LICENSE); сторонние компоненты - в
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Stratum 2000 - Пермский ГТУ, О. И. Мухин, В. А. Носков, А. А. Шелемехов;
рег. N 980665 от 18.09.1998.
