#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value as V};
use std::{
    fs,
    path::{Path, PathBuf as P},
    time::{SystemTime, UNIX_EPOCH},
};
include!(concat!(env!("OUT_DIR"), "/assets.rs"));
const NAME: &str = "EStringSettingId::CurrentThemeName";
mod distinct;
mod editor;
mod extras;
mod preserve;
mod soundsets;
const PROFILE: &str = "PrimaryUserSettings.json";
fn stamp() -> String {
    format!(
        "{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
fn read(p: &Path) -> Result<V> {
    ensure!(p.metadata()?.len() <= 1024 * 1024, "Слишком большой JSON");
    let data = fs::read(p)?;
    parse_json(&data)
}
fn parse_json(data: &[u8]) -> Result<V> {
    if let Some(raw) = data.strip_prefix(&[255, 254]) {
        ensure!(raw.len() % 2 == 0, "Неверная кодировка");
        let text = String::from_utf16(
            &raw.chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )?;
        return Ok(serde_json::from_str(&text)?);
    }
    Ok(serde_json::from_slice(
        data.strip_prefix(&[239, 187, 191]).unwrap_or(&data),
    )?)
}
fn validate(t: &V) -> Result<&str> {
    let name = t["themeName"].as_str().context("Нет themeName в JSON")?;
    ensure!(
        !name.trim().is_empty()
            && name.len() < 140
            && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && !name.chars().any(char::is_control)
            && !name.ends_with([' ', '.'])
            && !matches!(
                name.split('.').next().unwrap().to_uppercase().as_str(),
                "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
            )
            && !["COM", "LPT"]
                .iter()
                .any(|a| name.to_uppercase().starts_with(a)
                    && name.split('.').next().unwrap().chars().count() == 4),
        "Недопустимое имя темы"
    );
    ensure!(
        t["wallMaterial"].is_string()
            && t["floorMaterial"].is_string()
            && t["wallTint"]["x"].is_number()
            && t["enemyBodyColor"]["x"].is_number(),
        "Это не тема KovaaK’s"
    );
    Ok(name)
}
fn merge(d: &mut V, t: &V) -> Result<usize> {
    let name = validate(t)?;
    ensure!(
        d["stringSettings"].is_object()
            && d["vectorSettings"].is_object()
            && d["floatSettings"].is_object(),
        "Неизвестный формат настроек"
    );
    let mut schema: V = serde_json::from_slice(include_bytes!(
        "../pack/SaveGames/Themes/143AimClubDark.json"
    ))?;
    for k in [
        "enemyOutlineGlow",
        "enemyOutlineWidth",
        "enemyOutlineSizeThreshold",
    ] {
        schema[k] = json!(1);
    }
    schema["enemyOutlineColor"] = json!({"x":0,"y":0,"z":0});
    let mut n = 0;
    for (field, example) in schema.as_object().unwrap() {
        let Some(v) = t.get(field) else { continue };
        let key = match field.as_str() {
            "themeName" => continue,
            "wallTint" => "WallColor",
            "floorTint" => "FloorColor",
            "rampTint" => "RampColor",
            "ceilingTint" => "CeilingColor",
            "enemyColorMetallic" => "EnemyMetalic",
            "enemyColorRoughness" => "EnemyRoughness",
            "enemyColorFullBright" => "EnemyFullBright",
            "setEnemyBodyColorAsAttackColor" => "EnemyAttacksColoredByBody",
            "skyPresetId" => "SkyPreset",
            "cloudCoverId" => "CloudCover",
            "sunVisible" => "ShowSunInSkybox",
            _ => field,
        };
        let (group, prefix) = if example.is_boolean() {
            ensure!(v.is_boolean(), "Ошибка {field}");
            ("boolean", "Boolean")
        } else if example.is_string() {
            ensure!(v.as_str().is_some_and(|s| s.len() < 256), "Ошибка {field}");
            ("string", "String")
        } else if example.is_object() {
            for k in example.as_object().unwrap().keys() {
                ensure!(v[k].is_number(), "Ошибка {field}")
            }
            if field == "skyColor" {
                ("color", "Color")
            } else {
                ("vector", "Vector")
            }
        } else {
            ensure!(v.is_number(), "Ошибка {field}");
            if field.ends_with("Id") {
                ("integer", "Integer")
            } else {
                ("float", "Float")
            }
        };
        let mut suffix = key.to_owned();
        suffix[..1].make_ascii_uppercase();
        let map = d
            .get_mut(format!("{group}Settings"))
            .and_then(V::as_object_mut)
            .context("Не хватает раздела настроек")?;
        map.insert(format!("E{prefix}SettingId::{suffix}"), v.clone());
        n += 1
    }
    d["stringSettings"][NAME] = json!(name);
    Ok(n)
}
fn import(dir: &Path, file: &Path) -> Result<String> {
    let t = read(file).context("Не удалось прочитать тему")?;
    import_data(dir, t)
}
fn import_data(dir: &Path, t: V) -> Result<String> {
    let name = validate(&t)?;
    let mut d: V =
        serde_json::from_slice(include_bytes!("../pack/SaveGames/PrimaryUserSettings.json"))?;
    merge(&mut d, &t)?;
    fs::create_dir_all(dir)?;
    static LIBRARY: std::sync::Mutex<Option<distinct::Library>> = std::sync::Mutex::new(None);
    let mut guard = LIBRARY.lock().unwrap_or_else(|e| e.into_inner());
    let sig = distinct::signature(&t);
    let library = guard.get_or_insert_with(Default::default);
    library.load(dir, "");
    if let Some(saved) = library.existing(&sig) {
        return Ok(saved.to_string());
    }
    ensure!(
        !dir.join(format!("{name}.json")).try_exists()?,
        "Другая тема с таким названием уже сохранена. Измени themeName в JSON."
    );
    let tmp = dir.join(format!("{}.part", stamp()));
    fs::write(&tmp, serde_json::to_vec_pretty(&t)?)?;
    fs::rename(tmp, dir.join(format!("{name}.json")))?;
    Ok(name.to_owned())
}
fn valid(p: &Path) -> bool {
    p.join("FPSAimTrainer.exe").is_file() && p.join("FPSAimTrainer").is_dir()
}
fn saves(game: &Path) -> P {
    game.join("FPSAimTrainer/Saved/SaveGames")
}
fn commit(local: &Path, game: &Path, theme: Option<&Path>) -> Result<P> {
    ensure!(valid(game), "Выбери папку с FPSAimTrainer.exe");
    let save = saves(game);
    let config = local.join("FPSAimTrainer/Saved/Config/WindowsNoEditor");
    let mut jobs: Vec<(String, P, Vec<u8>)> = vec![];
    if let Some(p) = theme {
        let t = read(p)?;
        let name = validate(&t)?;
        let dest = save.join(PROFILE);
        let mut d = read(&dest).context("Запусти игру хотя бы один раз и закрой её")?;
        merge(&mut d, &t)?;
        if t.as_object()
            .unwrap()
            .iter()
            .any(|(k, v)| k.contains("Glow") && v.as_f64().unwrap_or_default() > 1.)
        {
            editor::enable_glow(&mut d);
        }
        let f = format!("Themes/{name}.json");
        jobs.push((
            format!("SaveGames/{f}"),
            save.join(f),
            serde_json::to_vec_pretty(&t)?,
        ));
        jobs.push((
            format!("SaveGames/{PROFILE}"),
            dest,
            serde_json::to_vec_pretty(&d)?,
        ))
    } else {
        ensure!(PACK.len() == 804, "Неполный комплект");
        for &(path, data) in PACK {
            let (folder, name) = path.split_once('/').unwrap();
            let to = match folder {
                "WindowsNoEditor" => config.join(name),
                "SaveGames" => save.join(name),
                "sounds" => game.join("FPSAimTrainer/sounds").join(name),
                _ => bail!("Неизвестная папка"),
            };
            if let Some(bytes) = preserve::prepare(path, &to, data)? {
                jobs.push((path.to_owned(), to, bytes))
            }
        }
    }
    write_jobs(local, jobs)
}
type Job = (String, P, Vec<u8>);
fn write_jobs(local: &Path, jobs: Vec<Job>) -> Result<P> {
    let backup = local.join("AimStudio/Backups").join(stamp());
    fs::create_dir_all(&backup)?;
    let mut manifest = vec![];
    for (key, to, _) in &jobs {
        let old = backup.join(key);
        fs::create_dir_all(to.parent().unwrap())?;
        let exists = to.try_exists()?;
        if exists {
            ensure!(
                to.is_file() && !to.metadata()?.permissions().readonly(),
                "Нет доступа к {}",
                to.display()
            );
            fs::create_dir_all(old.parent().unwrap())?;
            fs::copy(to, &old).context("Ошибка резервного копирования")?;
        }
        manifest.push(json!({"path":to,"copy":key,"existed":exists}));
    }
    fs::write(
        backup.join("files.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    for (i, (_, to, bytes)) in jobs.iter().enumerate() {
        let tmp = to.with_file_name(format!(".aim-{}.tmp", stamp()));
        let result = (|| -> Result<()> {
            fs::write(&tmp, bytes)?;
            ensure!(fs::read(&tmp)? == *bytes, "Ошибка проверки");
            fs::rename(&tmp, to)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(tmp);
            let mut ok = true;
            for (key, path, _) in jobs[..i].iter().rev() {
                let old = backup.join(key);
                ok &= if old.exists() {
                    fs::copy(old, path).is_ok()
                } else {
                    fs::remove_file(path).is_ok()
                };
            }
            bail!(
                "{} • {}. {}. Копии в {}",
                to.display(),
                e,
                if ok {
                    "Изменения отменены"
                } else {
                    "Проверь восстановление вручную"
                },
                backup.display()
            )
        }
    }
    Ok(backup)
}
mod catalog;
#[cfg(windows)]
mod desktop;
mod ui;
#[cfg(windows)]
fn main() {
    if let Err(e) = desktop::start() {
        rfd::MessageDialog::new()
            .set_title("Aim Studio")
            .set_description(format!(
                "{e:#}\nЖурнал запуска: %LOCALAPPDATA%\\AimStudio\\startup.log"
            ))
            .show();
    }
}
#[cfg(not(windows))]
fn main() {
    println!("Windows 10/11 x64")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundle_and_yanori() -> Result<()> {
        let root = std::env::temp_dir().join(format!("aim-test-{}", stamp()));
        let g = root.join("Игра 1");
        let l = root.join("local");
        let dir = l.join("Themes");
        fs::create_dir_all(saves(&g))?;
        fs::write(g.join("FPSAimTrainer.exe"), b"")?;
        let dest = saves(&g).join(PROFILE);
        fs::write(&dest, b"old")?;
        assert!(commit(&l, &g, None).is_err());
        assert_eq!(fs::read(&dest)?, b"old");
        fs::remove_file(&dest)?;
        let backup = commit(&l, &g, None)?;
        assert!(backup.join("files.json").exists());
        for &(key, bytes) in PACK {
            let p = if key.starts_with("sounds/") {
                g.join("FPSAimTrainer").join(key)
            } else if key.starts_with("SaveGames/") {
                g.join("FPSAimTrainer/Saved").join(key)
            } else {
                l.join("FPSAimTrainer/Saved/Config").join(key)
            };
            assert_eq!(fs::read(p)?, bytes, "{key}");
        }
        let orig = read(&dest)?;
        let mut d = orig.clone();
        assert!(
            merge(
                &mut d,
                &read(&saves(&g).join("Themes/143AimClubDark.json"))?
            )? > 45
        );
        assert_eq!(orig, d, "Mapping must match the installed 143AC profile");
        let p = Path::new("clover-alternate.json");
        let name = import(&dir, p)?;
        let t = read(p)?;
        let fov = saves(&g).join("FovSensConfig.json");
        let f = fs::read(&fov)?;
        let b = commit(&l, &g, Some(&dir.join(format!("{name}.json"))))?;
        assert_eq!(read(&b.join("SaveGames").join(PROFILE))?, orig);
        let d = read(&dest)?;
        assert_eq!(d["stringSettings"][NAME], name);
        assert_eq!(
            d["vectorSettings"]["EVectorSettingId::WallColor"],
            t["wallTint"]
        );
        assert_eq!(
            d["vectorSettings"]["EVectorSettingId::EnemyBodyColor"],
            t["enemyBodyColor"]
        );
        assert_eq!(
            d["integerSettings"]["EIntegerSettingId::SkyPreset"],
            t["skyPresetId"]
        );
        assert_eq!(
            d["stringSettings"]["EStringSettingId::FloorMaterial"],
            t["floorMaterial"]
        );
        assert_eq!(
            read(&saves(&g).join("Themes").join(format!("{name}.json")))?,
            t
        );
        assert_eq!(f, fs::read(&fov)?);
        assert_eq!(
            d["floatSettings"]["EFloatSettingId::EnemyVolume"],
            orig["floatSettings"]["EFloatSettingId::EnemyVolume"]
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn reject_paths_and_bad_input() {
        let mut t = read(Path::new("clover-alternate.json")).unwrap();
        for n in ["../outside", r"..\admin", "NUL", "COM1", "c:bad", "a|b", ""] {
            t["themeName"] = json!(n);
            assert!(validate(&t).is_err());
        }
        assert!(validate(&json!({"themeName":"ok"})).is_err());
    }
}
#[cfg(test)]
#[test]
fn keep_player_input() -> Result<()> {
    let root = std::env::temp_dir().join(format!("aim-input-{}", stamp()));
    let g = root.join("Steam");
    let l = root.join("local");
    let dir = saves(&g);
    fs::create_dir_all(&dir)?;
    fs::write(g.join("FPSAimTrainer.exe"), b"")?;
    let p = dir.join(PROFILE);
    let ini = dir.join("weaponsettings.ini");
    let orig = json!({"floatSettings":{"EFloatSettingId::XSens":0.251,"EFloatSettingId::YSens":0.31,"EFloatSettingId::FOV":111.25,"EFloatSettingId::CustomYaw":0.022},"integerSettings":{"EIntegerSettingId::DPI":800,"EIntegerSettingId::FOVScalarTargetEnum":7,"EIntegerSettingId::SensitivityScaleTargetEnum":5},"stringSettings":{"EStringSettingId::SensScaleString":"Valorant","EStringSettingId::FOVScaleString":"Quake/Source"}});
    fs::write(&p, serde_json::to_vec(&orig)?)?;
    fs::write(&ini,"\u{feff}OverrideSens=true\r\nHorizontalSens=1.22\r\nZoomSensMultiplier=0.82\r\nADSZoomFOV=49\r\nBodyHitSound=old")?;
    let f = dir.join("FovSensConfig.json");
    fs::write(&f, b"[{}]")?;
    for _ in 0..2 {
        let b = commit(&l, &g, None)?;
        let d = read(&p)?;
        for (k, v) in orig.as_object().unwrap() {
            for (field, value) in v.as_object().unwrap() {
                assert_eq!(d[k][field], *value);
            }
        }
        assert_eq!(d["stringSettings"][NAME], "143AimClubDark");
        assert!(d["integerSettings"]
            .get("EIntegerSettingId::FILMSCustomAspectX")
            .is_none());
        assert_eq!(fs::read(&f)?, b"[{}]");
        let a = fs::read_to_string(&ini)?;
        for text in [
            "OverrideSens=true",
            "HorizontalSens=1.22",
            "ZoomSensMultiplier=0.82",
            "ADSZoomFOV=49",
            "BodyHitSound=rxSound3",
        ] {
            assert_eq!(a.matches(text).count(), 1);
        }
        assert!(!a.contains("43.700001"));
        assert!(b.join("SaveGames").join(PROFILE).is_file());
    }
    fs::remove_dir_all(&root)?;
    Ok(())
}
