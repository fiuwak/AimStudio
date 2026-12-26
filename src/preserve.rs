use super::*;

// Only camera/input settings belong to the user here. For instance,
// DisableSpawnSoundInPlayerFOV and HitPitch are audio options from the pack.
fn camera(key: &str) -> bool {
    let key = key.rsplit("::").next().unwrap_or(key).to_ascii_lowercase();
    key.contains("sens")
        || key.contains("yaw")
        || key.starts_with("films")
        || (key.contains("fov") && !key.contains("sound"))
        || matches!(
            key.as_str(),
            "dpi"
                | "yinvert"
                | "xinvert"
                | "baseincrement"
                | "adscope"
                | "adsscope"
                | "mouseacceleration"
                | "mouseaccel"
                | "mousefiltering"
                | "mousesmoothing"
        )
}
fn profile(path: &Path, pack: &[u8]) -> Result<Vec<u8>> {
    let user = read(path).context("Не удалось прочитать профиль. Замена отменена")?;
    let mut new: V = serde_json::from_slice(pack)?;
    ensure!(
        user["floatSettings"].is_object(),
        "Неизвестный формат профиля. Замена отменена"
    );
    for group in [
        "floatSettings",
        "integerSettings",
        "stringSettings",
        "booleanSettings",
        "vectorSettings",
    ] {
        let out = new[group].as_object_mut().context("Формат комплекта")?;
        out.retain(|key, _| !camera(key));
        if let Some(section) = user.get(group) {
            for (k, v) in section
                .as_object()
                .context("Неверный формат раздела профиля")?
            {
                if camera(k) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Ok(serde_json::to_vec_pretty(&new)?)
}
fn weapon(path: &Path, pack: &[u8]) -> Result<Vec<u8>> {
    let data = fs::read(path)?;
    let bytes = if data.starts_with(&[255, 254]) {
        ensure!(data.len() % 2 == 0, "Неверная кодировка weaponsettings.ini");
        let words = data[2..]
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>();
        String::from_utf16(&words)?
    } else {
        String::from_utf8(data).context("Не удалось прочитать weaponsettings.ini")?
    };
    let key = |s: &str| s.split_once('=').is_some_and(|(k, _)| camera(k.trim()));
    let user = bytes.trim_start_matches('\u{feff}');
    ensure!(
        !user.lines().any(|s| s.trim_start().starts_with('[')),
        "Неизвестный формат weaponsettings.ini. Замена отменена"
    );
    let mut lines = std::str::from_utf8(pack)?
        .lines()
        .filter(|s| !key(s))
        .collect::<Vec<_>>();
    lines.extend(user.lines().filter(|s| key(s)));
    Ok(lines.join("\r\n").into_bytes())
}
pub fn prepare(key: &str, path: &Path, pack: &[u8]) -> Result<Option<Vec<u8>>> {
    if path.try_exists()? {
        match key {
            "SaveGames/FovSensConfig.json" => return Ok(None),
            "SaveGames/PrimaryUserSettings.json" => return profile(path, pack).map(Some),
            "SaveGames/weaponsettings.ini" => return weapon(path, pack).map(Some),
            _ => (),
        }
    }
    Ok(Some(pack.to_vec()))
}
