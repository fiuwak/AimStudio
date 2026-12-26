use super::*;
use std::collections::HashMap;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8 as Pixel, Transform};
pub struct Reticle {
    pic: Pixmap,
    x: f32,
    y: f32,
    size: u32,
    dark: bool,
}
pub fn load() -> Vec<Reticle> {
    let mut data = include_bytes!("../reticles.bin").as_slice();
    let mut list = vec![];
    let num = |s: &[u8]| u32::from_le_bytes(s[..4].try_into().unwrap());
    while !data.is_empty() {
        let (w, h, len) = (num(data), num(&data[4..]), num(&data[8..]) as usize);
        let mut pic = Pixmap::new(w, h).unwrap();
        let (mut l, mut r, mut t, mut b) = (w, 0, h, 0);
        let (mut light, mut mass) = (0u64, 0u64);
        for p in data[12..12 + len].chunks_exact(8) {
            let i = num(p);
            let x = i % w;
            let y = i / w;
            l = l.min(x);
            r = r.max(x + 1);
            t = t.min(y);
            b = b.max(y + 1);
            pic.pixels_mut()[i as usize] = Pixel::from_rgba(p[4], p[5], p[6], p[7]).unwrap();
            light += p[4] as u64 + 2 * p[5] as u64 + p[6] as u64;
            mass += p[7] as u64 * 4;
        }
        list.push(Reticle {
            pic,
            x: (l + r) as f32 / 2.,
            y: (t + b) as f32 / 2.,
            size: r.saturating_sub(l).max(b.saturating_sub(t)),
            dark: light * 2 < mass,
        });
        data = &data[12 + len..];
    }
    list
}
#[derive(Default)]
pub struct Cache {
    map: HashMap<u64, Pixmap>,
}
impl Cache {
    fn get(&mut self, view: &V, w: u32, h: u32, aim: bool) -> &Pixmap {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut state = DefaultHasher::new();
        (w, h, aim, view).hash(&mut state);
        let key = state.finish();
        if self.map.len() > 20 {
            self.map.clear()
        }
        self.map
            .entry(key)
            .or_insert_with(|| arena::scene(view, w, h, aim))
    }
}
fn blit(canvas: &mut Pixmap, src: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let (w, h) = (w.round().max(1.) as u32, h.round().max(1.) as u32);
    let mut out = Pixmap::new(w, h).unwrap();
    let tr = Transform::from_scale(
        w as f32 / src.width() as f32,
        h as f32 / src.height() as f32,
    );
    let brush = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    out.draw_pixmap(0, 0, src.as_ref(), &brush, tr, None);
    let r = (radius.round() as u32).min(w / 2).min(h / 2);
    for a in 0..r {
        for b in 0..r {
            if (r - a).pow(2) + (r - b).pow(2) > r * r {
                for xx in [a, w - 1 - a] {
                    for yy in [b, h - 1 - b] {
                        out.pixels_mut()[(yy * w + xx) as usize] = Pixel::TRANSPARENT;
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
        Transform::identity(),
        None,
    );
}
impl Reticle {
    fn draw(&self, canvas: &mut Pixmap, x: f32, y: f32, k: f32, crop: bool) {
        let (cx, cy) = if crop {
            (self.x, self.y)
        } else {
            (self.pic.width() as f32 / 2., self.pic.height() as f32 / 2.)
        };
        let tr =
            Transform::from_scale(k, k).post_translate((x - cx * k).round(), (y - cy * k).round());
        let brush = PixmapPaint {
            quality: if k < 1. {
                FilterQuality::Bilinear
            } else {
                FilterQuality::Nearest
            },
            ..Default::default()
        };
        canvas.draw_pixmap(0, 0, self.pic.as_ref(), &brush, tr, None);
    }
}
impl Ui {
    pub fn ordered(&self) -> Vec<usize> {
        let mut ids = self.results();
        let first: &[usize] = match self.kind {
            1 => &[],
            3 => &[3, 8, 19, 21, 0, 17, 14, 11],
            _ => &[],
        };
        ids.sort_by_key(|i| {
            if self.kind == 1 {
                let item = &self.groups[0][*i];
                return item["rank"]
                    .as_u64()
                    .unwrap_or(if item["group"] == "new" { 20 } else { 21 })
                    as usize;
            }
            first.iter().position(|v| v == i).unwrap_or(first.len())
        });
        ids
    }
    pub fn step(&mut self, dir: isize) {
        let ids = if self.tab == "library" {
            (0..self.items.len()).collect::<Vec<_>>()
        } else {
            self.ordered()
        };
        if let Some(i) = self.focus {
            if let Some(j) = ids.iter().position(|n| *n == i) {
                let pos = j.saturating_add_signed(dir).min(ids.len() - 1);
                self.focus = Some(ids[pos]);
                if self.tab == "library" {
                    self.page = pos / 6
                } else {
                    self.extra_page = pos / if self.kind == 3 { 8 } else { 6 }
                }
            }
        }
    }
    fn download_btn(&mut self, i: usize, x: i32, y: i32, w: i32) {
        if self.library_index.contains(distinct::indexed(i)) {
            self.btn(x, y, w, "В скачанных", "library", false)
        } else {
            self.btn(
                x,
                y,
                w,
                if self.pending == Some(100000 + i as u64) {
                    "Загрузка…"
                } else {
                    "Добавить в скачанные"
                },
                &format!("extra:{i}"),
                true,
            )
        }
    }
    pub fn tiles(&mut self) {
        let cross = self.kind == 3;
        let ids = self.ordered();
        let count = if cross { 8 } else { 6 };
        let pages = ids.len().div_ceil(count);
        self.extra_page = self.extra_page.min(pages.saturating_sub(1));
        for (j, &i) in ids
            .iter()
            .skip(count * self.extra_page)
            .take(count)
            .enumerate()
        {
            let item = self.groups[self.kind - 1][i].clone();
            let name = item["name"].as_str().unwrap_or("");
            let src = item["src"].as_str().unwrap_or("");
            let cols = if cross { 4 } else { 3 };
            let x = 44 + (j % cols) as i32 * if cross { 256 } else { 342 };
            let y = 158 + (j / cols) as i32 * 244;
            let w = if cross { 244 } else { 328 };
            self.rect(x, y, w, 232, 22, "#24212e");
            self.buttons
                .push((x + 4, y + 4, w - 8, 168, format!("focus:{i}")));
            if cross {
                let ret = &self.reticles[i];
                let dark = ret.dark;
                let size = ret.size;
                let bg = if dark { "#d2d3e2" } else { "#15161f" };
                self.rect(x + 10, y + 10, 224, 124, 14, bg);
                if size == 0 {
                    self.text(x + 122, y + 77, 16, MUTED, "Без прицела", true, true)
                } else {
                    self.text(
                        x + 23,
                        y + 32,
                        12,
                        if dark { "#454258" } else { "#acaabe" },
                        &format!("{size} px"),
                        false,
                        false,
                    );
                    self.text(
                        x + 210,
                        y + 33,
                        18,
                        if dark { "#454258" } else { "#acaabe" },
                        "+",
                        false,
                        true,
                    );
                }
                self.text(x + 122, y + 159, 15, TXT, &safe(name, 21), true, true);
                self.btn(
                    x + 12,
                    y + 174,
                    w - 24,
                    "Применить",
                    &format!("use:{i}"),
                    true,
                );
            } else {
                let label = if name.chars().count() > 30 {
                    let end = name
                        .chars()
                        .rev()
                        .take(7)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<String>();
                    format!("{}…{}", name.chars().take(21).collect::<String>(), end)
                } else {
                    name.to_string()
                };
                self.text(x + 14, y + 148, 15, TXT, &safe(&label, 30), true, false);
                self.text(
                    x + 14,
                    y + 166,
                    12,
                    MUTED,
                    &format!("{}  ·  {}", safe(src, 12), arena::materials(&item["view"])),
                    false,
                    false,
                );
                self.download_btn(i, x + 12, y + 175, w - 24);
            }
        }
        if ids.is_empty() {
            self.text(
                550,
                387,
                20,
                MUTED,
                "Ничего не найдено. Очисти поиск клавишей Esc.",
                false,
                true,
            )
        }
        if self.extra_page > 0 {
            self.btn(44, 652, 145, "Назад", "prevextra", false)
        }
        if self.extra_page + 1 < pages {
            self.btn(911, 652, 145, "Далее", "nextextra", false)
        }
        if cross {
            self.text(
                550,
                682,
                16,
                MUTED,
                &format!(
                    "Найдено {}    ·    Страница {} из {}",
                    ids.len(),
                    (self.extra_page + 1).min(pages),
                    pages
                ),
                false,
                true,
            );
        } else {
            for (j, (x, w, title)) in [
                (196, 110, "Все"),
                (309, 139, "Новые"),
                (451, 132, "Из сети"),
                (586, 114, "143AC"),
            ]
            .into_iter()
            .enumerate()
            {
                self.controls(
                    x,
                    655,
                    w,
                    title,
                    &format!("themefilter:{j}"),
                    self.theme_filter == j,
                );
            }
            self.text(
                802,
                682,
                14,
                MUTED,
                &format!(
                    "Найдено {}  ·  {} / {}",
                    ids.len(),
                    (self.extra_page + 1).min(pages),
                    pages
                ),
                true,
                true,
            );
        }
    }
    pub fn enlarged(&mut self, i: usize) {
        let library = self.tab == "library";
        let cross = !library && self.kind == 3;
        let item = if library {
            self.items[i].clone()
        } else {
            self.groups[self.kind - 1][i].clone()
        };
        let name = item["name"].as_str().unwrap_or("");
        let src = item["src"].as_str().unwrap_or("Скачанные");
        self.btn(44, 98, 152, "К списку", "unfocus", false);
        self.text(222, 129, 20, TXT, &safe(name, 36), true, false);
        self.btn(826, 98, 110, "Назад", "step:-1", false);
        self.btn(946, 98, 110, "Далее", "step:1", false);
        self.rect(44, 161, 1012, 431, 21, "#252331");
        if cross {
            let r = &self.reticles[i];
            let size = r.size;
            self.text(
                48,
                622,
                15,
                TXT,
                &format!(
                    "{}  ·  {}",
                    safe(src, 18),
                    if size == 0 {
                        "Без прицела".into()
                    } else {
                        format!("PNG {} × {} px", r.pic.width(), r.pic.height())
                    }
                ),
                true,
                false,
            );
            self.controls(510, 600, 148, "Исходный PNG", "tint:0", !self.use_profile);
            self.controls(
                666,
                600,
                390,
                &format!(
                    "Цвет и размер из игры   •   #{:02X}{:02X}{:02X}   ×{:.2}",
                    self.aim_rgb[0], self.aim_rgb[1], self.aim_rgb[2], self.aim_scale
                ),
                "tint:1",
                self.use_profile,
            );
            for (j, title) in [
                if self.current["wallMaterial"].is_null() {
                    "Пример"
                } else {
                    "Моя тема"
                },
                "Светлый фон",
                "Тёмный фон",
            ]
            .iter()
            .enumerate()
            {
                self.controls(
                    44 + j as i32 * 151,
                    648,
                    146,
                    title,
                    &format!("bg:{j}"),
                    self.bg == j,
                )
            }
            for (j, n) in [1, 2, 4, 8].iter().enumerate() {
                self.controls(
                    512 + j as i32 * 63,
                    648,
                    60,
                    &format!("×{n}"),
                    &format!("zoom:{n}"),
                    self.zoom == *n,
                )
            }
            self.btn(794, 645, 262, "Применить прицел", &format!("use:{i}"), true);
        } else {
            let view = &item["view"];
            let field = |key: &str| safe(view[key].as_str().unwrap_or("—"), 30);
            self.text(
                46,
                627,
                16,
                TXT,
                &format!(
                    "Стены   {}      ·      Пол   {}",
                    field("wallMaterial"),
                    field("floorMaterial")
                ),
                true,
                false,
            );
            self.text(46,671,15,MUTED,&format!("{}     ·     Glow Up  {:.1}     ·     Масштаб стен  {:.2}     ·     Масштаб пола  {:.2}",safe(src,18),view["enemyGlowUpBody"].as_f64().unwrap_or(1.),view["wallTextureScale"].as_f64().unwrap_or(1.),view["floorTextureScale"].as_f64().unwrap_or(1.)),false,false);
            if library {
                self.btn(
                    798,
                    646,
                    258,
                    "Применить тему",
                    &format!("apply:{name}"),
                    true,
                )
            } else {
                self.download_btn(i, 798, 646, 258)
            }
        }
    }
    pub fn paint_gallery(&mut self, canvas: &mut Pixmap) {
        let s = self.scale;
        let x0 = self.offset;
        let y0 = self.top;
        let library = self.tab == "library";
        let cross = !library && self.kind == 3;
        if let Some(i) = self.focus {
            let view = if library {
                &self.items[i]["view"]
            } else if !cross {
                &self.groups[0][i]["view"]
            } else if self.bg == 0 && !self.current["wallMaterial"].is_null() {
                &self.current
            } else {
                &self.groups[0][if self.bg == 1 { 15 } else { 12 }]["view"]
            };
            let pic = self.cache.get(view, 1212, 516, cross);
            blit(
                canvas,
                pic,
                x0 + 44. * s,
                y0 + 161. * s,
                1012. * s,
                431. * s,
                21. * s,
            );
            if cross {
                let ret = &self.reticles[i];
                let mut layer = Pixmap::new(
                    (1012. * s).round().max(1.) as u32,
                    (431. * s).round().max(1.) as u32,
                )
                .unwrap();
                let factor = if self.use_profile { self.aim_scale } else { 1. };
                ret.draw(
                    &mut layer,
                    506. * s,
                    215.5 * s,
                    self.zoom as f32 * s * factor,
                    false,
                );
                if self.use_profile && self.aim_rgb != [255; 3] {
                    for p in layer.pixels_mut().iter_mut().filter(|p| p.alpha() > 0) {
                        let tint = |v: u8, c: u8| ((v as u32 * c as u32 + 127) / 255) as u8;
                        let [r, g, b] = self.aim_rgb;
                        *p = Pixel::from_rgba(
                            tint(p.red(), r),
                            tint(p.green(), g),
                            tint(p.blue(), b),
                            p.alpha(),
                        )
                        .unwrap();
                    }
                }
                canvas.draw_pixmap(
                    (x0 + 44. * s).round() as i32,
                    (y0 + 161. * s).round() as i32,
                    layer.as_ref(),
                    &Default::default(),
                    Transform::identity(),
                    None,
                );
            }
            return;
        }
        if library {
            for (j, t) in self.items.iter().skip(self.page * 6).take(6).enumerate() {
                let pic = self.cache.get(&t["view"], 616, 248, false);
                blit(
                    canvas,
                    pic,
                    x0 + (54. + 342. * (j % 3) as f32) * s,
                    y0 + (183. + 232. * (j / 3) as f32) * s,
                    308. * s,
                    116. * s,
                    13. * s,
                )
            }
            return;
        }
        let count = if cross { 8 } else { 6 };
        for (j, &i) in self
            .ordered()
            .iter()
            .skip(count * self.extra_page)
            .take(count)
            .enumerate()
        {
            if cross {
                let r = &self.reticles[i];
                if r.size == 0 {
                    continue;
                }
                let k = (74. / r.size as f32).min(20.);
                r.draw(
                    canvas,
                    x0 + (166. + 256. * (j % 4) as f32) * s,
                    y0 + (231. + 244. * (j / 4) as f32) * s,
                    k * s,
                    true,
                );
            } else {
                let pic = self.cache.get(&self.groups[0][i]["view"], 616, 248, false);
                blit(
                    canvas,
                    pic,
                    x0 + (54. + 342. * (j % 3) as f32) * s,
                    y0 + (166. + 244. * (j / 3) as f32) * s,
                    308. * s,
                    124. * s,
                    12. * s,
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_match_files() -> Result<()> {
        let marks = load();
        let groups = extras::items();
        let qa = std::env::var_os("QA_FILES").map(P::from);
        assert_eq!(marks.len(), 228);
        assert_eq!(marks.len(), groups[2].len());
        for (i, r) in marks.iter().enumerate() {
            assert_eq!(r.size == 0, groups[2][i]["name"] == "blank");
            if let Some(path) = &qa {
                let src = extras::png(&fs::read(path.join(format!("2-{i}")))?)?;
                assert_eq!(src.data(), r.pic.data());
            }
        }
        for (i, t) in groups[0].iter().enumerate() {
            let v = &t["view"];
            if let Some(path) = &qa {
                let old = t["orig_index"].as_u64().unwrap_or(i as u64);
                let d = read(&path.join(format!("0-{old}")))?;
                for (key, value) in v.as_object().unwrap() {
                    assert_eq!(value, &d[key])
                }
            }
            let scene = arena::scene(v, 154, 62, false);
            assert!(scene.pixels().iter().all(|p| p.alpha() == 255))
        }
        Ok(())
    }
    #[test]
    fn preview_navigation() -> Result<()> {
        let mut ui = Ui::new(P::new());
        ui.tab = "catalog".into();
        ui.kind = 1;
        ui.query = "!PaperWall".into();
        assert_eq!(ui.ordered().len(), 1);
        assert_eq!(ui.groups[0][ui.ordered()[0]]["name"], "rxPaperish");
        ui.query = "клетка".into();
        assert!(ui.ordered().contains(&12));
        ui.query.clear();
        ui.focus = Some(12);
        ui.paint(1100, 760)?;
        assert_eq!(ui.hit((900., 670.)).as_deref(), Some("extra:12"));
        ui.step(1);
        assert_eq!(ui.focus, Some(33));
        ui.kind = 3;
        ui.focus = Some(3);
        for bg in 0..3 {
            ui.bg = bg;
            ui.zoom = 1 << bg;
            ui.paint(1100, 760)?;
            assert_eq!(ui.hit((900., 670.)).as_deref(), Some("use:3"));
        }
        for _ in 0..8 {
            ui.step(1)
        }
        assert_eq!(ui.extra_page, 1);
        ui.focus = None;
        for page in 0..29 {
            ui.extra_page = page;
            ui.paint(880, 580)?
        }
        ui.kind = 1;
        assert_eq!(ui.ordered().len(), 642);
        ui.theme_filter = 1;
        assert_eq!(ui.ordered().len(), 154);
        ui.theme_filter = 2;
        assert_eq!(ui.ordered().len(), 128);
        ui.theme_filter = 3;
        assert_eq!(ui.ordered().len(), 514);
        ui.theme_filter = 0;
        for page in 0..ui.ordered().len().div_ceil(6) {
            ui.extra_page = page;
            ui.paint(880, 580)?
        }
        Ok(())
    }
}
