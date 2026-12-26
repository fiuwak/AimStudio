use super::*;
use std::os::windows::process::CommandExt;
use std::process::Command;
use tao::platform::windows::WindowBuilderExtWindows;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
const SITE: &str = "https://yanori.gg/kovaaks/themes";
enum Msg {
    Ui(String),

    Audio(Result<()>),
    Downloaded(Result<String>),
    Catalog(Result<Vec<V>>),
    Cover(u64, Option<resvg::tiny_skia::Pixmap>),
    Done(Result<P>),
}
fn find(home: &Path) -> P {
    let saved = fs::read_to_string(home.join("game.txt")).unwrap_or_default();
    if !saved.is_empty() && valid(Path::new(&saved)) {
        return saved.into();
    }
    let mut roots = vec![
        P::from(r"C:\Program Files (x86)\Steam"),
        P::from(r"D:\Games\Steam"),
        P::from(r"D:\SteamLibrary"),
    ];
    if let Ok(key) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
    {
        if let Ok(path) = key.get_value::<String, _>("SteamPath") {
            roots.insert(0, path.into());
        }
    }
    for root in roots.clone() {
        if let Ok(v) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for l in v.lines() {
                let f = l.split('"').collect::<Vec<_>>();
                if f.get(1) == Some(&"path") && f.len() > 3 {
                    roots.push(f[3].replace(r"\\", r"\").into())
                }
            }
        }
    }
    for root in roots {
        let p = root.join("steamapps/common/FPSAimTrainer");
        if valid(&p) {
            return p;
        }
    }
    P::new()
}
fn closed() -> Result<()> {
    let task = Command::new(
        P::from(std::env::var_os("SystemRoot").context("SystemRoot")?)
            .join("System32/tasklist.exe"),
    )
    .creation_flags(0x08000000)
    .args(["/FO", "CSV", "/NH"])
    .output()
    .context("Не удалось проверить запуск игры")?;
    ensure!(task.status.success(), "Не удалось проверить запуск игры");
    ensure!(
        !String::from_utf8_lossy(&task.stdout)
            .to_ascii_lowercase()
            .lines()
            .any(|l| l.trim_start_matches('"').starts_with("fpsaimtrainer")),
        "Закрой KovaaK’s и повтори"
    );
    Ok(())
}

use tao::{
    event::{ElementState, MouseButton},
    platform::windows::WindowExtWindows,
    window::{CursorIcon, Window},
};
use ui::Ui;
use windows_sys::Win32::Graphics::Gdi::*;

fn allow_exit(ui: &Ui) -> bool {
    !ui.editor.changed()
        || rfd::MessageDialog::new()
            .set_title("Aim Studio")
            .set_description(
                "Закрыть приложение и потерять несохранённые изменения цветов и свечения?",
            )
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
}
fn pick(win: &Window, rgb: [u8; 3]) -> Option<[u8; 3]> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
    };
    let [r, g, b] = rgb;
    let mut colors = [0xffffffu32; 16];
    let mut d = CHOOSECOLORW {
        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as _,
        hwndOwner: win.hwnd() as _,
        rgbResult: u32::from_le_bytes([r, g, b, 0]),
        lpCustColors: colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut d) } == 0 {
        return None;
    }
    let [r, g, b, _] = d.rgbResult.to_le_bytes();
    Some([r, g, b])
}
fn refresh(ui: &mut Ui, dir: &Path) {
    let game = &ui.game;
    let d = if valid(game) {
        read(&saves(game).join(PROFILE)).unwrap_or_default()
    } else {
        V::Null
    };

    ui.current = ui::arena::from_profile(&d);
    let ini = if valid(game) {
        extras::ini(&saves(game).join("weaponsettings.ini")).unwrap_or_default()
    } else {
        String::new()
    };
    ui.aim_rgb = editor::weapon_color(&ini, "CrosshairColor");
    ui.aim_scale = ini
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("CrosshairScale=")?
                .parse::<f32>()
                .ok()
        })
        .filter(|v| v.is_finite())
        .unwrap_or(1.)
        .clamp(0.01, 30.);
    ui.active = d["stringSettings"][NAME]
        .as_str()
        .unwrap_or_default()
        .into();
    ui.items = ui.library_index.load(dir, &ui.active);
}
fn log(home: &Path, s: &str) {
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(home.join("startup.log"))
    {
        let _ = writeln!(file, "{s}");
    }
}
fn draw(win: &Window, ui: &Ui) -> Result<()> {
    if ui.pixels.is_empty() {
        return Ok(());
    }
    let mut info = BITMAPINFO::default();
    let b = &mut info.bmiHeader;
    b.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    b.biWidth = ui.width as i32;
    b.biHeight = -(ui.height as i32);
    b.biPlanes = 1;
    b.biBitCount = 32;
    ensure!(
        ui.pixels.len() == ui.width as usize * ui.height as usize * 4,
        "Некорректный размер кадра"
    );
    // Top-down 32-bit DIB. The window and pixel buffer outlive the synchronous blit.
    unsafe {
        let hwnd = win.hwnd() as _;
        let dc = GetDC(hwnd);
        ensure!(!dc.is_null(), "Нет контекста окна");
        let (w, h) = (ui.width as i32, ui.height as i32);
        let n = StretchDIBits(
            dc,
            0,
            0,
            w,
            h,
            0,
            0,
            w,
            h,
            ui.pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        ReleaseDC(hwnd, dc);
        ensure!(n > 0, "Не удалось вывести кадр")
    }
    Ok(())
}
type Geometry = (tao::dpi::PhysicalPosition<i32>, tao::dpi::PhysicalSize<u32>);
fn toggle_size(win: &Window, restore: &mut Option<Geometry>) -> Result<()> {
    if win.is_maximized() {
        win.set_maximized(false);
        return Ok(());
    }
    let (pos, size) = if let Some(old) = restore.take() {
        old
    } else {
        let mut m = MONITORINFO::default();
        m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        // Use the nearest monitor's usable area without covering its taskbar.
        unsafe {
            let monitor = MonitorFromWindow(win.hwnd() as _, MONITOR_DEFAULTTONEAREST);
            ensure!(
                GetMonitorInfoW(monitor, &mut m) != 0,
                "Не удалось получить размер рабочего стола"
            );
        }
        *restore = Some((win.outer_position()?, win.inner_size()));
        let r = m.rcWork;
        (
            tao::dpi::PhysicalPosition::new(r.left, r.top),
            tao::dpi::PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32),
        )
    };
    win.set_outer_position(pos);
    win.set_inner_size(size);
    Ok(())
}
fn update(win: &Window, ui: &mut Ui) -> Result<()> {
    let size = win.inner_size();
    if size.width == 0 || size.height == 0 {
        return Ok(());
    }

    ui.paint(size.width, size.height)?;
    draw(win, ui)?;
    win.request_redraw();
    Ok(())
}
pub fn start() -> Result<()> {
    let local = P::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?);
    let home = local.join("AimStudio");
    let themes = home.join("Themes");

    for d in [&themes, &home.join("Backups")] {
        fs::create_dir_all(d)?
    }
    let _lock = fs::File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(home.join("app.lock"))?;
    _lock
        .try_lock()
        .context("Возможно, Aim Studio уже открыта")?;
    let _ = fs::write(
        home.join("startup.log"),
        "Aim Studio 1.10 • native Rust UI\n",
    );
    let mut ui = Ui::new(find(&home));
    let favfile = home.join("favorites18.json");
    ui.favorites = read(&favfile)
        .ok()
        .and_then(|x| serde_json::from_value(x).ok())
        .unwrap_or_default();
    ui.favorites
        .retain(|v| soundsets::Tone::decode(*v).is_some());
    refresh(&mut ui, &themes);
    log(&home, "Assets loaded");
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let win = WindowBuilder::new()
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_title("Aim Studio 1.10  •  KovaaK’s")
        .with_window_icon(
            tao::window::Icon::from_rgba(include_bytes!("../studio.rgba").to_vec(), 64, 64).ok(),
        )
        .with_inner_size(LogicalSize::new(1100., 760.))
        .with_min_inner_size(LogicalSize::new(880., 580.))
        .build(&events)?;

    let proxy = events.create_proxy();
    ui.list = catalog::cached(&home);
    let mut loading = false;
    let mut audio = false;
    let mut stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut pointer = (-1., -1.);
    let mut pressed: Option<String> = None;
    let mut restore = None;
    let mut last_click: Option<(std::time::Instant, f64, f64)> = None;
    update(&win, &mut ui)?;
    log(&home, "First frame drawn");
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let mut note = String::new();
        let handle = || -> Result<()> {
            match event {
                Event::RedrawRequested(_) => {
                    if !win.is_minimized() {
                        draw(&win, &ui)?;
                    }
                    return Ok(());
                }
                Event::WindowEvent {
                    event: WindowEvent::CursorMoved { position, .. },
                    ..
                } => {
                    pointer = (position.x, position.y);
                    if !ui.busy && pressed.as_ref().is_some_and(|s| s.starts_with("level:")) {
                        if let Some(level) = ui
                            .hit(pointer)
                            .and_then(|k| k.strip_prefix("level:")?.parse::<usize>().ok())
                        {
                            if ui.tone.level != level {
                                ui.tone.level = level;
                                ui.status.clear();
                                ui.error = false;
                                update(&win, &mut ui)?;
                            }
                        }
                    }
                    if !ui.busy && pressed.as_ref().is_some_and(|s| s.starts_with("amount:")) {
                        if let Some(value) = ui
                            .hit(pointer)
                            .and_then(|k| k.strip_prefix("amount:")?.parse::<f64>().ok())
                        {
                            if ui.editor.fields[ui.editor.selected].glow != value / 10. {
                                ui.editor.edit(None, Some(value / 10.));
                                ui.status.clear();
                                ui.error = false;
                                update(&win, &mut ui)?;
                            }
                        }
                    }
                    if !ui.busy {
                        if let Some(("rgb0" | "rgb1" | "rgb2", _)) =
                            pressed.as_deref().and_then(|s| s.split_once(':'))
                        {
                            if let Some(action) = ui.hit(pointer) {
                                if action.get(..5) == pressed.as_deref().and_then(|s| s.get(..5)) {
                                    let channel = (action.as_bytes()[3] - b'0') as usize;
                                    let value = action[5..].parse::<u8>()?;
                                    let mut rgb = ui.editor.fields[ui.editor.selected].rgb;
                                    if rgb[channel] != value {
                                        rgb[channel] = value;
                                        ui.editor.edit(Some(rgb), None);
                                        ui.status.clear();
                                        ui.error = false;
                                        update(&win, &mut ui)?;
                                    }
                                }
                            }
                        }
                    }
                    let over = ui
                        .hit(pointer)
                        .filter(|id| matches!(id.as_str(), "close" | "min" | "max"))
                        .unwrap_or_default();
                    if over != ui.hover {
                        ui.hover = over;
                        update(&win, &mut ui)?;
                    }
                    win.set_cursor_icon(if ui.hit(pointer).is_some() {
                        CursorIcon::Hand
                    } else {
                        CursorIcon::Default
                    });
                    return Ok(());
                }
                Event::WindowEvent {
                    event: WindowEvent::CursorLeft { .. },
                    ..
                } => {
                    pointer = (-1., -1.);
                    if !ui.hover.is_empty() {
                        ui.hover.clear();
                        update(&win, &mut ui)?;
                    }
                    pressed = None;
                    return Ok(());
                }
                Event::WindowEvent {
                    event: WindowEvent::MouseWheel { delta, .. },
                    ..
                } if !ui.busy
                    && ui.tab == "catalog"
                    && matches!(ui.kind, 1 | 2)
                    && ui.focus.is_none() =>
                {
                    let y = match delta {
                        tao::event::MouseScrollDelta::LineDelta(_, y) => y as f64,
                        tao::event::MouseScrollDelta::PixelDelta(p) => p.y,
                        _ => return Ok(()),
                    };
                    if y < 0. {
                        ui.extra_page += 1;
                    } else if y > 0. {
                        ui.extra_page = ui.extra_page.saturating_sub(1);
                    }
                    return update(&win, &mut ui);
                }
                Event::WindowEvent {
                    event:
                        WindowEvent::MouseInput {
                            button: MouseButton::Left,
                            state,
                            ..
                        },
                    ..
                } => {
                    if state == ElementState::Pressed {
                        pressed = ui.hit(pointer);
                        if ui.drag_area(pointer) {
                            if last_click.take().is_some_and(|(t, x, y)| {
                                t.elapsed().as_millis() < 500
                                    && (x - pointer.0).abs() < 6.
                                    && (y - pointer.1).abs() < 6.
                            }) {
                                toggle_size(&win, &mut restore)?;
                                ui.maximized = restore.is_some();
                            } else {
                                last_click =
                                    Some((std::time::Instant::now(), pointer.0, pointer.1));
                                if restore.is_none() {
                                    let _ = win.drag_window();
                                }
                            }
                        } else {
                            last_click = None;
                        }
                    } else if let Some(cmd) = pressed.take() {
                        if ui.hit(pointer).as_ref() == Some(&cmd) {
                            let _ = proxy.send_event(Msg::Ui(cmd));
                        }
                    }
                    return Ok(());
                }
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    if !ui.busy {
                        if allow_exit(&ui) {
                            *flow = ControlFlow::Exit;
                        }
                        return Ok(());
                    } else {
                        note = "Дождись завершения операции".into()
                    }
                }
                Event::WindowEvent {
                    event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                    ..
                } => return update(&win, &mut ui),
                Event::WindowEvent {
                    event: WindowEvent::KeyboardInput { event, .. },
                    ..
                } if !ui.busy
                    && event.state == ElementState::Pressed
                    && (ui.focus.is_some() || ui.tab == "catalog" && ui.kind > 0) =>
                {
                    use tao::keyboard::KeyCode;
                    if ui.focus.is_some() {
                        match event.physical_key {
                            KeyCode::Escape => ui.focus = None,
                            KeyCode::ArrowRight => ui.step(1),
                            KeyCode::ArrowLeft => ui.step(-1),
                            _ => return Ok(()),
                        }
                        ui.status.clear();
                        ui.error = false;
                        return update(&win, &mut ui);
                    }
                    if ui.kind == 2 && ui.kits {
                        match event.physical_key {
                            KeyCode::Backspace => {
                                ui.query.pop();
                            }
                            KeyCode::Escape => ui.query.clear(),
                            KeyCode::ArrowRight => {
                                ui.extra_page += 1;
                                return update(&win, &mut ui);
                            }
                            KeyCode::ArrowLeft => {
                                ui.extra_page = ui.extra_page.saturating_sub(1);
                                return update(&win, &mut ui);
                            }
                            KeyCode::Enter | KeyCode::NumpadEnter if ui.input_ok() => {
                                ui.query.clear()
                            }
                            _ => {
                                if let Some(t) = event.text {
                                    for c in t.chars().filter(char::is_ascii_digit) {
                                        if ui.query.len() < 5 {
                                            ui.query.push(c);
                                        }
                                    }
                                } else {
                                    return Ok(());
                                }
                            }
                        }
                        if let Ok(hz) = ui.query.parse::<usize>() {
                            if ui.input_ok() {
                                ui.tune(hz);
                            }
                        }
                        ui.status.clear();
                        ui.error = false;
                        return update(&win, &mut ui);
                    }
                    match event.physical_key {
                        KeyCode::Backspace => {
                            ui.query.pop();
                        }
                        KeyCode::Escape => ui.query.clear(),
                        KeyCode::ArrowRight => {
                            ui.extra_page += 1;
                            return update(&win, &mut ui);
                        }
                        KeyCode::ArrowLeft => {
                            ui.extra_page = ui.extra_page.saturating_sub(1);
                            return update(&win, &mut ui);
                        }
                        _ => {
                            if let Some(t) = event.text {
                                ui.query.extend(
                                    t.chars()
                                        .filter(|k| !k.is_control())
                                        .take(36usize.saturating_sub(ui.query.chars().count())),
                                )
                            } else {
                                return Ok(());
                            }
                        }
                    }
                    ui.extra_page = 0;
                    return update(&win, &mut ui);
                }
                Event::UserEvent(Msg::Audio(r)) => {
                    audio = false;
                    ui.playing = None;
                    if let Err(e) = r {
                        return Err(e);
                    }
                    if ui.status.starts_with("Воспроизведение") || ui.status == "Остановка…"
                    {
                        ui.status.clear();
                        ui.error = false;
                    }
                    return update(&win, &mut ui);
                }
                Event::UserEvent(Msg::Ui(cmd)) => {
                    if ui.busy {
                        return Ok(());
                    }
                    let (action, arg) = cmd.split_once(':').unwrap_or((&cmd, ""));
                    let n = arg.parse::<usize>().unwrap_or_default();
                    match action {
                        "focus" => {
                            ui.focus = Some(n);
                            ui.zoom = 1;
                        }
                        "unfocus" => ui.focus = None,
                        "step" => ui.step(arg.parse()?),
                        "bg" => ui.bg = n,
                        "tint" => ui.use_profile = n == 1,
                        "zoom" => ui.zoom = n,
                        "library" | "home" | "editor" | "catalog" | "section" => ui.focus = None,
                        _ => {}
                    }
                    if matches!(
                        action,
                        "focus" | "unfocus" | "step" | "zoom" | "bg" | "tint"
                    ) {
                        ui.status.clear();
                        ui.error = false;
                        return update(&win, &mut ui);
                    }
                    let game = &mut ui.game;
                    match cmd.as_str() {
                        "close" => {
                            if allow_exit(&ui) {
                                *flow = ControlFlow::Exit;
                            }
                            return Ok(());
                        }
                        "min" => {
                            win.set_minimized(true);
                            return Ok(());
                        }
                        "max" => {
                            toggle_size(&win, &mut restore)?;
                            ui.maximized = restore.is_some();
                            return Ok(());
                        }
                        "next" => ui.page += 1,
                        "clear" => {
                            ui.query.clear();
                            ui.extra_page = 0
                        }
                        "prevextra" => ui.extra_page = ui.extra_page.saturating_sub(1),
                        "nextextra" => ui.extra_page += 1,
                        _ if action == "themefilter" => {
                            ui.theme_filter = n;
                            ui.extra_page = 0;
                            ui.query.clear();
                        }
                        _ if action == "section" => {
                            if n == 2 && ui.kits && ui.section < 2 {
                                ui.tone.level = 100;
                            }
                            ui.kind = n;
                            ui.query.clear();
                            ui.extra_page = 0;
                        }

                        _ if action == "bank" => {
                            ui.kits = n < 3;
                            ui.section = n;
                            ui.query.clear();
                            ui.sound_style = 0;
                            ui.extra_page = 0;
                            if n < 2 {
                                ui.tone = soundsets::Tone::at(n, 0);
                            } else if n == 2 {
                                if let Some(t) = ui
                                    .favorites
                                    .first()
                                    .and_then(|v| soundsets::Tone::decode(*v))
                                {
                                    ui.tone = t;
                                }
                            }
                        }
                        _ if action == "style" => {
                            ui.sound_style = n;
                            ui.extra_page = 0;
                            ui.query.clear();
                        }
                        _ if action == "tone" => {
                            ui.query.clear();
                            ui.tone = soundsets::Tone::decode(n).context("Неизвестный звук")?;
                        }
                        _ if action == "jump" => {
                            ui.query.clear();
                            ui.section = ui.tone.bank();
                            ui.tone = soundsets::Tone::at(ui.section, n);
                            ui.extra_page = n / 5;
                        }
                        _ if action == "level" => ui.tone.level = n,
                        "lower" | "raise" => {
                            ui.query.clear();
                            ui.tune(if action == "lower" {
                                ui.tone.hz - 1
                            } else {
                                ui.tone.hz + 1
                            });
                        }
                        _ if action == "star" => {
                            soundsets::Tone::decode(n).context("Неизвестный звук")?;
                            let mut list = ui.favorites.clone();
                            if list.contains(&n) {
                                list.retain(|&x| x != n)
                            } else {
                                list.insert(0, n)
                            }
                            let tmp = home.join("favorites18.tmp");
                            fs::write(&tmp, serde_json::to_vec(&list)?)?;
                            fs::rename(tmp, &favfile)?;
                            ui.favorites = list;
                        }
                        "stop" => {
                            stop.store(true, std::sync::atomic::Ordering::Release);
                            extras::stop();
                            note = "Остановка…".into();
                        }
                        _ if action == "bundle" || action == "audition" => {
                            let tone = ui.tone;
                            let tx = proxy.clone();
                            if action == "audition" {
                                ensure!(!audio, "Дождись окончания звука");
                                audio = true;
                                ui.playing = Some(10000 + n);
                                stop =
                                    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                                let flag = stop.clone();
                                note = "Воспроизведение…".into();
                                std::thread::spawn(move || {
                                    let r = (|| -> Result<()> {
                                        for i in 0..5 {
                                            if n != 5 && n != i {
                                                continue;
                                            }
                                            if flag.load(std::sync::atomic::Ordering::Acquire) {
                                                break;
                                            }
                                            let data = tone.encode(i)?;
                                            if flag.load(std::sync::atomic::Ordering::Acquire) {
                                                break;
                                            }
                                            extras::play(&data)?;
                                            if n != 5 || i == 4 {
                                                break;
                                            }
                                            std::thread::sleep(std::time::Duration::from_millis(
                                                170,
                                            ));
                                        }
                                        Ok(())
                                    })();
                                    let _ = tx.send_event(Msg::Audio(
                                        if flag.load(std::sync::atomic::Ordering::Acquire) {
                                            Ok(())
                                        } else {
                                            r
                                        },
                                    ));
                                });
                            } else {
                                ensure!(valid(game), "Укажи папку игры на первой вкладке");
                                let (l, g) = (local.clone(), game.clone());
                                ui.busy = true;
                                std::thread::spawn(move || {
                                    let r = (|| -> Result<P> {
                                        closed()?;
                                        soundsets::install(&l, &g, tone, n)
                                    })();
                                    let _ = tx.send_event(Msg::Done(r));
                                });
                            }
                        }
                        _ if action == "audio" => ui.event = n,
                        _ if action == "extra" => {
                            ensure!(ui.pending.is_none(), "Дождись завершения текущей загрузки");
                            let t = ui.groups[0][n].clone();
                            ui.pending = Some(100000 + n as u64);
                            note = "Добавляем тему…".into();
                            let dir = themes.clone();
                            let tx = proxy.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send_event(Msg::Downloaded(extras::theme(&dir, &t)));
                            });
                        }
                        _ if action == "preview" || action == "use" => {
                            let kind = ui.kind;
                            ensure!(matches!(kind, 2 | 3), "Открой раздел звуков или прицелов");
                            let t = ui.groups[kind - 1][n].clone();
                            let (root, tx) = (home.clone(), proxy.clone());
                            if action == "preview" {
                                ensure!(kind == 2 && !audio, "Дождись окончания звука");
                                audio = true;
                                ui.playing = Some(n);
                                stop =
                                    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                                let flag = stop.clone();
                                note = "Воспроизведение…".into();
                                std::thread::spawn(move || {
                                    let _ = tx.send_event(Msg::Audio(
                                        extras::asset(&root, &t, kind, n).and_then(|b| {
                                            if flag.load(std::sync::atomic::Ordering::Acquire) {
                                                Ok(())
                                            } else {
                                                extras::play(&b)
                                            }
                                        }),
                                    ));
                                });
                            } else {
                                ensure!(valid(game), "Укажи папку игры на первой вкладке");
                                let (l, g, event) = (local.clone(), game.clone(), ui.event);
                                ui.busy = true;
                                std::thread::spawn(move || {
                                    let r = extras::asset(&root, &t, kind, n).and_then(|data| {
                                        closed()?;
                                        extras::apply(&l, &g, &t, kind, event, data)
                                    });
                                    let _ = tx.send_event(Msg::Done(r));
                                });
                            }
                        }
                        "savecolors" => {
                            ensure!(valid(game), "Укажи папку игры на первой вкладке");
                            ensure!(ui.editor.changed(), "Все изменения уже сохранены");
                            let (l, g, tx, ed) = (
                                local.clone(),
                                game.clone(),
                                proxy.clone(),
                                ui.editor.clone(),
                            );
                            ui.busy = true;
                            std::thread::spawn(move || {
                                let _ = tx
                                    .send_event(Msg::Done(closed().and_then(|_| ed.save(&l, &g))));
                            });
                        }
                        "discard" => ui.editor = editor::Editor::load(&local, game),
                        _ if action == "select" => ui.editor.selected = n,
                        _ if action == "group" => {
                            ui.editor.selected = editor::FIELDS
                                .iter()
                                .position(|x| x.3 == n)
                                .unwrap_or_default()
                        }
                        _ if action == "glow" || action == "amount" => {
                            let ed = &mut ui.editor;
                            let glow = if action == "glow" {
                                ed.fields[ed.selected].glow + arg.parse::<f64>()? / 10.
                            } else {
                                n as f64 / 10.
                            };
                            ed.edit(None, Some(glow));
                            if ed.selected == 2 && ed.width == 0. {
                                note = "Увеличь толщину, чтобы контур стал виден.".into()
                            }
                        }
                        _ if action == "width" => {
                            let ed = &mut ui.editor;
                            ed.width = if arg == "0" {
                                0.
                            } else {
                                ((ed.width * 10.).round() + arg.parse::<f64>()?).clamp(0., 100.)
                                    / 10.
                            };
                            ed.width_changed = true;
                        }
                        _ if matches!(action, "rgb0" | "rgb1" | "rgb2") => {
                            let mut rgb = ui.editor.fields[ui.editor.selected].rgb;
                            rgb[(action.as_bytes()[3] - b'0') as usize] = arg.parse::<u8>()?;
                            ui.editor.edit(Some(rgb), None);
                        }
                        _ if action == "swatch" => ui.editor.edit(Some(ui::SWATCH[n]), None),
                        "pick" => {
                            if let Some(c) = pick(&win, ui.editor.fields[ui.editor.selected].rgb) {
                                ui.editor.edit(Some(c), None)
                            }
                        }
                        "sync" => ui.editor.sync = !ui.editor.sync,
                        "look" => {
                            ui.editor.look = !ui.editor.look;
                            ui.editor.look_changed = true
                        }
                        "hit" => {
                            ui.editor.hit = !ui.editor.hit;
                            ui.editor.hit_changed = true
                        }
                        "prev" => ui.page = ui.page.saturating_sub(1),
                        "browser" => {
                            Command::new("explorer.exe").arg(SITE).spawn()?;
                        }

                        "more" => ui.cp += 1,
                        "back" => ui.cp = ui.cp.saturating_sub(1),
                        "catalog" | "home" | "library" | "editor" => {
                            if cmd == "editor" && !valid(game) {
                                note =
                                    "Это предпросмотр. На первой вкладке выбери папку игры.".into();
                            }
                            if cmd == "editor" && !ui.editor.changed() {
                                ui.editor = editor::Editor::load(&local, game)
                            }
                            ui.tab = cmd.clone();
                            if ui.tab == "catalog" && ui.kind == 2 && ui.kits && ui.section < 2 {
                                ui.tone.level = 100;
                            }
                        }
                        "reload" => {
                            if loading {
                                return Ok(());
                            }
                            loading = true;
                            note = "Обновляем список тем…".into();
                            let tx = proxy.clone();
                            let root = home.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send_event(Msg::Catalog(catalog::refresh(&root)));
                            });
                        }
                        _ if cmd.starts_with("get:") => {
                            ensure!(ui.pending.is_none(), "Дождись завершения текущей загрузки");
                            let idx = cmd[4..].parse::<usize>()?;
                            let t = ui.list.get(idx).context("Обнови каталог")?.clone();
                            ui.pending = t["id"].as_u64();
                            note = "Скачиваем тему с Yanori…".into();
                            let dir = themes.clone();
                            let tx = proxy.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send_event(Msg::Downloaded(catalog::download(&t, &dir)));
                            });
                        }
                        "choose" => {
                            ensure!(
                                !valid(game) || !ui.editor.changed(),
                                "Сначала сохрани или сбрось изменения в редакторе"
                            );
                            if let Some(mut p) = rfd::FileDialog::new()
                                .set_title("Выберите папку с FPSAimTrainer.exe")
                                .pick_folder()
                            {
                                if !valid(&p) && p.parent().is_some_and(valid) {
                                    p.pop();
                                }
                                ensure!(valid(&p), "В этой папке нет FPSAimTrainer.exe");
                                fs::write(home.join("game.txt"), p.to_string_lossy().as_bytes())?;
                                *game = p;
                            }
                        }
                        "backup" => {
                            Command::new("explorer.exe")
                                .arg(home.join("Backups"))
                                .spawn()?;
                        }
                        "import" => {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("KovaaK’s JSON", &["json"])
                                .pick_file()
                            {
                                let name = import(&themes, &p)?;
                                note = if ui.items.iter().any(|a| a["name"] == name) {
                                    format!("Уже в скачанных • {name}")
                                } else {
                                    format!("Добавлена тема {name}")
                                };
                            }
                        }
                        _ if cmd == "install" || cmd.starts_with("apply:") => {
                            ensure!(valid(&game), "Укажи папку игры на первой вкладке");
                            ensure!(
                                !ui.editor.changed(),
                                "Сначала сохрани или сбрось изменения в редакторе"
                            );
                            let theme = if let Some(name) = cmd.strip_prefix("apply:") {
                                ensure!(
                                    !name.contains(['/', '\\', ':']) && name.len() < 140,
                                    "Некорректное имя"
                                );
                                let p = themes.join(format!("{name}.json"));
                                ensure!(validate(&read(&p)?)? == name, "Проверь файл темы");
                                Some(p)
                            } else {
                                None
                            };
                            let (l, g, tx) = (local.clone(), game.clone(), proxy.clone());
                            ui.busy = true;
                            std::thread::spawn(move || {
                                let r = closed().and_then(|_| commit(&l, &g, theme.as_deref()));
                                let _ = tx.send_event(Msg::Done(r));
                            });
                        }
                        _ => {}
                    }
                }

                Event::UserEvent(Msg::Downloaded(r)) => {
                    ui.pending = None;
                    let name = r.context(
                        "Не удалось скачать тему. Проверь интернет или используй импорт JSON",
                    )?;
                    note = if ui.items.iter().any(|a| a["name"] == name) {
                        format!("Уже в скачанных • {name}")
                    } else {
                        format!("Скачано • {name}")
                    };
                    refresh(&mut ui, &themes);
                    ui.page = ui.items.iter().position(|a| a["name"] == name).unwrap_or(0) / 6;
                }
                Event::UserEvent(Msg::Catalog(r)) => {
                    loading = false;
                    ui.list =
                        r.context("Не удалось обновить Yanori. Сохранённый каталог доступен")?;
                    ui.cp = 0;
                    note = format!("Каталог обновлён • {}", ui.list.len());
                }
                Event::UserEvent(Msg::Cover(id, img)) => {
                    ui.images.insert(id, img);
                    if ui.tab == "catalog" && ui.kind == 0 {
                        update(&win, &mut ui)?;
                    }
                    return Ok(());
                }
                Event::UserEvent(Msg::Done(r)) => {
                    ui.busy = false;
                    r?;
                    if ui.tab == "editor" {
                        let selected = ui.editor.selected;
                        let sync = ui.editor.sync;
                        ui.editor = editor::Editor::load(&local, &ui.game);
                        ui.editor.selected = selected;
                        ui.editor.sync = sync;
                    }
                    note = "Готово! Копия сохранена. Можно запускать KovaaK’s.".into();
                }
                _ => return Ok(()),
            }

            if ui.tab == "catalog" && ui.kind == 0 {
                for t in ui.list.iter().skip(ui.cp * 6).take(6) {
                    let id = t["id"].as_u64().unwrap();
                    if let std::collections::hash_map::Entry::Vacant(slot) = ui.images.entry(id) {
                        let img = catalog::cover(id);
                        if img.is_none() {
                            let tx = proxy.clone();
                            let entry = t.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send_event(Msg::Cover(id, catalog::fresh_cover(&entry)));
                            });
                        }
                        slot.insert(img);
                    }
                }
            }
            ui.status = note;
            ui.error = false;
            refresh(&mut ui, &themes);
            update(&win, &mut ui)
        };
        if let Err(e) = handle() {
            log(&home, &format!("Error: {e:#}"));
            ui.status = e.to_string();
            ui.error = true;
            if update(&win, &mut ui).is_err() {
                rfd::MessageDialog::new()
                    .set_title("Aim Studio 1.10")
                    .set_description(format!("Ошибка вывода: {e:#}"))
                    .show();
                *flow = ControlFlow::Exit;
            }
        }
    })
}
