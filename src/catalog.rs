use super::*;
use resvg::tiny_skia::Pixmap;
use std::io::{Cursor, Read};
use std::time::Duration;
#[path = "covers.rs"]
mod covers;
const API: &str = "https://yanori.gg/api/themes-supabase?limit=120";
const BASE: &str = "https://wafaeokgpcfahnnaydme.supabase.co/storage/v1/object/public/";
pub fn get(url: &str) -> Result<Vec<u8>> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(16))
        .redirects(0)
        .build();
    let resp = agent.get(url).call()?;
    ensure!(resp.status() == 200, "HTTP {}", resp.status());
    let mut bytes = Vec::new();
    resp.into_reader().take(1048577).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 1048576, "Файл слишком большой");
    Ok(bytes)
}
fn allowed(url: &str) -> bool {
    url.strip_prefix(BASE).is_some_and(|s| {
        s.starts_with("themes/")
            && s.ends_with(".json")
            && !s.contains("..")
            && !s.contains(['?', '#', '\\'])
    })
}
fn baseline() -> &'static Vec<V> {
    static TABLE: std::sync::OnceLock<Vec<V>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../catalog.json")).unwrap())
}
fn known(t: &V) -> Option<usize> {
    baseline()
        .iter()
        .position(|v| t["id"] == v["id"] && t["download"] == v["download"])
}
pub fn key(t: &V) -> Option<Vec<u8>> {
    if let Some(i) = known(t) {
        return Some(distinct::indexed(distinct::MAIN + i).to_vec());
    }
    if validate(&t["data"]).is_ok() {
        return Some(distinct::signature(&t["data"]));
    }
    None
}
fn filter(items: Vec<V>, online: bool) -> Result<Vec<V>> {
    let mut list = Vec::new();
    let mut seen: Vec<Vec<u8>> = vec![];
    let mut ids = std::collections::BTreeSet::new();
    let mut urls = std::collections::BTreeSet::new();
    for t in items.into_iter().take(250) {
        let (Some(id), Some(name), Some(url)) =
            (t["id"].as_u64(), t["name"].as_str(), t["download"].as_str())
        else {
            continue;
        };
        if !allowed(url) || name.is_empty() || !ids.insert(id) || !urls.insert(url.to_owned()) {
            continue;
        }
        let mut row =
            json!({"id":id,"name":name,"download":url,"slug":t["slug"],"thumbnail":t["thumbnail"]});
        if known(&row).is_none() {
            let data = if online {
                let Ok(d) = get(url).and_then(|b| parse_json(&b)) else {
                    continue;
                };
                d
            } else {
                t["data"].clone()
            };
            if validate(&data).is_err() {
                continue;
            }
            row["data"] = data;
        }
        let Some(sig) = key(&row) else { continue };
        if distinct::in_main(&sig) || seen.iter().any(|a| distinct::same(a, &sig)) {
            continue;
        }
        seen.push(sig);
        list.push(row);
    }
    ensure!(!list.is_empty(), "Не удалось распознать список Yanori");
    Ok(list)
}
pub fn snapshot() -> Vec<V> {
    filter(baseline().clone(), false).unwrap()
}
pub fn cached(home: &Path) -> Vec<V> {
    read(&home.join("catalog.json"))
        .and_then(|v| filter(serde_json::from_value(v)?, false))
        .unwrap_or_else(|_| snapshot())
}
pub fn refresh(home: &Path) -> Result<Vec<V>> {
    let mut v: V = serde_json::from_slice(&get(API)?)?;
    let list = filter(serde_json::from_value(v["items"].take())?, true)?;
    let tmp = home.join("catalog.tmp");
    fs::write(&tmp, serde_json::to_vec(&list)?)?;
    fs::rename(tmp, home.join("catalog.json"))?;
    Ok(list)
}
pub fn download(t: &V, dir: &Path) -> Result<String> {
    let url = t["download"].as_str().context("Нет адреса")?;
    ensure!(allowed(url), "Некорректная ссылка Yanori");
    let data = get(url)?;
    let tmp = dir.join(format!("{}.part", stamp()));
    fs::write(&tmp, data)?;
    let result = import(dir, &tmp);
    let _ = fs::remove_file(tmp);
    result
}
pub fn decode(bytes: &[u8]) -> Result<Pixmap> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes))?;
    let (w, h) = decoder.dimensions();
    ensure!(w <= 1024 && h <= 1024, "Недопустимый размер");
    let ch = if decoder.has_alpha() { 4 } else { 3 };
    let mut raw = vec![0; decoder.output_buffer_size().context("Размер")?];
    decoder.read_image(&mut raw)?;
    let mut img = Pixmap::new(w, h).context("Миниатюра")?;
    for (p, s) in img.data_mut().chunks_exact_mut(4).zip(raw.chunks_exact(ch)) {
        p[..3].copy_from_slice(&s[..3]);
        p[3] = 255;
    }
    Ok(img)
}
pub fn cover(id: u64) -> Option<Pixmap> {
    decode(covers::cover(id)?).ok()
}
pub fn fresh_cover(t: &V) -> Option<Pixmap> {
    let url = t["thumbnail"].as_str()?;
    if !url
        .strip_prefix(BASE)?
        .starts_with("published-previews/v1/theme/")
        || !url.ends_with(".webp")
    {
        return None;
    }
    decode(&get(url).ok()?).ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_all() {
        let a = snapshot();
        assert_eq!(a.len(), 97);
        let mut twice = baseline().clone();
        twice.extend(baseline().clone());
        assert_eq!(filter(twice, false).unwrap(), a);
        for t in a {
            assert!(cover(t["id"].as_u64().unwrap()).is_some())
        }
        assert!(!allowed("https://example.com/a.json"));
    }
    #[test]
    #[ignore]
    fn live() -> Result<()> {
        let path = std::env::temp_dir().join(stamp());
        fs::create_dir_all(&path)?;
        let items = refresh(&path)?;
        assert_eq!(items, cached(&path));
        let item = items.iter().find(|t| t["id"] == 31).unwrap();
        let name = download(item, &path)?;
        assert_eq!(name, "clover-alternate");
        assert!(fresh_cover(item).is_some());
        fs::remove_dir_all(path)?;
        Ok(())
    }
}
