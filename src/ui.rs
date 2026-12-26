use super::*;
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;
#[path = "icons.rs"]
mod icons;
#[path = "panels.rs"]
mod panels;
pub use panels::SWATCH;
#[path = "arena.rs"]
pub mod arena;
#[path = "gallery.rs"]
mod gallery;
#[path = "sounds_ui.rs"]
mod sounds_ui;
pub struct Ui {
    pub library_index: distinct::Library,
    pub kits: bool,
    pub section: usize,
    pub favorites: Vec<usize>,
    pub sound_style: usize,
    pub tone: soundsets::Tone,
    pub playing: Option<usize>,
    pub editor: editor::Editor,
    pub kind: usize,
    pub theme_filter: usize,
    pub groups: Vec<Vec<V>>,
    pub query: String,
    pub extra_page: usize,
    pub event: usize,
    reticles: Vec<gallery::Reticle>,
    cache: gallery::Cache,
    pub focus: Option<usize>,
    pub current: V,
    pub bg: usize,
    pub zoom: usize,
    pub use_profile: bool,
    pub aim_scale: f32,
    pub aim_rgb: [u8; 3],
    pub tab: String,
    pub hover: String,
    pub maximized: bool,
    pub page: usize,
    pub items: Vec<V>,
    pub active: String,
    pub status: String,
    pub error: bool,
    pub busy: bool,
    pub list: Vec<V>,
    pub cp: usize,
    pub pending: Option<u64>,
    pub images: std::collections::HashMap<u64, Option<tiny_skia::Pixmap>>,
    pub game: P,
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    scale: f32,
    offset: f32,
    top: f32,
    svg: String,
    buttons: Vec<(i32, i32, i32, i32, String)>,
    opt: usvg::Options<'static>,
}
const L: &str = "#d1bbff";
const TXT: &str = "#eeeaf5";
const MUTED: &str = "#c7c1d1";
fn safe(s: &str, n: usize) -> String {
    let mut cut = s
        .chars()
        .take(n)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>();
    if cut.len() < s.len() {
        cut.push('…')
    }
    cut.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
impl Ui {
    pub fn new(game: P) -> Self {
        let mut opt = usvg::Options::default();
        for f in [
            include_bytes!("../fonts/NotoSans-Regular.ttf").as_slice(),
            include_bytes!("../fonts/NotoSans-Bold.ttf").as_slice(),
        ] {
            opt.fontdb_mut().load_font_data(f.to_vec())
        }
        opt.font_family = "Noto Sans".into();
        Self {
            library_index: Default::default(),
            editor: editor::Editor::default(),
            kits: true,
            sound_style: 0,
            section: 0,
            favorites: vec![],
            tone: Default::default(),
            playing: None,
            kind: 0,
            theme_filter: 0,
            groups: extras::items(),
            query: String::new(),
            extra_page: 0,
            event: 0,
            reticles: gallery::load(),
            cache: Default::default(),
            focus: None,
            current: V::Null,
            bg: 0,
            zoom: 1,
            use_profile: true,
            aim_scale: 1.,
            aim_rgb: [255; 3],
            game,
            opt,
            tab: "home".into(),
            hover: String::new(),
            maximized: false,
            page: 0,
            items: vec![],
            active: String::new(),
            status: String::new(),
            error: false,
            busy: false,
            list: catalog::snapshot(),
            cp: 0,
            pending: None,
            images: Default::default(),
            pixels: vec![],
            width: 0,
            height: 0,
            scale: 1.,
            offset: 0.,
            top: 0.,
            svg: String::new(),
            buttons: vec![],
        }
    }
    pub fn hit(&self, p: (f64, f64)) -> Option<String> {
        if self.busy {
            return None;
        }
        let x = ((p.0 as f32 - self.offset) / self.scale) as i32;
        let header = p.1 < 84. * self.scale as f64;
        let y = if header {
            (p.1 as f32 / self.scale) as i32
        } else {
            ((p.1 as f32 - self.top) / self.scale) as i32
        };
        self.buttons
            .iter()
            .rev()
            .find(|(a, b, w, h, _)| {
                (*b < 84) == header && x >= *a && x < a + w && y >= *b && y < b + h
            })
            .map(|r| r.4.clone())
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, fill: &str) {
        let _ = write!(
            self.svg,
            "<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='{fill}'/>"
        );
    }
    fn text(&mut self, x: i32, y: i32, size: i32, color: &str, s: &str, bold: bool, center: bool) {
        let weight = if bold { 700 } else { 400 };
        let anchor = if center { "middle" } else { "start" };
        let _=write!(self.svg,"<text x='{x}' y='{y}' font-size='{size}' font-weight='{weight}' fill='{color}' text-anchor='{anchor}'>{s}</text>");
    }
    fn icon(&mut self, x: i32, y: i32, id: &str, c: &str) {
        let path = icons::icon(id);
        let _=write!(self.svg,"<path transform='translate({x} {y})' d='{path}' fill='none' stroke='{c}' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'/>");
    }
    fn btn(&mut self, x: i32, y: i32, w: i32, title: &str, cmd: &str, primary: bool) {
        let (bg, fg) = if primary {
            (L, "#341853")
        } else {
            ("#48385e", "#f4eaff")
        };
        self.rect(x, y, w, 48, 24, bg);
        self.text(x + w / 2, y + 30, 15, fg, title, true, true);
        self.buttons.push((x, y, w, 48, cmd.into()))
    }
    pub fn drag_area(&self, p: (f64, f64)) -> bool {
        p.0 >= 0.
            && p.1 >= 0.
            && p.1 < 83. * self.scale as f64
            && self.hit(p).is_none()
            && !self.busy
    }
    fn header(&mut self) {
        let inset = (self.offset / self.scale).round() as i32;
        let x = 25 - inset;
        self.rect(x, 22, 40, 40, 15, L);
        self.icon(x + 8, 30, "aim", "#36205b");
        self.text(x + 52, 42, 18, TXT, "Aim Studio", true, false);
        self.text(x + 52, 59, 12, MUTED, "KovaaK’s   ·   1.10", false, false);
        for (x, w, t, id, ic) in [
            (196, 209, "Быстрая настройка", "home", "tune"),
            (406, 125, "Каталог", "catalog", "world"),
            (532, 140, "Редактор", "editor", "paint"),
            (675, 165, "Скачанные", "library", "down"),
        ] {
            if self.tab == id {
                self.rect(x, 19, w, 46, 23, "#4d3d65")
            }
            self.icon(x + 12, 30, ic, L);
            self.text(x + 43, 47, 14, TXT, t, true, false);
            self.buttons.push((x, 19, w, 46, id.into()));
        }
        self.text(819, 47, 12, L, &self.items.len().to_string(), true, true);
        self.rect(852, 22, 40, 40, 20, "#302a3d");
        self.icon(860, 30, "history", L);
        self.buttons.push((852, 22, 40, 40, "backup".into()));
        let start = 944 + inset;
        for (i, (cmd, path)) in [
            ("min", "M-6 0H6"),
            (
                "max",
                if self.maximized {
                    "M-3 -3V-6H6V3H3M-6 -3H3V6H-6Z"
                } else {
                    "M-5 -5H5V5H-5Z"
                },
            ),
            ("close", "M-5 -5L5 5M5 -5L-5 5"),
        ]
        .into_iter()
        .enumerate()
        {
            let cx = start + 22 + i as i32 * 44;
            if self.hover == cmd {
                self.rect(
                    cx - 18,
                    24,
                    36,
                    36,
                    18,
                    if cmd == "close" { "#9c364b" } else { "#433a56" },
                );
            }
            let _=write!(self.svg,"<path transform='translate({cx} 42)' d='{path}' fill='none' stroke='#eeeaf5' stroke-width='1.5' stroke-linejoin='round' stroke-linecap='round'/>");
            self.buttons.push((cx - 21, 19, 42, 46, cmd.into()));
        }
        self.rect(-inset, 83, 1100 + 2 * inset, 1, 0, "#312c3b");
    }
    fn home(&mut self) {
        self.text(44, 144, 33, TXT, "Быстрая настройка", false, false);
        if !self.active.is_empty() {
            self.text(
                867,
                140,
                14,
                L,
                &format!("Тема  ·  {}", safe(&self.active, 26)),
                true,
                true,
            )
        }
        self.svg.push_str("<defs><linearGradient id='card'><stop stop-color='#302541'/><stop offset='1' stop-color='#4a3675'/></linearGradient></defs>");
        self.rect(44, 172, 1012, 284, 32, "url(#card)");
        self.svg.push_str(include_str!("art.svg"));
        self.text(82, 218, 14, L, "КОМПЛЕКТ  ДЛЯ  KOVAAK’S", true, false);
        self.text(80, 292, 64, TXT, "143AC", true, false);
        self.text(
            82,
            333,
            17,
            TXT,
            "161 тема, 637 звуков и 6 файлов настроек",
            false,
            false,
        );
        self.btn(82, 374, 170, "Заменить", "install", true);
        self.icon(54, 476, "info", "#b7efce");
        self.text(
            90,
            494,
            15,
            "#b7efce",
            "Закрой игру перед заменой. Твоя чувствительность, DPI и FOV сохранятся.",
            false,
            false,
        );
        for (y, ic, title) in [
            (520, "folder", "Папка игры"),
            (622, "shield", "Резервные копии"),
        ] {
            self.rect(44, y, 1012, 88, 24, "#23212c");
            self.rect(
                68,
                y + 21,
                46,
                46,
                23,
                if y == 520 { "#413551" } else { "#253e36" },
            );
            self.icon(79, y + 32, ic, if y == 520 { L } else { "#b7efce" });
            self.text(132, y + 38, 17, TXT, title, true, false);
        }
        let picked = !self.game.as_os_str().is_empty();
        let path = if picked {
            safe(&self.game.to_string_lossy(), 70)
        } else {
            "Укажи папку с FPSAimTrainer.exe".into()
        };
        self.text(132, 581, 14, MUTED, &path, false, false);
        self.btn(
            878,
            540,
            152,
            if picked {
                "Изменить"
            } else {
                "Выбрать"
            },
            "choose",
            false,
        );
        self.text(
            132,
            683,
            14,
            MUTED,
            "Перед каждой заменой сохраняем исходные файлы.",
            false,
            false,
        );
        self.btn(854, 642, 176, "Открыть папку", "backup", false);
    }
    fn library(&mut self) {
        self.text(44, 144, 33, TXT, "Скачанные темы", false, false);
        self.btn(864, 104, 192, "+  Импорт JSON", "import", false);
        if self.items.is_empty() {
            self.rect(44, 185, 1012, 400, 32, "#23212c");
            self.rect(514, 248, 72, 72, 36, "#443653");
            self.icon(538, 272, "paint", L);
            self.text(550, 379, 26, TXT, "Здесь появятся твои темы", true, true);
            self.text(
                550,
                422,
                16,
                MUTED,
                "Скачай тему на Yanori или добавь свой файл JSON.",
                false,
                true,
            );
            self.btn(430, 470, 240, "Открыть каталог", "catalog", true);
            return;
        }
        let pages = self.items.len().div_ceil(6);
        self.page = self.page.min(pages - 1);
        for (i, t) in self
            .items
            .clone()
            .into_iter()
            .skip(self.page * 6)
            .take(6)
            .enumerate()
        {
            let x = 44 + i as i32 % 3 * 342;
            let y = 175 + i as i32 / 3 * 232;
            let name = t["name"].as_str().unwrap_or_default();
            self.rect(x, y, 328, 220, 22, "#23212c");
            self.buttons.push((
                x + 7,
                y + 6,
                314,
                145,
                format!("focus:{}", self.page * 6 + i),
            ));
            self.text(x + 16, y + 146, 16, TXT, &safe(name, 26), true, false);
            let active = name == self.active;
            self.btn(
                x + 12,
                y + 160,
                304,
                if active {
                    "Выбрана  ·  Применить снова"
                } else {
                    "Применить тему"
                },
                &format!("apply:{name}"),
                active,
            );
        }
        if self.page > 0 {
            self.btn(44, 651, 145, "Назад", "prev", false)
        }
        if self.page + 1 < pages {
            self.btn(911, 651, 145, "Далее", "next", false)
        }
        self.text(
            550,
            681,
            15,
            MUTED,
            &format!(
                "{} / {}     ·     Закрой игру перед применением",
                self.page + 1,
                pages
            ),
            false,
            true,
        );
    }
    fn catalog(&mut self) {
        let total = self.list.len();
        let pages = total.div_ceil(6);
        self.cp = self.cp.min(pages.saturating_sub(1));
        for i in 0..6 {
            let idx = self.cp * 6 + i;
            let Some(t) = self.list.get(idx) else { break };
            let name = t["name"].as_str().unwrap_or_default().to_string();
            let id = t["id"].as_u64().unwrap();
            let present = catalog::key(t).is_some_and(|s| self.library_index.contains(&s));
            let x = 44 + (i % 3) as i32 * 342;
            let y = 158 + (i / 3) as i32 * 244;
            self.rect(x, y, 328, 232, 22, "#23212c");
            self.rect(x + 10, y + 9, 308, 128, 12, "#3e354e");
            self.text(x + 164, y + 80, 14, MUTED, "Yanori", true, true);
            self.text(x + 15, y + 163, 15, TXT, &safe(&name, 30), true, false);
            if present {
                self.btn(x + 12, y + 174, 304, "В скачанных темах", "library", false)
            } else if self.pending == Some(id) {
                self.btn(x + 12, y + 174, 304, "Скачивание…", "wait", false)
            } else {
                self.btn(x + 12, y + 174, 304, "Скачать", &format!("get:{idx}"), true)
            }
        }
        if self.cp > 0 {
            self.btn(44, 652, 145, "Назад", "back", false)
        }
        if self.cp + 1 < pages {
            self.btn(911, 652, 145, "Далее", "more", false)
        }
        self.text(
            550,
            682,
            16,
            MUTED,
            &format!("Страница {} из {}", self.cp + 1, pages),
            false,
            true,
        );
    }
    fn pictures(&mut self, canvas: &mut tiny_skia::Pixmap) {
        let s = self.scale;
        for (i, t) in self.list.iter().skip(6 * self.cp).take(6).enumerate() {
            let id = t["id"].as_u64().unwrap();
            let img = self.images.entry(id).or_insert_with(|| catalog::cover(id));
            let Some(img) = img else { continue };
            let x = self.offset + (54. + 342. * (i % 3) as f32) * s;
            let y = self.top + (167. + 244. * (i / 3) as f32) * s;
            let factor = (308. * s / img.width() as f32).max(128. * s / img.height() as f32);
            let mut painter = tiny_skia::PixmapPaint::default();
            painter.quality = tiny_skia::FilterQuality::Bilinear;
            let w = (308. * s).round() as u32;
            let h = (128. * s).round() as u32;
            if let Some(mut out) = tiny_skia::Pixmap::new(w, h) {
                let tr = tiny_skia::Transform::from_scale(factor, factor).post_translate(
                    (w as f32 - img.width() as f32 * factor) * 0.5,
                    (h as f32 - img.height() as f32 * factor) * 0.5,
                );
                out.draw_pixmap(0, 0, img.as_ref(), &painter, tr, None);
                let r = (12. * s).round() as u32;
                for a in 0..r {
                    for b in 0..r {
                        if (r - a).pow(2) + (r - b).pow(2) > r * r {
                            for xx in [a, w - 1 - a] {
                                for yy in [b, h - 1 - b] {
                                    out.pixels_mut()[(yy * w + xx) as usize] =
                                        tiny_skia::PremultipliedColorU8::TRANSPARENT;
                                }
                            }
                        }
                    }
                }
                canvas.draw_pixmap(
                    x.round() as i32,
                    y.round() as i32,
                    out.as_ref(),
                    &Default::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        }
    }
    pub fn paint(&mut self, w: u32, h: u32) -> Result<()> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        self.scale = (w as f32 / 1100.).min(h as f32 / 760.).min(2.5);
        self.offset = (w as f32 - 1100. * self.scale) * 0.5;
        self.top = (h as f32 - 760. * self.scale) * 0.5;
        self.width = w;
        self.height = h;
        self.svg=format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{}' font-family='Noto Sans'><rect width='100%' height='100%' fill='#131219'/><g transform='translate({} {}) scale({})'>",self.height,self.offset,self.top,self.scale);
        self.buttons.clear();
        let dy = -self.top / self.scale;
        let _ = write!(self.svg, "<g transform='translate(0 {dy})'>");
        self.header();
        self.svg.push_str("</g>");
        if let Some(i) = self.focus {
            let ok = if self.tab == "library" {
                i < self.items.len()
            } else {
                self.tab == "catalog"
                    && matches!(self.kind, 1 | 3)
                    && i < self.groups[self.kind - 1].len()
            };
            if !ok {
                self.focus = None
            }
        }
        if let Some(i) = self.focus {
            self.enlarged(i)
        } else {
            match self.tab.as_str() {
                "catalog" => {
                    self.catalog_bar();
                    if self.kind == 0 {
                        self.catalog()
                    } else {
                        self.community()
                    }
                }
                "editor" => self.settings(),
                "library" => self.library(),
                _ => self.home(),
            }
        }
        let cat = self.tab == "catalog";
        let msg = if self.busy {
            "Сохраняем резервную копию и проверяем файлы…"
        } else if self.tab == "editor" && self.status.is_empty() {
            "Закрой игру перед сохранением. Изменения затронут текущий профиль."
        } else if self.status.is_empty() && self.focus.is_some() {
            if self.tab == "catalog" && self.kind == 3 {
                "Примерный вид в центре экрана. Масштаб предпросмотра не меняет настройки игры."
            } else {
                "Примерный вид по файлу темы. Освещение и текстуры в игре могут отличаться."
            }
        } else if self.status.is_empty() && cat && self.kind == 3 {
            "Нажми на прицел, чтобы увидеть его на арене. На карточках форма увеличена."
        } else if self.status.is_empty() && cat && self.kind == 1 {
            "Нажми на арену для просмотра. Ищи по названию, автору или материалу. Темы доступны офлайн."
        } else if cat && self.status.is_empty() && self.kind == 2 && self.kits {
            if self.tone.hz < 40 {
                "Бас ниже 40 Гц может быть почти не слышен. Попробуй 80 Гц при небольшой громкости наушников."
            } else if self.tone.level > 75 {
                "Громкость набора высокая. Начни с небольшой громкости наушников."
            } else {
                "Введи частоту попадания от 20 до 12 000 Гц. Перед применением закрой игру."
            }
        } else if cat && self.status.is_empty() && self.kind == 2 && !self.kits {
            "Введи число, чтобы отсортировать звуки по близости к этой частоте в Гц."
        } else if cat && self.status.is_empty() && self.kind >= 2 {
            "Закрой игру перед применением. Копия файлов сохранится автоматически."
        } else if cat && self.status.is_empty() {
            "После загрузки открой вкладку «Скачанные»"
        } else {
            &self.status
        };
        let label = safe(msg, 95);
        self.text(
            550,
            741,
            14,
            if self.error { "#ffada5" } else { "#b7efce" },
            &label,
            true,
            true,
        );
        self.svg.push_str("</g></svg>");
        let tree = usvg::Tree::from_str(&self.svg, &self.opt)?;
        let mut image =
            tiny_skia::Pixmap::new(w, self.height).context("Не удалось создать изображение")?;
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
        if cat && self.kind == 0 {
            self.pictures(&mut image)
        }
        if self.tab == "library" || cat && matches!(self.kind, 1 | 3) {
            self.paint_gallery(&mut image)
        }
        self.pixels = image.take();
        for pixel in self.pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2)
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_screens() -> Result<()> {
        let mut ui = Ui::new(P::new());
        for (w, h) in [(880, 580), (1100, 760), (1650, 1140)] {
            ui.paint(w, h)?;
            assert_eq!(ui.pixels.len(), (w * h * 4) as usize);
            assert!(ui.pixels.chunks_exact(4).filter(|c| c[0] > 220).count() > 3500);
            assert_eq!(
                ui.hit((
                    (ui.offset + 125. * ui.scale) as f64,
                    (ui.top + 400. * ui.scale) as f64
                ))
                .as_deref(),
                Some("install")
            );
        }
        assert!(ui.drag_area((115., 40.)));
        for (x, id) in [
            (308., "home"),
            (502., "catalog"),
            (730., "library"),
            (966., "min"),
            (1010., "max"),
            (1054., "close"),
        ] {
            assert_eq!(ui.hit((x * 1.5, 63.)).as_deref(), Some(id));
        }
        ui.tab = "catalog".into();
        ui.paint(1100, 760)?;
        assert_eq!(ui.hit((959., 119.)).as_deref(), Some("browser"));
        assert_eq!(ui.hit((112., 355.)).as_deref(), Some("get:0"));
        ui.cp = 17;
        ui.paint(1100, 760)?;
        assert_eq!(ui.hit((122., 355.)).as_deref(), Some("get:96"));
        assert_eq!(ui.height, 760);
        ui.tab = "library".into();
        ui.items
            .push(json!({"name":"A&B<3","colors":[null,null,null]}));
        ui.paint(1100, 760)?;
        assert_eq!(ui.hit((129., 357.)).as_deref(), Some("apply:A&B<3"));
        ui.tab = "editor".into();
        ui.editor = editor::Editor::load(Path::new("local-test"), Path::new("game-test"));
        for i in 0..editor::FIELDS.len() {
            ui.editor.selected = i;
            ui.paint(1100, 760)?;
            assert_eq!(ui.hit((899., 120.)).as_deref(), Some("savecolors"));
            if editor::FIELDS[i].2.is_empty() {
                assert!(ui.hit((665., 543.)).unwrap().starts_with("rgb0:"))
            } else {
                assert_eq!(ui.hit((738., 570.)).as_deref(), Some("amount:100"))
            }
        }
        ui.tab = "catalog".into();
        for kind in 1..=3 {
            ui.kind = kind;
            ui.kits = false;
            ui.paint(1100, 760)?;
            assert_eq!(
                ui.hit((935., if kind == 2 { 336. } else { 245. }))
                    .as_deref(),
                Some(match kind {
                    1 => "focus:365",
                    2 => "use:0",
                    _ => "focus:21",
                })
            );
        }

        Ok(())
    }
}
