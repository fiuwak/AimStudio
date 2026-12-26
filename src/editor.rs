use super::*;
pub type Rgb = [u8; 3];
pub const GROUPS: [&str; 5] = ["Мишень", "Окружение", "Прицел", "Меню", "HUD"];
// key, label, glow setting, group
pub const FIELDS: &[(&str, &str, &str, usize)] = &[
    ("EnemyBodyColor", "Шарик · тело", "EnemyGlowUpBody", 0),
    ("EnemyHeadColor", "Голова", "EnemyGlowUpHead", 0),
    ("EnemyOutlineColor", "Контур", "EnemyOutlineGlow", 0),
    (
        "EnemyBodyColorOnLookAt",
        "Тело · наведение",
        "EnemyGlowUpBodyOnLookAt",
        0,
    ),
    (
        "EnemyHeadColorOnLookAt",
        "Голова · наведение",
        "EnemyGlowUpHeadOnLookAt",
        0,
    ),
    (
        "EnemyBodyColorOnHit",
        "Тело · попадание",
        "EnemyGlowUpBodyOnHit",
        0,
    ),
    (
        "EnemyHeadColorOnHit",
        "Голова · попадание",
        "EnemyGlowUpHeadOnHit",
        0,
    ),
    ("WallColor", "Стены", "", 1),
    ("FloorColor", "Пол", "", 1),
    ("CeilingColor", "Потолок", "", 1),
    ("RampColor", "Склоны", "", 1),
    ("SkyColor", "Небо", "", 1),
    ("TeamBodyColor", "Союзник · тело", "TeamGlowUpBody", 1),
    ("TeamHeadColor", "Союзник · голова", "TeamGlowUpHead", 1),
    ("CrosshairColor", "Прицел", "", 2),
    ("HitmarkerColor", "Попадание", "", 2),
    ("HeadHitmarkerColor", "Попадание в голову", "", 2),
    ("Primary", "Основной", "", 3),
    ("Background", "Фон", "", 3),
    ("Secondary", "Дополнительный", "", 3),
    ("SpecialCallToAction", "Акцент", "", 3),
    ("SpecialText", "Текст", "", 3),
    ("ChallengeGraph", "График", "", 3),
    ("InfoDodge", "Уклонение", "", 3),
    ("InfoWeapon", "Оружие", "", 3),
    ("HudEnemyHealthBar", "Здоровье врага", "", 4),
    ("HudHealthBar", "Здоровье", "", 4),
    ("HudTeamHealthBar", "Здоровье команды", "", 4),
    ("HudSpeedBar", "Скорость", "", 4),
    ("HudJetPackBar", "Джетпак", "", 4),
    ("HudWeaponAmmoBar", "Боезапас", "", 4),
    ("HudWeaponChangeBar", "Смена оружия", "", 4),
    ("HudBackground", "Фон HUD", "", 4),
    ("HudBarBackground", "Фон шкалы", "", 4),
    ("HudCountdownTimer", "Таймер", "", 4),
    ("HudMovementBaseScoringBarBad", "Движение · плохо", "", 4),
    ("HudMovementBaseScoringBarOkay", "Движение · средне", "", 4),
    ("HudMovementBaseScoringBarGood", "Движение · хорошо", "", 4),
];
#[derive(Clone, Default)]
pub struct Field {
    pub rgb: Rgb,
    pub glow: f64,
    pub color_changed: bool,
    pub glow_changed: bool,
}
#[derive(Clone, Default)]
pub struct Editor {
    pub fields: Vec<Field>,
    pub selected: usize,
    pub width: f64,
    pub width_changed: bool,
    pub sync: bool,
    pub hit: bool,
    pub look: bool,
    pub hit_changed: bool,
    pub look_changed: bool,
}
fn from_linear(x: f64) -> u8 {
    (x.clamp(0., 1.).powf(1. / 2.2) * 255.).round() as u8
}
fn linear(c: u8) -> f64 {
    (c as f64 / 255.).powf(2.2)
}
fn palette_path(local: &Path) -> P {
    local.join("FPSAimTrainer/Saved/Config/WindowsNoEditor/Palette.ini")
}
fn palette(s: &str, key: &str) -> Option<(std::ops::Range<usize>, [u8; 4])> {
    let marker = format!("({key},");
    let a = s.find(&marker)? + marker.len();
    let b = s[a..].find('(')? + a + 1;
    let end = s[b..].find(')')? + b;
    let data = &s[b..end];
    let part = |label: &str| {
        data.split(',')
            .find_map(|s| s.trim().strip_prefix(label)?.trim().parse::<u8>().ok())
    };
    Some((b..end, [part("R=")?, part("G=")?, part("B=")?, part("A=")?]))
}
fn load_palette(local: &Path) -> Result<String> {
    let p = palette_path(local);
    if p.try_exists()? {
        extras::ini(&p)
    } else {
        Ok(include_str!("../pack/WindowsNoEditor/Palette.ini").to_owned())
    }
}
pub fn weapon_color(weapons: &str, key: &str) -> Rgb {
    let mut c = [255; 3];
    if let Some(row) = weapons.lines().find_map(|s| {
        s.trim_start_matches('\u{feff}')
            .strip_prefix(&format!("{key}="))
    }) {
        for (i, k) in row.split_whitespace().take(3).enumerate() {
            if let Some(x) = k.split('=').nth(1).and_then(|v| v.parse().ok()) {
                c[i] = from_linear(x)
            }
        }
    }
    c
}
impl Editor {
    pub fn load(local: &Path, g: &Path) -> Self {
        let profile = read(&saves(g).join(PROFILE)).unwrap_or_else(|_| {
            serde_json::from_slice(include_bytes!("../pack/SaveGames/PrimaryUserSettings.json"))
                .unwrap()
        });
        let weapons = extras::ini(&saves(g).join("weaponsettings.ini")).unwrap_or_default();
        let p = load_palette(local).unwrap_or_default();
        let mut fields = vec![];
        for &(key, _, glow, group) in FIELDS {
            let rgb = match group {
                2 => weapon_color(&weapons, key),
                3 | 4 => {
                    let [r, g, b, _] = palette(&p, key).map(|p| p.1).unwrap_or([255; 4]);
                    [r, g, b]
                }
                _ if key == "SkyColor" => ["r", "g", "b"].map(|k| {
                    profile["colorSettings"]["EColorSettingId::SkyColor"][k]
                        .as_u64()
                        .unwrap_or(255) as u8
                }),
                _ => ["x", "y", "z"].map(|k| {
                    from_linear(
                        profile["vectorSettings"][format!("EVectorSettingId::{key}")][k]
                            .as_f64()
                            .unwrap_or(1.),
                    )
                }),
            };
            fields.push(Field {
                rgb,
                glow: profile["floatSettings"][format!("EFloatSettingId::{glow}")]
                    .as_f64()
                    .unwrap_or(1.)
                    .clamp(0., 1000.),
                ..Default::default()
            });
        }
        Self {
            fields,
            width: profile["floatSettings"]["EFloatSettingId::EnemyOutlineWidth"]
                .as_f64()
                .unwrap_or(0.),
            sync: true,
            hit: profile["booleanSettings"]["EBooleanSettingId::ChangeEnemyColorOnHit"] == true,
            look: profile["booleanSettings"]["EBooleanSettingId::ChangeEnemyColorOnLookAt"] == true,
            ..Default::default()
        }
    }
    pub fn changed(&self) -> bool {
        self.width_changed
            || self.hit_changed
            || self.look_changed
            || self
                .fields
                .iter()
                .any(|e| e.color_changed || e.glow_changed)
    }
    pub fn edit(&mut self, color: Option<Rgb>, glow: Option<f64>) {
        let id = self.selected;
        for i in [
            Some(id),
            if self.sync {
                match id {
                    0 => Some(1),
                    1 => Some(0),
                    3 => Some(4),
                    4 => Some(3),
                    5 => Some(6),
                    6 => Some(5),
                    _ => None,
                }
            } else {
                None
            },
        ]
        .into_iter()
        .flatten()
        {
            let f = &mut self.fields[i];
            if let Some(rgb) = color {
                f.rgb = rgb;
                f.color_changed = true
            }
            if let Some(x) = glow {
                f.glow = (x * 10.).round().clamp(0., 10000.) / 10.;
                f.glow_changed = true
            }
            if (3..=4).contains(&i) {
                self.look = true;
                self.look_changed = true
            }
            if (5..=6).contains(&i) {
                self.hit = true;
                self.hit_changed = true
            }
        }
    }
    pub fn save(&self, local: &Path, g: &Path) -> Result<P> {
        ensure!(
            valid(g) && self.changed(),
            "Выбери папку игры и измени параметр"
        );
        let dir = saves(g);
        let profile = dir.join(PROFILE);
        let weapon = dir.join("weaponsettings.ini");
        let mut d = read(&profile).context("Сначала запусти игру и сохрани настройки")?;
        for k in [
            "vectorSettings",
            "floatSettings",
            "integerSettings",
            "booleanSettings",
        ] {
            ensure!(d[k].is_object(), "Неизвестный формат профиля")
        }
        let mut ini = None;
        let mut pal = None;
        ensure!(
            d["colorSettings"].is_object() || d["colorSettings"].is_null(),
            "Неизвестный формат цвета неба"
        );
        let mut primary = false;
        let mut jobs = vec![];
        for (f, &(key, _, glow, group)) in self.fields.iter().zip(FIELDS) {
            if !f.color_changed && !f.glow_changed {
                continue;
            }
            let [r, g, b] = f.rgb;
            let [x, y, z] = f.rgb.map(linear);
            if group == 2 {
                if ini.is_none() {
                    ini = Some(extras::ini(&weapon)?)
                }
                ini = Some(extras::replace(
                    ini.as_ref().unwrap(),
                    key,
                    &format!("X={x:.6} Y={y:.6} Z={z:.6}"),
                ));
                continue;
            }
            if group >= 3 {
                if pal.is_none() {
                    pal = Some(load_palette(local)?)
                }
                let s = pal.as_mut().unwrap();
                let (range, [_, _, _, a]) =
                    palette(s, key).context("Нестандартная палитра. Изменения отменены")?;
                s.replace_range(range, &format!("B={b},G={g},R={r},A={a}"));
                continue;
            }
            primary = true;
            if key.starts_with("Enemy") || key.starts_with("Team") {
                let target = if key.starts_with("Team") {
                    "Team"
                } else {
                    "Enemy"
                };
                let kind = if key.contains("Head") { "Head" } else { "Body" };
                if !key.contains("Outline") {
                    d["booleanSettings"]
                        [format!("EBooleanSettingId::Override{target}{kind}Color")] = json!(true);
                }
            }
            if !glow.is_empty() && f.glow > 1. {
                enable_glow(&mut d)
            }
            if f.glow_changed {
                d["floatSettings"][format!("EFloatSettingId::{glow}")] = json!(f.glow);
            }
            if f.color_changed {
                if key == "SkyColor" {
                    d["colorSettings"]["EColorSettingId::SkyColor"] =
                        json!({"r":r,"g":g,"b":b,"a":255});
                    d["booleanSettings"]["EBooleanSettingId::SolidSkyColor"] = json!(true);
                } else {
                    d["vectorSettings"][format!("EVectorSettingId::{key}")] =
                        json!({"x":x,"y":y,"z":z});
                    if group == 1 && !key.starts_with("Team") {
                        d["booleanSettings"]["EBooleanSettingId::OverrideAllNewMapMaterials"] =
                            json!(true);
                    }
                }
            }
        }
        if self.width_changed {
            primary = true;
            d["floatSettings"]["EFloatSettingId::EnemyOutlineWidth"] = json!(self.width);
        }
        for (flag, name, state) in [
            (self.look_changed, "LookAt", self.look),
            (self.hit_changed, "Hit", self.hit),
        ] {
            if flag {
                primary = true;
                d["booleanSettings"][format!("EBooleanSettingId::ChangeEnemyColorOn{name}")] =
                    json!(state);
            }
        }
        if primary {
            jobs.push((
                format!("SaveGames/{PROFILE}"),
                profile,
                serde_json::to_vec_pretty(&d)?,
            ))
        }
        if let Some(s) = ini {
            jobs.push((
                "SaveGames/weaponsettings.ini".into(),
                weapon,
                s.into_bytes(),
            ))
        }
        if let Some(s) = pal {
            jobs.push((
                "WindowsNoEditor/Palette.ini".into(),
                palette_path(local),
                s.into_bytes(),
            ))
        }
        write_jobs(local, jobs)
    }
}
pub fn enable_glow(d: &mut V) {
    let q = &mut d["integerSettings"]["EIntegerSettingId::SceneColorFormat"];
    if q.as_f64().unwrap_or(0.) < 2. {
        *q = json!(2)
    }
}

#[test]
fn edit_profile() -> Result<()> {
    let root = std::env::temp_dir().join(format!("glow-{}", stamp()));
    let g = root.join("Игра");
    let l = root.join("local");
    fs::create_dir_all(saves(&g))?;
    fs::write(g.join("FPSAimTrainer.exe"), b"")?;
    commit(&l, &g, None)?;
    let path = saves(&g).join(PROFILE);
    let orig = read(&path)?;
    let aim = saves(&g).join("FovSensConfig.json");
    let b = fs::read(&aim)?;
    let w = saves(&g).join("weaponsettings.ini");
    let old = extras::ini(&w)?;
    let mut e = Editor::load(&l, &g);
    assert_eq!(e.fields.len(), 38);
    e.edit(Some([65, 220, 255]), Some(10.));
    assert_eq!(e.fields[1].rgb, [65, 220, 255]);
    e.selected = 2;
    e.edit(Some([255, 0, 50]), Some(4.));
    e.width = 1.5;
    e.width_changed = true;
    e.selected = 5;
    e.edit(None, Some(12.));
    e.selected = 3;
    e.edit(None, Some(8.));
    for i in 7..FIELDS.len() {
        e.selected = i;
        e.edit(Some([200, 73, 125]), None)
    }
    let backup = e.save(&l, &g)?;
    let now = read(&path)?;
    assert_eq!(read(&backup.join("SaveGames").join(PROFILE))?, orig);
    assert_eq!(
        now["floatSettings"]["EFloatSettingId::EnemyGlowUpBody"],
        10.
    );
    assert_eq!(
        now["floatSettings"]["EFloatSettingId::EnemyGlowUpHead"],
        10.
    );
    assert_eq!(
        now["floatSettings"]["EFloatSettingId::EnemyOutlineGlow"],
        4.
    );
    assert_eq!(
        now["integerSettings"]["EIntegerSettingId::SceneColorFormat"],
        2
    );
    for k in ["XSens", "YSens", "FOV"] {
        let k = format!("EFloatSettingId::{k}");
        assert_eq!(now["floatSettings"][&k], orig["floatSettings"][&k])
    }
    assert_eq!(fs::read(&aim)?, b);
    let edited = Editor::load(&l, &g);
    assert!(edited.hit && edited.look && !edited.changed());
    assert_eq!(edited.width, 1.5);
    for (i, f) in edited.fields.iter().enumerate() {
        assert_eq!(f.rgb, e.fields[i].rgb, "{}", FIELDS[i].0)
    }
    assert_eq!(palette(&load_palette(&l)?, "Background").unwrap().1[3], 143);
    let items = extras::items();
    let t = items[1].iter().find(|t| t["src"] == "143AC").unwrap();
    for i in 0..5 {
        let data = extras::asset(&l, t, 2, 0)?;
        extras::apply(&l, &g, t, 2, i, data)?;
        let key = extras::EVENTS[i].1;
        if i < 3 {
            assert!(extras::ini(&w)?.contains(&format!("{key}={}", t["name"].as_str().unwrap())))
        } else {
            assert_eq!(
                read(&path)?["stringSettings"][format!("EStringSettingId::{key}")],
                t["name"]
            )
        }
    }
    let new = extras::ini(&w)?;
    for row in old
        .lines()
        .filter(|s| s.contains("Sens") || s.contains("FOV"))
    {
        assert!(new.contains(row))
    }
    fs::remove_dir_all(root)?;
    Ok(())
}
