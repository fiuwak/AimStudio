use super::*;
pub const STYLES: [&str; 8] = [
    "Все",
    "Тихий бас",
    "Громкий бас",
    "Звонкие",
    "Мультяшные",
    "Смешные",
    "Короткие",
    "Другие",
];

const RATE: usize = 44100;
pub const VOICES: [[&str; 3]; 2] = [["Бархат", "Кик", "Пульс"], ["Стекло", "Колокол", "Искра"]];
pub const COUNT: [usize; 2] = [50, 50];
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tone {
    pub hz: usize,
    pub level: usize,
}
impl Default for Tone {
    fn default() -> Self {
        Self::at(0, 0)
    }
}
impl Tone {
    pub fn bank(self) -> usize {
        usize::from(self.hz > 250)
    }
    fn voice(self) -> usize {
        match self.hz {
            20..=78 | 251..=899 => 0,
            79..=165 | 900..=3499 => 1,
            _ => 2,
        }
    }
    pub fn name(self) -> &'static str {
        VOICES[self.bank()][self.voice()]
    }
    pub fn code(self) -> usize {
        self.hz * 101 + self.level
    }
    pub fn decode(code: usize) -> Option<Self> {
        let t = Self {
            hz: code / 101,
            level: code % 101,
        };
        ((20..=12000).contains(&t.hz) && t.level > 0).then_some(t)
    }
    pub fn at(bank: usize, i: usize) -> Self {
        let x = i as f64 / (COUNT[bank] - 1) as f64;
        let hz = if bank == 0 {
            20. + 230. * x.powf(1.15)
        } else {
            251. * (12000f64 / 251.).powf(x)
        };
        Self {
            hz: hz.round() as usize,
            level: 100,
        }
    }
    pub fn note(self, n: usize) -> usize {
        let f = (self.hz as f64 * [1., 1.25, 0.8, 1.5, 1.125][n]).round() as usize;
        if f > 12000 {
            f / 2
        } else if f < 20 {
            f * 2
        } else {
            f
        }
    }
    pub fn ms(self, n: usize) -> usize {
        let dur = [160, 195, 92, 345, 260][n] + [0, 38, 12][self.voice()];
        dur.max(3200usize.div_ceil(self.note(n)))
    }
    // Mix a short transient from a local recording into a tuned, damped resonator.
    fn pcm(self, n: usize) -> Result<Vec<f32>> {
        use std::f32::consts::TAU;
        let hit = [
            ["kick-deep", "kick-tape", "kick-heavy"],
            ["Bell1", "Bell2", "Bell3"],
        ][self.bank()][self.voice()];
        let raw = extras::wave(&extras::fetch(&json!({"url":format!("sounds/{hit}.ogg")}))?)?;
        let rate = u32::from_le_bytes(raw[24..28].try_into()?) as usize;
        let stride = 2 * raw[22] as usize;
        let attack = raw[44..]
            .chunks_exact(stride)
            .take(rate / 20)
            .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32)
            .collect::<Vec<_>>();
        let scale = attack.iter().fold(1f32, |a, b| a.max(b.abs()));
        let f = self.note(n) as f32;
        let length = self.ms(n) * RATE / 1000;
        let mut pcm = Vec::with_capacity(length);
        let (h, j, a, b, k) = match (self.bank(), self.voice()) {
            (0, 0) => (2., 3., 0.12, 0.04, 3.8),
            (0, 1) => (2., 3., 0.40, 0.24, 5.1),
            (0, _) => (3., 5., 0.32, 0.13, 3.4),
            (1, 0) => (2.7, 4.1, 0.24, 0.1, 3.9),
            (1, 1) => (1.51, 2.4, 0.39, 0.25, 3.1),
            _ => (2., 3.7, 0.43, 0.29, 5.0),
        };
        for i in 0..length {
            let s = i as f32 / RATE as f32;
            let u = i as f32 / length as f32;
            let phase = TAU * f * s;
            let partial = |r: f32| {
                if f * r < 17800. {
                    (phase * r).sin()
                } else {
                    0.
                }
            };
            let transient = attack.get(i * rate / RATE).copied().unwrap_or_default() / scale
                * (1. - s * 20.).max(0.).powi(2);
            let trem = if self.voice() == 2 {
                0.76 + 0.24 * (TAU * 2.5 * u).cos()
            } else {
                1.
            };
            let rise = (s * if self.voice() == 0 { 350. } else { 900. }).min(1.);
            let tail = ((1. - u) * 6.).min(1.);
            let env = rise * tail * (-k * u).exp();
            pcm.push(
                env * (trem * phase.sin()
                    + (-3. * u).exp() * (a * partial(h) + b * partial(j))
                    + [0.09, 0.30, 0.2][self.voice()] * transient),
            );
        }
        // Match the strongest 40 ms window across pitches and cap peaks before encoding.
        let rms = window_rms(&pcm);
        let peak = pcm.iter().fold(0f32, |a, b| a.max(b.abs()));
        let db = -46. + 32. * (self.level - 1) as f32 / 99. - [0., 1., 4., 0., 3.][n];
        let gain = (10f32.powf(db / 20.) / rms).min(0.7 / peak);
        for v in &mut pcm {
            *v *= gain;
        }
        Ok(pcm)
    }
    pub fn encode(self, n: usize) -> Result<Vec<u8>> {
        let x = self.pcm(n)?;
        let mut builder = vorbis_rs::VorbisEncoderBuilder::new_with_serial(
            (RATE as u32).try_into()?,
            1u8.try_into()?,
            Vec::new(),
            (self.code() * 5 + n) as i32,
        );
        builder.bitrate_management_strategy(
            vorbis_rs::VorbisBitrateManagementStrategy::QualityVbr {
                target_quality: 0.65,
            },
        );
        let mut encoder = builder.build()?;
        encoder.encode_audio_block([x.as_slice()])?;
        let data = encoder.finish()?;
        extras::wave(&data)?;
        Ok(data)
    }
}
fn window_rms(x: &[f32]) -> f32 {
    let mut sum = 0f32;
    let mut best = 0f32;
    let width = RATE / 25;
    for (i, v) in x.iter().enumerate() {
        sum += v * v;
        if i >= width {
            sum -= x[i - width].powi(2);
        }
        best = best.max(sum);
    }
    (best / width as f32).sqrt()
}
pub fn install(local: &Path, g: &Path, tone: Tone, only: usize) -> Result<P> {
    ensure!(valid(g) && only <= 5, "Укажи папку игры на первой вкладке");
    let save = saves(g);
    let weapon = save.join("weaponsettings.ini");
    let profile = save.join(PROFILE);
    let mut w = if only < 3 || only == 5 {
        extras::ini(&weapon)?
    } else {
        String::new()
    };
    let mut p = if only >= 3 {
        read(&profile).context("Сначала сохрани настройки в игре")?
    } else {
        V::Null
    };
    ensure!(
        only < 3 || p["stringSettings"].is_object(),
        "Неизвестный формат профиля"
    );
    let mut jobs = vec![];
    for (n, &(_, k)) in extras::EVENTS.iter().enumerate() {
        if only != 5 && only != n {
            continue;
        }
        let bytes = tone.encode(n)?;
        let id = format!("AS18_{}", k);
        let target = g.join("FPSAimTrainer/sounds").join(format!("{id}.ogg"));
        // Reuse five stable slots. Only replace audio generated for that slot.
        if target.try_exists()? {
            ensure!(
                target.metadata()?.len() < 1024 * 1024,
                "Файл {id}.ogg занят"
            );
            let previous = fs::read(&target)?;
            let owned = previous
                .get(14..18)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .map(|sn| sn as usize)
                .filter(|sn| sn % 5 == n)
                .and_then(|sn| Tone::decode(sn / 5))
                .and_then(|v| v.encode(n).ok());
            ensure!(
                owned.as_deref() == Some(&previous[..]),
                "Файл {id}.ogg занят. Изменения отменены."
            );
        }
        jobs.push((format!("sounds/{id}.ogg"), target, bytes));
        if n < 3 {
            w = extras::replace(&w, k, &id)
        } else {
            p["stringSettings"][format!("EStringSettingId::{k}")] = json!(id)
        }
    }
    if only == 5 || only < 3 {
        jobs.push((
            "SaveGames/weaponsettings.ini".into(),
            weapon,
            w.into_bytes(),
        ));
    }
    if only >= 3 {
        jobs.push((
            format!("SaveGames/{PROFILE}"),
            profile,
            serde_json::to_vec_pretty(&p)?,
        ));
    }
    write_jobs(local, jobs)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_every_preset() -> Result<()> {
        assert_eq!(Tone::default().level, 100);
        let mut codes = std::collections::BTreeSet::new();
        for bank in 0..2 {
            {
                let mut last = 0;
                for i in 0..COUNT[bank] {
                    let t = Tone::at(bank, i);
                    assert_eq!(t.bank(), bank);
                    assert!(codes.insert(t.code()));
                    assert_eq!(Tone::decode(t.code()), Some(t));
                    assert!(last < t.hz);
                    last = t.hz;
                    assert_eq!(t.level, 100);
                    for n in 0..5 {
                        let w = extras::wave(&t.encode(n)?)?;
                        let x = w[44..]
                            .chunks_exact(2)
                            .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.)
                            .collect::<Vec<_>>();
                        let rms = window_rms(&x);
                        let peak = x.iter().fold(0f32, |a, b| a.max(b.abs()));
                        assert!(
                            peak < 0.92 && rms > 0.0007,
                            "{t:?}/{n} peak {peak} rms {rms}"
                        );
                        if n == 0 {
                            assert!(
                                (0.16..0.24).contains(&rms),
                                "Unexpected gain for {t:?}: {rms}"
                            );
                        }
                        let mut re = 0.;
                        let mut im = 0.;
                        for (j, &v) in x.iter().enumerate() {
                            let (s, c) = (std::f32::consts::TAU * j as f32 * t.note(n) as f32
                                / RATE as f32)
                                .sin_cos();
                            re += v * c;
                            im += v * s;
                        }
                        let ratio = (re * re + im * im)
                            / (x.len() as f32 * x.iter().map(|v| v * v).sum::<f32>());
                        assert!(ratio > 0.06, "{t:?}/{n} pitch energy ratio {ratio}");
                    }
                }
            }
        }
        assert_eq!(codes.len(), 100);
        Ok(())
    }
    #[test]
    fn installs_cleanly() -> Result<()> {
        let sounds = extras::items().remove(1);
        assert_eq!(sounds.len(), 807);
        for s in &sounds {
            assert!(!s.to_string().to_lowercase().contains("minecraft"));
            assert!(![70, 155, 156, 157, 182].contains(&s["orig_index"].as_u64().unwrap()));
        }
        assert_eq!(
            PACK.iter()
                .filter(|(p, _)| p.starts_with("sounds/"))
                .count(),
            637
        );
        let root = std::env::temp_dir().join(format!("studio-audio-{}", stamp()));
        let g = root.join("Игра");
        let l = root.join("local");
        fs::create_dir_all(saves(&g))?;
        fs::write(g.join("FPSAimTrainer.exe"), b"")?;
        commit(&l, &g, None)?;
        let path = saves(&g).join(PROFILE);
        let ini = saves(&g).join("weaponsettings.ini");
        let aim = saves(&g).join("FovSensConfig.json");
        let b = fs::read(&aim)?;
        let original = read(&path)?;
        let mut expected = original.clone();
        let marker = g.join("FPSAimTrainer/sounds/personal.ogg");
        fs::write(&marker, b"untouched")?;
        let old = fs::read(&ini)?;
        let tone = Tone { hz: 99, level: 48 };
        let backup = install(&l, &g, tone, 5)?;
        assert_eq!(old, fs::read(backup.join("SaveGames/weaponsettings.ini"))?);
        let new = extras::ini(&ini)?;
        for (i, (_, key)) in extras::EVENTS.iter().enumerate() {
            let id = format!("AS18_{}", key);
            if i < 3 {
                assert!(new.contains(&format!("{key}={id}")));
            } else {
                expected["stringSettings"][format!("EStringSettingId::{key}")] = json!(&id);
            }
            assert_eq!(
                fs::read(marker.with_file_name(format!("{id}.ogg")))?,
                tone.encode(i)?
            );
        }
        assert_eq!(read(&path)?, expected);
        install(&l, &g, tone, 5)?;
        install(&l, &g, Tone::default(), 0)?;
        assert_eq!(read(&path)?, expected);
        assert_eq!(fs::read(&aim)?, b);
        assert_eq!(fs::read(&marker)?, b"untouched");
        let other = Tone::at(1, 49);
        let copy = install(&l, &g, other, 5)?;
        assert_eq!(
            fs::read(copy.join("sounds/AS18_BodyHitSound.ogg"))?,
            Tone::default().encode(0)?
        );
        assert_eq!(
            fs::read_dir(marker.parent().unwrap())?
                .flatten()
                .filter(|x| x.file_name().to_string_lossy().starts_with("AS18_"))
                .count(),
            5
        );
        let collision = marker.with_file_name("AS18_SpawnSound.ogg");
        fs::write(&collision, b"personal")?;
        assert!(install(&l, &g, tone, 5).is_err());
        assert_eq!(fs::read(collision)?, b"personal");
        assert_eq!(
            fs::read(marker.with_file_name("AS18_BodyHitSound.ogg"))?,
            other.encode(0)?
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
