use super::*;
use soundsets::STYLES;
const COLORS: [&str; 11] = [
    L, "#8adfd3", "#ffaf8a", "#ffe199", "#c5adff", "#ffaed0", "#b1caff", "#c6c3d4", "#a8eab3",
    "#ffbf99", "#a6d9fc",
];
use soundsets::{Tone, COUNT};
impl Ui {
    pub fn tune(&mut self, hz: usize) {
        self.tone.hz = hz.clamp(20, 12000);
        self.section = self.tone.bank();
        self.extra_page = (0..COUNT[self.section])
            .min_by_key(|i| Tone::at(self.section, *i).hz.abs_diff(self.tone.hz))
            .unwrap()
            / 5;
    }
    pub fn input_ok(&self) -> bool {
        self.query.is_empty()
            || self
                .query
                .parse::<usize>()
                .is_ok_and(|h| (20..=12000).contains(&h))
    }
    pub fn sound_ids(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        let style = self.sound_style;
        let hz = query.parse::<u64>().ok().filter(|h| *h > 0);
        let mut ids = self.groups[1]
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let cat = t["cat"].as_u64().unwrap() as usize;
                (style == 0 || style == cat)
                    && (hz.is_some()
                        || query.is_empty()
                        || ["name", "src", "title", "desc", "genre"]
                            .iter()
                            .any(|k| t[*k].as_str().unwrap_or("").to_lowercase().contains(&query))
                        || STYLES[cat].to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if let Some(hz) = hz {
            ids.sort_by_key(|i| self.groups[1][*i]["hz"].as_u64().unwrap_or(0).abs_diff(hz));
        } else if style != 0 {
            ids.sort_by_key(|i| self.groups[1][*i]["src"] != "Aim Studio")
        }
        ids
    }
    fn bars(&mut self, x: i32, y: i32, item: &V, color: &str) {
        for (j, h) in item["bars"].as_array().unwrap().iter().enumerate() {
            let h = h.as_i64().unwrap() as i32;
            self.rect(x + 5 * j as i32, y - h / 2, 3, h, 1, color);
        }
    }
    pub fn sounds(&mut self) {
        let mut x = 44;
        for (i, (label, w)) in [
            ("Басистые  ·  50", 262),
            ("Звонкие  ·  50", 258),
            ("Избранное", 212),
            ("Все звуки  ·  807", 256),
        ]
        .into_iter()
        .enumerate()
        {
            self.controls(
                x,
                156,
                w,
                label,
                &format!("bank:{i}"),
                if self.kits { self.section == i } else { i == 3 },
            );
            x += w + 8;
        }
        if self.kits {
            let t = self.tone;
            let bank = t.bank();
            let color = ["#91e6d3", "#ffda9d"][bank];
            let fav = self.section == 2;
            let count = if fav {
                self.favorites.len()
            } else {
                COUNT[self.section]
            };
            let pages = count.div_ceil(5);
            self.extra_page = self.extra_page.min(pages.saturating_sub(1));
            self.text(
                50,
                236,
                16,
                TXT,
                [
                    "От глубокого к высокому",
                    "От мягкого к звонкому",
                    "Сохранённые наборы",
                ][self.section],
                true,
                false,
            );
            if count == 0 {
                self.rect(44, 256, 328, 361, 22, "#221f2b");
                self.text(208, 419, 18, TXT, "Здесь пока пусто", true, true);
                self.text(208, 450, 14, MUTED, "Выбери звук и нажми", false, true);
                self.text(208, 472, 14, MUTED, "«В избранное» справа", false, true);
            }
            for i in (self.extra_page * 5..count).take(5) {
                let p = if fav {
                    Tone::decode(self.favorites[i]).unwrap()
                } else {
                    Tone::at(self.section, i)
                };
                let y = 256 + (i % 5) as i32 * 76;
                let active = p == t;
                let tint = ["#91e6d3", "#ffda9d"][p.bank()];
                self.rect(
                    44,
                    y,
                    328,
                    68,
                    18,
                    if active { "#473858" } else { "#24212d" },
                );
                self.text(
                    64,
                    y + 30,
                    20,
                    if active { tint } else { TXT },
                    &format!("{} Гц", p.hz),
                    true,
                    false,
                );
                self.text(
                    64,
                    y + 51,
                    13,
                    MUTED,
                    &format!("{}   ·   {} %", p.name(), p.level),
                    false,
                    false,
                );
                for j in 0..15 {
                    let h = 5 + 2 * j;
                    self.rect(
                        231 + j * 8,
                        y + 34 - h / 2,
                        5,
                        h,
                        2,
                        if (fav && j * 100 < 15 * p.level as i32)
                            || (!fav && j * 50 < 15 * (i as i32 + 1))
                        {
                            tint
                        } else {
                            "#575164"
                        },
                    );
                }
                self.buttons
                    .push((44, y, 328, 68, format!("tone:{}", p.code())));
            }
            if pages > 0 {
                if self.extra_page > 0 {
                    self.btn(44, 646, 102, "Назад", "prevextra", false);
                }
                if self.extra_page + 1 < pages {
                    self.btn(270, 646, 102, "Далее", "nextextra", false);
                }
                self.text(
                    208,
                    676,
                    15,
                    MUTED,
                    &format!("{} / {}", self.extra_page + 1, pages),
                    true,
                    true,
                );
            }
            self.rect(392, 212, 664, 416, 24, "#211e2a");
            let steps = (0..COUNT[bank])
                .map(|i| Tone::at(bank, i))
                .collect::<Vec<_>>();
            let nearest = steps.iter().position(|v| *v == t);
            let title = nearest
                .map(|i| format!("{} из 50", i + 1))
                .unwrap_or_else(|| "Вручную".into());
            self.text(417, 245, 14, TXT, &title, true, false);
            for (i, p) in steps.iter().enumerate() {
                let x = 503 + 7 * i as i32;
                let h = if Some(i) == nearest {
                    32
                } else if i % 5 == 4 {
                    22
                } else {
                    14
                };
                self.rect(
                    x,
                    240 - h / 2,
                    4,
                    h,
                    2,
                    if p.hz <= t.hz { color } else { "#575164" },
                );
                self.buttons.push((x - 1, 219, 7, 42, format!("jump:{i}")));
            }
            let starred = self.favorites.contains(&t.code());
            self.controls(
                856,
                219,
                182,
                if starred {
                    "В избранном"
                } else {
                    "В избранное"
                },
                &format!("star:{}", t.code()),
                starred,
            );
            self.text(416, 304, 27, color, &format!("{} Гц", t.hz), true, false);
            self.controls(555, 271, 57, "-1", "lower", true);
            self.controls(619, 271, 57, "+1", "raise", true);
            self.text(705, 286, 13, MUTED, "Громкость", true, false);
            self.text(1028, 286, 14, color, &format!("{} %", t.level), true, true);
            self.rect(707, 303, 324, 6, 3, "#4d475b");
            let w = ((t.level - 1) * 324 / 99) as i32;
            if w > 0 {
                self.rect(707, 303, w, 6, 3, color);
            }
            self.rect(699 + w, 296, 16, 20, 8, color);
            for j in 0..100 {
                self.buttons
                    .push((705 + j * 324 / 99, 290, 5, 33, format!("level:{}", j + 1)));
            }
            self.rect(416, 331, 616, 1, 0, "#40394d");
            if !self.input_ok() {
                self.text(
                    724,
                    456,
                    20,
                    TXT,
                    "Введи число от 20 до 12 000 Гц",
                    true,
                    true,
                );
                self.btn(597, 488, 254, "Очистить поле", "clear", true);
                return;
            }
            for (i, (label, _)) in extras::EVENTS.iter().enumerate() {
                let y = 346 + 55 * i as i32;
                self.text(419, y + 27, 15, TXT, label, true, false);
                self.text(
                    548,
                    y + 27,
                    14,
                    MUTED,
                    &format!("{} Гц   ·   {} мс", t.note(i), t.ms(i)),
                    false,
                    false,
                );
                let playing = self.playing == Some(10000 + i);
                let cmd = format!("audition:{i}");
                self.controls(
                    732,
                    y,
                    136,
                    if playing {
                        "Стоп"
                    } else {
                        "Слушать"
                    },
                    if playing { "stop" } else { &cmd },
                    true,
                );
                self.controls(877, y, 156, "Назначить", &format!("bundle:{i}"), false);
            }
            if self.playing.is_some() {
                self.btn(392, 646, 317, "Остановить", "stop", false);
            } else {
                self.btn(392, 646, 317, "Прослушать набор", "audition:5", false);
            }
            self.btn(721, 646, 335, "Применить набор", "bundle:5", true);
        } else {
            let mut x = 44;
            for (j, w) in [72, 126, 150, 122, 151, 121, 118, 96]
                .into_iter()
                .enumerate()
            {
                let active = self.sound_style == j;
                self.rect(
                    x,
                    210,
                    w,
                    38,
                    19,
                    if active { COLORS[j] } else { "#272532" },
                );
                self.text(
                    x + w / 2,
                    234,
                    14,
                    if active { "#201a2a" } else { MUTED },
                    STYLES[j],
                    true,
                    true,
                );
                self.buttons.push((x, 210, w, 38, format!("style:{j}")));
                x += w + 8;
            }
            let ids = self.sound_ids();
            self.text(45, 284, 14, MUTED, "Звук для", true, false);
            for (i, (label, _)) in extras::EVENTS.iter().enumerate() {
                self.controls(
                    143 + i as i32 * 183,
                    258,
                    179,
                    label,
                    &format!("audio:{i}"),
                    self.event == i,
                );
            }
            let pages = ids.len().div_ceil(5);
            self.extra_page = self.extra_page.min(pages.saturating_sub(1));
            for (row, &i) in ids.iter().skip(5 * self.extra_page).take(5).enumerate() {
                let y = 310 + row as i32 * 66;
                let item = self.groups[1][i].clone();
                let cat = item["cat"].as_u64().unwrap() as usize;
                let title = if let Some(e) = item["event"].as_u64() {
                    format!(
                        "{}  ·  {}",
                        item["title"].as_str().unwrap(),
                        extras::EVENTS[e as usize].0
                    )
                } else {
                    item["name"].as_str().unwrap().to_owned()
                };
                self.rect(44, y, 1012, 60, 18, "#24212d");
                self.bars(65, y + 30, &item, COLORS[cat]);
                self.text(209, y + 25, 15, TXT, &safe(&title, 37), true, false);
                self.text(
                    209,
                    y + 45,
                    13,
                    MUTED,
                    &format!(
                        "{}  ·  {}  ·  {} Гц  ·  {} мс",
                        STYLES[cat],
                        safe(item["src"].as_str().unwrap(), 17),
                        item["hz"],
                        item["ms"]
                    ),
                    false,
                    false,
                );
                self.btn(
                    670,
                    y + 6,
                    172,
                    if self.playing == Some(i) {
                        "Стоп"
                    } else {
                        "Слушать"
                    },
                    &if self.playing == Some(i) {
                        "stop".into()
                    } else {
                        format!("preview:{i}")
                    },
                    false,
                );
                self.btn(854, y + 6, 184, "Применить", &format!("use:{i}"), true);
            }
            if self.extra_page > 0 {
                self.btn(44, 652, 145, "Назад", "prevextra", false)
            }
            if self.extra_page + 1 < pages {
                self.btn(911, 652, 145, "Далее", "nextextra", false)
            }
            self.text(
                550,
                682,
                16,
                MUTED,
                &format!(
                    "Найдено {}    ·    Страница {} из {}",
                    ids.len(),
                    self.extra_page + 1,
                    pages
                ),
                false,
                true,
            );
        }
    }
}
