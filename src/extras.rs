use super::*;
use std::io::Cursor;
pub const EVENTS: [(&str, &str); 5] = [
    ("Попадание", "BodyHitSound"),
    ("В голову", "HeadHitSound"),
    ("Выстрел", "ShootSound"),
    ("Убийство", "KillConfirmedSound"),
    ("Появление", "SpawnSound"),
];
pub fn items() -> Vec<Vec<V>> {
    serde_json::from_str(include_str!("../community.json")).unwrap()
}
pub fn ini(path: &Path) -> Result<String> {
    let b = fs::read(path).context("Сначала сохрани настройки оружия в игре")?;
    if b.starts_with(&[255, 254]) {
        ensure!(b.len() % 2 == 0, "Неверная кодировка");
        Ok(String::from_utf16(
            &b[2..]
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )?)
    } else {
        Ok(String::from_utf8(b)?)
    }
}
pub fn replace(s: &str, key: &str, v: &str) -> String {
    let mut found = false;
    let mut lines = vec![];
    let bom = if s.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    for l in s.trim_start_matches('\u{feff}').lines() {
        if l.split_once('=')
            .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        {
            found = true;
            lines.push(format!("{key}={v}"))
        } else {
            lines.push(l.to_owned())
        }
    }
    if !found {
        lines.push(format!("{key}={v}"))
    }
    format!("{bom}{}\r\n", lines.join("\r\n"))
}
pub(super) fn fetch(t: &V) -> Result<Vec<u8>> {
    let url = t["url"].as_str().context("Нет ссылки")?;
    if url.starts_with("studio_sounds/") {
        return Ok(STUDIO_SOUNDS
            .iter()
            .find(|p| p.0 == url)
            .context("Нет звука набора")?
            .1
            .to_vec());
    }
    if url.starts_with("sounds/") {
        return Ok(PACK
            .iter()
            .find(|p| p.0 == url)
            .context("Нет звука")?
            .1
            .to_vec());
    }
    ensure!(
        url.starts_with("https://raw.githubusercontent.com/")
            || url.starts_with(
                "https://wafaeokgpcfahnnaydme.supabase.co/storage/v1/object/public/sounds/"
            ),
        "Неизвестный источник"
    );
    catalog::get(url).context("Не удалось загрузить файл из источника")
}
pub fn theme(dir: &Path, t: &V) -> Result<String> {
    let mut v = if t["data"].is_object() {
        t["data"].clone()
    } else {
        parse_json(&fetch(t)?)?
    };
    ensure!(v.is_object(), "Неверный формат темы");
    v["themeName"] = t["name"].clone();
    import_data(dir, v)
}
pub fn wave(b: &[u8]) -> Result<Vec<u8>> {
    let mut a = lewton::inside_ogg::OggStreamReader::new(Cursor::new(b))
        .map_err(|_| anyhow::anyhow!("Не удалось прочитать OGG"))?;
    let ch = a.ident_hdr.audio_channels as u16;
    let rate = a.ident_hdr.audio_sample_rate;
    ensure!(
        (1..=2).contains(&ch) && (8000..=192000).contains(&rate),
        "Формат звука не поддерживается"
    );
    let mut pcm = Vec::new();
    while let Some(p) = a
        .read_dec_packet_itl()
        .map_err(|_| anyhow::anyhow!("Ошибка декодирования"))?
    {
        pcm.extend(p.iter().flat_map(|x| x.to_le_bytes()));
        ensure!(pcm.len() <= 16 * 1024 * 1024, "Длинная запись");
    }
    ensure!(!pcm.is_empty(), "Пустой звук");
    let len = pcm.len() as u32;
    let mut data = b"RIFF".to_vec();
    data.extend((36 + len).to_le_bytes());
    data.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    data.extend(ch.to_le_bytes());
    data.extend(rate.to_le_bytes());
    data.extend((rate * ch as u32 * 2).to_le_bytes());
    data.extend((ch * 2).to_le_bytes());
    data.extend(b"\x10\0data");
    data.extend(len.to_le_bytes());
    data.extend(pcm);
    Ok(data)
}
pub fn png(b: &[u8]) -> Result<resvg::tiny_skia::Pixmap> {
    let mut d = png::Decoder::new(Cursor::new(b));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info()?;
    ensure!(
        r.info().width <= 512 && r.info().height <= 512,
        "Слишком большой прицел"
    );
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf)?;
    let mut result =
        resvg::tiny_skia::Pixmap::new(info.width, info.height).context("Размер PNG")?;
    for (p, s) in result
        .pixels_mut()
        .iter_mut()
        .zip(buf.chunks_exact(info.color_type.samples()))
    {
        let (r, g, b, a) = match s {
            [r, g, b, a] => (*r, *g, *b, *a),
            [r, g, b] => (*r, *g, *b, 255),
            [g, a] => (*g, *g, *g, *a),
            [g] => (*g, *g, *g, 255),
            _ => bail!("Неверный PNG"),
        };
        *p = resvg::tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply()
    }
    Ok(result)
}
pub fn asset(home: &Path, t: &V, kind: usize, idx: usize) -> Result<Vec<u8>> {
    let idx = t["orig_index"].as_u64().unwrap_or(idx as u64) as usize;
    if kind == 2 && t["src"] == "Aim Studio" {
        return fetch(t);
    }
    let dir = home.join("Cache14");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{kind}-{idx}.bin"));
    let data = if path.is_file() && path.metadata()?.len() < 1048576 {
        fs::read(&path)?
    } else {
        fetch(t)?
    };
    if kind == 2 {
        wave(&data)?;
    } else {
        png(&data)?;
    }
    if !path.exists() && t["src"] != "143AC" {
        fs::write(path, &data)?
    }
    Ok(data)
}
#[cfg(windows)]
pub fn stop() {
    unsafe {
        windows_sys::Win32::Media::Audio::PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
    }
}
#[cfg(windows)]
pub fn play(bytes: &[u8]) -> Result<()> {
    use windows_sys::Win32::Media::Audio::*;
    let data = wave(bytes)?;
    // Synchronous playback on a worker keeps the borrowed buffer alive.
    let ok = unsafe {
        PlaySoundW(
            data.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_NODEFAULT | SND_SYNC,
        )
    };
    ensure!(ok != 0, "Не удалось воспроизвести звук");
    Ok(())
}
pub fn apply(local: &Path, g: &Path, t: &V, kind: usize, event: usize, data: Vec<u8>) -> Result<P> {
    ensure!(valid(g), "Укажи папку игры");
    let id = t["name"].as_str().context("Нет названия")?;
    ensure!(
        !id.contains(['/', '\\', ':', '\n', '\r', '?', '*', '|', '"', '<', '>']) && id.len() < 190,
        "Имя файла не подходит для Windows"
    );
    let (folder, file, key, value) = if kind == 2 {
        wave(&data)?;
        (
            "sounds",
            format!("{id}.ogg"),
            EVENTS[event].1,
            id.to_string(),
        )
    } else {
        png(&data)?;
        (
            "crosshairs",
            format!("{id}.png"),
            "CrosshairFile",
            format!("{id}.png"),
        )
    };
    let path = g.join("FPSAimTrainer").join(folder).join(&file);
    let mut jobs = vec![(format!("{folder}/{file}"), path, data)];
    if kind == 2 && event >= 3 {
        let p = saves(g).join(PROFILE);
        let mut d = read(&p)?;
        ensure!(d["stringSettings"].is_object(), "Неизвестный профиль");
        d["stringSettings"][format!("EStringSettingId::{key}")] = json!(value);
        jobs.push((
            format!("SaveGames/{PROFILE}"),
            p,
            serde_json::to_vec_pretty(&d)?,
        ))
    } else {
        let p = saves(g).join("weaponsettings.ini");
        let new = replace(&ini(&p)?, key, &value);
        jobs.push(("SaveGames/weaponsettings.ini".into(), p, new.into_bytes()));
    }
    write_jobs(local, jobs)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_themes() -> Result<()> {
        let groups = items();
        let dir = std::env::temp_dir().join(format!("themes-{}", stamp()));
        let mut names = std::collections::BTreeSet::new();
        let mut count = 0;
        for (i, row) in groups[0].iter().enumerate() {
            let dir = dir.join(i.to_string());
            let name = theme(&dir, row)?;
            assert!(names.insert(name.to_lowercase()));
            let parsed = read(&dir.join(format!("{name}.json")))?;
            assert_eq!(parsed["themeName"], name);
            for (k, v) in row["view"].as_object().unwrap() {
                assert_eq!(parsed[k], *v);
            }
            if row["group"] == "new" {
                count += 1;
            }
        }
        assert_eq!(count, 154);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn community() -> Result<()> {
        let groups = items();
        let qa = std::env::var_os("QA_FILES").map(P::from);
        let base: V =
            serde_json::from_slice(include_bytes!("../pack/SaveGames/PrimaryUserSettings.json"))?;
        for (k, g) in groups.iter().enumerate() {
            for (i, t) in g.iter().enumerate() {
                let i = t["orig_index"].as_u64().unwrap_or(i as u64);
                let path = qa.as_ref().map(|p| p.join(format!("{k}-{i}")));
                if k == 1 && (t["src"] == "143AC" || t["src"] == "Aim Studio") {
                    if let Err(e) = wave(&fetch(t)?) {
                        panic!("INVALID {k} {i} {e}")
                    };
                    continue;
                }
                if let Some(p) = path {
                    let bytes = fs::read(&p)?;
                    let r = match k {
                        0 => {
                            let mut theme = read(&p)?;
                            theme["themeName"] = t["name"].clone();
                            merge(&mut base.clone(), &theme).map(|_| ())
                        }
                        1 => wave(&bytes).map(|_| ()),
                        _ => png(&bytes).map(|_| ()),
                    };
                    if let Err(e) = r {
                        panic!("INVALID {k} {i} {e}")
                    }
                }
            }
        }
        Ok(())
    }
}

#[test]
#[ignore = "Regenerate embedded preview pixels from the reviewed PNG collection"]
fn export_thumbnail_data() -> Result<()> {
    let Some(dir) = std::env::var_os("PREVIEW_INPUT") else {
        return Ok(());
    };
    let mut out = vec![];
    for (i, t) in items()[2].iter().enumerate() {
        let src = png(&fs::read(Path::new(&dir).join(format!("2-{i}")))?)?;
        let mut pixels = Vec::new();
        for (x, p) in src.pixels().iter().enumerate() {
            if p.alpha() == 0 {
                continue;
            }
            pixels.extend((x as u32).to_le_bytes());
            pixels.extend([p.red(), p.green(), p.blue(), p.alpha()]);
        }
        if pixels.is_empty() {
            assert_eq!(t["name"], "blank")
        }
        out.extend(src.width().to_le_bytes());
        out.extend(src.height().to_le_bytes());
        out.extend((pixels.len() as u32).to_le_bytes());
        out.extend(pixels);
    }
    fs::write("reticles.bin", out)?;
    Ok(())
}
