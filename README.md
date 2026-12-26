# Aim Studio 1.10 (1.10.0)

Приложение на Rust для настройки KovaaK’s в Windows x64. Быстрая установка комплекта 143AC, сохранение чувствительности и FOV, темы, прицелы, цвета, свечение целей и звуковые наборы. Для сетевых каталогов нужен интернет. Перед применением настроек закройте игру.

## Сборка на Linux для Windows x64

Проверяемая конфигурация — Debian, Rust через rustup, MinGW-w64 и NSIS 3.11. Установите rustup, затем в корне проекта выполните

```sh
sudo apt install build-essential gcc-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 nsis
rustup target add x86_64-pc-windows-gnu
cargo fetch --locked --target x86_64-pc-windows-gnu
sh build-release.sh
```

В PATH нужны x86_64-w64-mingw32-gcc, ar и windres с тем же префиксом. Скрипт создаёт или обновляет **соседнюю** папку ../v110 с AimStudio.exe и AimStudio-Setup-1.10-x64.exe по исходной схеме setup.nsi. Для сборки только приложения без NSIS используйте

```sh
cargo build --locked --release --target x86_64-pc-windows-gnu
cargo test --locked
```

Приложение находится в target/x86_64-pc-windows-gnu/release/. Тесты выполняются на хосте. Cargo загружает зависимости по Cargo.lock, их исходники не входят в архив.

## Устройство проекта

Исходный код и интерфейс находятся в src/. Скрипт build.rs встраивает pack/ и studio_sounds/, компилирует win.rc. Сохраните структуру каталогов, регистр имён и исходные байты ресурсов. reticles.bin и signatures.bin — данные приложения. Файлы оформления, шрифты, каталоги и обложки уже подготовлены. README.txt и SOURCES.txt сохранены как исторические документы версии 1.5. Инструкции сборки выше относятся к 1.10.

## Лицензирование

Собственный код Aim Studio распространяется по лицензии Apache License 2.0 — см. [LICENSE](LICENSE) и [NOTICE](NOTICE). Copyright (c) 2026 fiuwak.

Сторонние компоненты и материалы сохраняют собственные лицензии и условия. См. THIRD_PARTY.md, licenses/, fonts/LICENSE.txt, audio-notices.txt, SOURCES.txt, catalog.json и community.json. При распространении сохраняйте лицензионные уведомления. Проверка зависимостей относится к целевой сборке Windows GNU.
