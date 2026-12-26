use super::*;
use std::collections::HashMap;

// Same lighting, geometry and dimensions as the gallery. Sample the whole room
// and a denser patch over a target, its outline and glow.
pub const WIDTH: usize = (18 * 34 + 15 * 15) * 3;
pub const MAIN: usize = 642;
const INDEX: &[u8; WIDTH * (MAIN + 105)] = include_bytes!("../signatures.bin");
pub fn indexed(i: usize) -> &'static [u8] {
    &INDEX[i * WIDTH..(i + 1) * WIDTH]
}
pub fn in_main(key: &[u8]) -> bool {
    INDEX[..MAIN * WIDTH]
        .chunks_exact(WIDTH)
        .any(|s| same(s, key))
}
pub fn signature(theme: &V) -> Vec<u8> {
    let frame = ui::arena::scene(theme, 308, 124, false);
    let mut sig = Vec::with_capacity(WIDTH);
    for (ys, xs, stride) in [(3..124, 3..308, (7, 9)), (60..90, 107..137, (2, 2))] {
        for y in ys.step_by(stride.0) {
            for x in xs.clone().step_by(stride.1) {
                let i = 4 * (y * 308 + x);
                sig.extend_from_slice(&frame.data()[i..i + 3]);
            }
        }
    }
    debug_assert_eq!(sig.len(), WIDTH);
    sig
}
pub fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != WIDTH || b.len() != WIDTH {
        return false;
    }
    let mut sum = 0;
    for (&x, &y) in a.iter().zip(b) {
        let d = x.abs_diff(y) as usize;
        if d > 9 {
            return false;
        }
        sum += d * d;
        if sum > WIDTH * 14 {
            return false;
        }
    }
    true
}
#[derive(Default)]
pub struct Library {
    cache: HashMap<String, (V, Vec<u8>)>,
    visible: Vec<Vec<u8>>,
}
impl Library {
    pub fn existing(&self, sig: &[u8]) -> Option<&str> {
        self.cache.values().find_map(|(old, s)| {
            if same(s, sig) {
                old["themeName"].as_str()
            } else {
                None
            }
        })
    }

    pub fn contains(&self, sig: &[u8]) -> bool {
        self.visible.iter().any(|a| same(a, sig))
    }
    pub fn load(&mut self, dir: &Path, active: &str) -> Vec<V> {
        let mut items = Vec::new();
        let mut cache = HashMap::new();
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if !p
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("json"))
            {
                continue;
            }
            let Ok(t) = read(&p) else {
                continue;
            };
            let Ok(name) = validate(&t) else {
                continue;
            };
            let name = name.to_owned();
            let id = p.to_string_lossy().to_string();
            let sig = self
                .cache
                .remove(&id)
                .filter(|(old, _)| old == &t)
                .map(|(_, s)| s)
                .unwrap_or_else(|| signature(&t));
            items.push((name, id.clone()));
            cache.insert(id, (t, sig));
        }
        self.cache = cache;
        self.visible.clear();
        items.sort_by_key(|(name, id)| (name != active, name.to_lowercase(), id.clone()));
        let mut rows = Vec::new();
        for (name, id) in items {
            let (t, sig) = &self.cache[&id];
            if self.contains(sig) {
                continue;
            }
            self.visible.push(sig.clone());
            rows.push(json!({"name":name,"view":t}));
        }
        rows.sort_by_key(|v| v["name"].as_str().unwrap().to_lowercase());
        rows
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_catalogs_are_unique() -> Result<()> {
        let groups = extras::items();
        assert_eq!(groups[0].len(), MAIN);
        let mut seen: Vec<Vec<u8>> = vec![];
        for (i, t) in groups[0].iter().enumerate() {
            let sig = signature(&t["data"]);
            assert_eq!(sig, indexed(i), "{}", t["name"]);
            assert!(!seen.iter().any(|prior| same(&sig, prior)), "{}", t["name"]);
            seen.push(sig);
        }
        for t in catalog::snapshot() {
            let s = catalog::key(&t).unwrap();
            assert!(!seen.iter().any(|prior| same(&s, prior)), "{}", t["name"]);
            seen.push(s);
        }
        assert_eq!(seen.len(), 739);
        let mut pack: Vec<Vec<u8>> = vec![];
        for &(k, b) in PACK {
            if !k.starts_with("SaveGames/Themes/") {
                continue;
            }
            let sig = signature(&parse_json(b)?);
            assert!(!pack.iter().any(|prior| same(&sig, prior)), "{k}");
            pack.push(sig);
        }
        assert_eq!(pack.len(), 161);
        Ok(())
    }
    #[test]
    fn library_keeps_files_and_shows_active_copy() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("aim-dupes-{}", stamp()));
        fs::create_dir_all(&dir)?;
        let t: V = serde_json::from_slice(include_bytes!("../clover-alternate.json"))?;
        let mut v = t.clone();
        v["themeName"] = json!("Copy");
        let mut library = Library::default();
        let orig = import_data(&dir, t)?;
        assert_eq!(import_data(&dir, v.clone())?, orig);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::write(dir.join("Copy.json"), serde_json::to_vec(&v)?)?;
        let list = library.load(&dir, "Copy");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["name"], "Copy");
        assert_eq!(fs::read_dir(&dir)?.count(), 2);
        v["enemyBodyColor"] = json!({"x":0.1,"y":0.91,"z":0.07});
        fs::write(dir.join("Copy.json"), serde_json::to_vec(&v)?)?;
        assert_eq!(library.load(&dir, "Copy").len(), 2);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
