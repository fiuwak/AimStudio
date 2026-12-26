use super::*;
use editor::{Rgb, FIELDS, GROUPS};
fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub const SWATCH: [Rgb; 10] = [
    [255, 255, 255],
    [255, 90, 109],
    [255, 155, 73],
    [255, 231, 86],
    [98, 249, 153],
    [65, 220, 255],
    [83, 138, 255],
    [177, 129, 255],
    [250, 93, 214],
    [15, 16, 24],
];
impl Ui {
    pub fn results(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        self.groups[self.kind - 1]
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if self.kind == 1 {
                    if !match self.theme_filter {
                        1 => t["group"] == "new",
                        2 => t["group"] == "pack",
                        3 => t["group"] != "pack",
                        _ => true,
                    } {
                        return false;
                    }
                }
                query.is_empty()
                    || t["aliases"].as_array().is_some_and(|names| {
                        names
                            .iter()
                            .any(|n| n.as_str().unwrap_or("").to_lowercase().contains(&query))
                    })
                    || (self.kind == 1
                        && (arena::materials(&t["view"]).to_lowercase().contains(&query)
                            || ["wallMaterial", "floorMaterial"].iter().any(|k| {
                                t["view"][*k]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_lowercase()
                                    .contains(&query)
                            })
                            || (["клетка", "клетку", "клеточка", "квадраты"]
                                .contains(&query.as_str())
                                && ["GRID", "CHECKER", "TILES"].iter().any(|pat| {
                                    ["wallMaterial", "floorMaterial"]
                                        .iter()
                                        .any(|k| t["view"][*k].as_str().unwrap_or("").contains(pat))
                                }))))
                    || ["name", "src"]
                        .iter()
                        .any(|k| t[*k].as_str().unwrap_or("").to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn catalog_bar(&mut self) {
        for (i, (x, w, label)) in [
            (44, 142, "Yanori"),
            (195, 258, "Найдено в интернете"),
            (462, 135, "Звуки"),
            (606, 142, "Прицелы"),
        ]
        .into_iter()
        .enumerate()
        {
            self.btn(x, 98, w, label, &format!("section:{i}"), self.kind == i);
        }
        if self.kind == 0 {
            self.btn(761, 98, 142, "Обновить", "reload", false);
            self.btn(912, 98, 144, "На сайт", "browser", false)
        } else {
            self.rect(761, 98, 295, 48, 24, "#302c3c");
            let title = if self.query.is_empty() {
                if self.kind == 2 && self.kits {
                    "Введи частоту в Гц".to_owned()
                } else if self.kind == 2 {
                    "Название или частота в Гц".to_owned()
                } else {
                    "Начни вводить для поиска".to_owned()
                }
            } else {
                if self.kind == 2 && self.kits {
                    format!("{} Гц", safe(&self.query, 5))
                } else {
                    safe(&self.query, 24)
                }
            };
            self.text(780, 128, 14, TXT, &title, false, false);
            self.text(1028, 129, 18, L, "×", true, true);
            self.buttons.push((998, 98, 58, 48, "clear".into()))
        }
    }
    pub fn community(&mut self) {
        if self.kind == 2 {
            self.sounds()
        } else {
            self.tiles()
        }
    }
    pub(super) fn controls(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        caption: &str,
        cmd: &str,
        selected: bool,
    ) {
        if selected {
            self.rect(x, y, w, 42, 19, "#49395e")
        }
        self.text(
            x + w / 2,
            y + 27,
            14,
            if selected { TXT } else { MUTED },
            caption,
            true,
            true,
        );
        self.buttons.push((x, y, w, 42, cmd.into()))
    }
    pub fn settings(&mut self) {
        let ed = self.editor.clone();
        let id = ed.selected;
        let (_, label, key, group) = FIELDS[id];
        let f = &ed.fields[id];
        let rgb = hex(f.rgb);
        self.text(44, 136, 28, TXT, "Цвета и свечение", true, false);
        self.btn(664, 99, 155, "Сбросить", "discard", false);
        self.btn(
            834,
            99,
            222,
            if ed.changed() {
                "Сохранить •"
            } else {
                "Сохранить"
            },
            "savecolors",
            true,
        );
        for (i, k) in GROUPS.iter().enumerate() {
            self.controls(
                44 + i as i32 * 204,
                162,
                196,
                k,
                &format!("group:{i}"),
                i == group,
            )
        }
        self.rect(44, 218, 292, 490, 25, "#23212c");
        let rows: Vec<_> = FIELDS
            .iter()
            .enumerate()
            .filter(|(_, x)| x.3 == group)
            .collect();
        let dy = if rows.len() > 9 { 36 } else { 52 };
        for (n, (idx, (_, title, _, _))) in rows.iter().enumerate() {
            let y = 229 + n as i32 * dy;
            if *idx == id {
                self.rect(54, y, 272, dy - 2, 16, "#4d3d65")
            }
            self.rect(68, y + dy / 2 - 9, 18, 18, 9, &hex(ed.fields[*idx].rgb));
            self.text(101, y + dy / 2 + 5, 14, TXT, title, *idx == id, false);
            self.buttons
                .push((54, y, 272, dy - 2, format!("select:{idx}")));
        }
        self.rect(353, 218, 703, 490, 25, "#23212c");
        self.text(379, 256, 19, TXT, label, true, false);
        self.rect(378, 278, 653, 171, 18, "#121118");
        let (ball, glow) = if id == 2 {
            (hex(ed.fields[0].rgb), ed.fields[0].glow)
        } else {
            (rgb.clone(), f.glow)
        };
        let strength = ((glow - 1.).max(0.).ln_1p() / 4.65).min(1.).sqrt();
        let radius = 39. + strength * 46.;
        let _=write!(self.svg,"<defs><radialGradient id='halo'><stop offset='0' stop-color='{ball}'/><stop offset='.38' stop-color='{ball}' stop-opacity='.88'/><stop offset='.67' stop-color='{ball}' stop-opacity='.24'/><stop offset='1' stop-color='{ball}' stop-opacity='0'/></radialGradient></defs>");
        if group <= 2 && (!key.is_empty() || group == 2) {
            let wall = hex(ed.fields[7].rgb);
            let floor = hex(ed.fields[8].rgb);
            self.rect(389, 288, 238, 151, 13, &wall);
            let _=write!(self.svg,"<path d='M389 407H627V426Q627 439 614 439H402Q389 439 389 426Z' fill='{floor}'/><path fill='none' stroke='#000000' stroke-opacity='.14' d='M389 407H627M430 288V407L394 434M586 288V407L622 434M508 288V439M389 345H627'/>");
        }
        if group == 2 {
            let _=write!(self.svg,"<path d='M480 360h24m12 0h24M510 330v24m0 12v24' stroke='{rgb}' stroke-width='4'/>");
        } else if !key.is_empty() {
            let _=write!(self.svg,"<g clip-path='url(#demo)'><defs><clipPath id='demo'><rect x='389' y='288' width='238' height='151' rx='13'/></clipPath></defs><circle cx='510' cy='362' r='{radius}'  fill='url(#halo)' opacity='{strength}'/><circle cx='510' cy='362' r='34' fill='{ball}'/></g>");
            if group == 0 && ed.width > 0. {
                let edge = hex(ed.fields[2].rgb);
                let w = ed.width.clamp(1., 13.);
                let halo = (ed.fields[2].glow - 1.).max(0.).ln_1p().min(7.);
                for j in 1..=4 {
                    let r = 34. + w / 2. + halo * j as f64;
                    let _=write!(self.svg,"<circle cx='510' cy='362' r='{r}' fill='none' stroke='{edge}' stroke-opacity='.13' stroke-width='{}'/>",halo*2.);
                }
                let _=write!(self.svg,"<circle cx='510' cy='362' r='{}' fill='none' stroke='{edge}' stroke-width='{w}'/>",34.+w/2.);
            }
        } else {
            self.rect(422, 318, 176, 90, 18, &rgb);
        }
        self.text(641, 329, 24, TXT, &rgb, true, false);
        self.btn(838, 298, 170, "Выбрать цвет", "pick", false);
        for (i, c) in SWATCH.iter().enumerate() {
            let x = 640 + 37 * i as i32;
            self.rect(x, 372, 30, 30, 15, &hex(*c));
            self.buttons.push((x, 368, 32, 38, format!("swatch:{i}")))
        }
        self.text(
            640,
            427,
            12,
            MUTED,
            "Примерный вид • точный результат проверь в игре",
            false,
            false,
        );
        if !key.is_empty() {
            self.text(
                379,
                488,
                17,
                TXT,
                if id == 2 {
                    "Свечение контура"
                } else {
                    "Glow Up · ореол цели"
                },
                true,
                false,
            );
            self.text(734, 488, 22, L, &format!("{:.1}", f.glow), true, true);
            for (i, (title, delta)) in [("-1", -10), ("-", -1), ("+", 1), ("+1", 10)]
                .iter()
                .enumerate()
            {
                self.btn(
                    791 + i as i32 * 59,
                    456,
                    55,
                    title,
                    &format!("glow:{delta}"),
                    false,
                );
            }
            let pos = (f.glow / 20.).min(1.);
            self.rect(388, 526, 630, 8, 4, "#4c465a");
            self.rect(388, 526, (630. * pos) as i32, 8, 4, L);
            self.rect(377 + (630. * pos) as i32, 519, 22, 22, 11, L);
            for i in 0..=200 {
                self.buttons
                    .push((386 + 630 * i / 200, 510, 5, 40, format!("amount:{i}")))
            }
            for (i, x) in [0, 1, 3, 7, 10, 20, 50, 100].iter().enumerate() {
                self.controls(
                    380 + 81 * i as i32,
                    551,
                    76,
                    &x.to_string(),
                    &format!("amount:{}", x * 10),
                    (f.glow - *x as f64).abs() < 0.01,
                )
            }
            if id == 2 {
                self.text(
                    384,
                    643,
                    15,
                    TXT,
                    &format!("Толщина контура     {:.1}", ed.width),
                    true,
                    false,
                );
                self.btn(723, 612, 78, "-", "width:-1", false);
                self.btn(812, 612, 78, "+", "width:1", false);
                self.btn(901, 612, 113, "Убрать", "width:0", false);
            } else if group == 0 {
                self.controls(
                    378,
                    615,
                    218,
                    if ed.sync {
                        "Тело + голова • вкл."
                    } else {
                        "Тело + голова"
                    },
                    "sync",
                    ed.sync,
                );
                self.controls(
                    602,
                    615,
                    205,
                    if ed.look {
                        "Наведение • вкл."
                    } else {
                        "Наведение"
                    },
                    "look",
                    ed.look,
                );
                self.controls(
                    812,
                    615,
                    215,
                    if ed.hit {
                        "Попадание • вкл."
                    } else {
                        "Попадание"
                    },
                    "hit",
                    ed.hit,
                );
            }
            self.text(
                380,
                686,
                13,
                MUTED,
                "При Glow выше 1 повысим Scene Color до уровня 2, если он ниже.",
                false,
                false,
            );
        } else {
            self.text(382, 503, 17, TXT, "Настройка RGB", true, false);
            for (i, k) in ["R", "G", "B"].iter().enumerate() {
                let y = 545 + i as i32 * 55;
                self.text(382, y, 15, L, k, true, false);
                self.rect(430, y - 9, 480, 8, 4, "#4c465a");
                let tint = ["#ff979a", "#91efb2", "#8fb7ff"][i];
                let width = 480 * f.rgb[i] as i32 / 255;
                self.rect(430, y - 9, width, 8, 4, tint);
                self.rect(420 + width, y - 15, 20, 20, 10, tint);
                for value in 0..=255 {
                    self.buttons.push((
                        429 + 480 * value / 255,
                        y - 23,
                        4,
                        36,
                        format!("rgb{i}:{value}"),
                    ));
                }
                self.text(972, y, 17, TXT, &f.rgb[i].to_string(), true, true);
            }
        }
    }
}
