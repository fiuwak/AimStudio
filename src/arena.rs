// Local perspective preview. Materials are procedural approximations, not game resources.
use super::*;
use tiny_skia::{Pixmap, PremultipliedColorU8 as Pixel};
type Rgb = [f32; 3];
fn num(t: &V, k: &str, d: f32) -> f32 {
    t[k].as_f64()
        .filter(|x| x.is_finite())
        .map(|x| x.clamp(-1000., 1000.) as f32)
        .unwrap_or(d)
}
fn color(v: &V, d: f32) -> Rgb {
    ["x", "y", "z"].map(|k| 255. * num(v, k, d).clamp(0., 1.).powf(1. / 2.2))
}
#[derive(Debug, Clone, Copy)]
enum Pattern {
    Solid,
    Grid(f32, bool),
    Check,
    Brick(f32),
    Wood(bool),
    Tiles(bool),
    Marble,
    Steel,
    Rock,
    Grass,
    Plaster,
}
fn pattern(name: &str) -> (Pattern, &'static str) {
    use Pattern::*;
    if name.contains("GRID") {
        let n = name
            .split_whitespace()
            .last()
            .unwrap_or("")
            .split('-')
            .next()
            .unwrap()
            .parse::<f32>()
            .unwrap_or(16.)
            .clamp(4., 64.);
        (Grid(n, name.contains("INVERTED")), "Сетка")
    } else if name.contains("CHECKER") {
        (Check, "Шахматная клетка")
    } else if name.contains("BRICK") {
        (
            Brick(if name.contains("BEVELED") { 1.45 } else { 1. }),
            "Кирпич",
        )
    } else if name.contains("WOOD") {
        (
            Wood(name.contains("GREY") || name.contains("WALNUT")),
            "Дерево",
        )
    } else if name.contains("MARBLE") && name.contains("TILES") {
        (Tiles(true), "Мраморная плитка")
    } else if name.contains("TILES") || name.contains("PANELS") {
        (Tiles(false), "Плитка")
    } else if name.contains("MARBLE") {
        (Marble, "Мрамор")
    } else if name.contains("METAL") || name.contains("SCIFI") {
        (Steel, "Металл")
    } else if name.contains("ROCK") || name.contains("STONE") || name.contains("GRAVEL") {
        (Rock, "Камень")
    } else if name.contains("GRASS") {
        (Grass, "Трава")
    } else if name == "PURE COLOR" || name.is_empty() {
        (Solid, "Сплошной цвет")
    } else if name.contains("CONCRETE") {
        (Plaster, "Бетон")
    } else {
        (Plaster, "Штукатурка")
    }
}
pub fn label(t: &V, k: &str) -> &'static str {
    pattern(t[k].as_str().unwrap_or("")).1
}
pub fn materials(t: &V) -> String {
    let a = label(t, "wallMaterial");
    let b = label(t, "floorMaterial");
    if a == b {
        a.into()
    } else {
        format!("{a} / {}", b.to_lowercase())
    }
}
pub fn from_profile(p: &V) -> V {
    let mut value = json!({});
    for (dest, group, k) in [
        ("wallMaterial", "String", "WallMaterial"),
        ("floorMaterial", "String", "FloorMaterial"),
        ("wallTint", "Vector", "WallColor"),
        ("floorTint", "Vector", "FloorColor"),
        ("enemyBodyColor", "Vector", "EnemyBodyColor"),
        ("enemyGlowUpBody", "Float", "EnemyGlowUpBody"),
        ("enemyColorFullBright", "Float", "EnemyFullBright"),
        ("wallTextureScale", "Float", "WallTextureScale"),
        ("floorTextureScale", "Float", "FloorTextureScale"),
        ("wallFullBright", "Float", "WallFullBright"),
        ("floorFullBright", "Float", "FloorFullBright"),
        ("enemyOutlineWidth", "Float", "EnemyOutlineWidth"),
        ("enemyOutlineColor", "Vector", "EnemyOutlineColor"),
    ] {
        value[dest] = p[format!("{}Settings", group.to_lowercase())]
            [format!("E{group}SettingId::{k}")]
        .clone()
    }
    value
}
struct Surface {
    pat: Pattern,
    base: Rgb,
    scale: f32,
    full: f32,
    shine: f32,
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x882b0d31);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    ((h ^ (h >> 15)) & 65535) as f32 / 65535. - 0.5
}
fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let smooth = |v: f32| v * v * (3. - 2. * v);
    let a = smooth(x - i as f32);
    let b = smooth(y - j as f32);
    let row = |k| hash(i, k) * (1. - a) + hash(i + 1, k) * a;
    row(j) * (1. - b) + row(j + 1) * b
}
fn edge(u: f32) -> f32 {
    (u - u.floor() - 0.5).abs().mul_add(-1., 0.5)
}
fn marble(u: f32, v: f32) -> f32 {
    let n = noise(u * 2., v * 2.) + 0.33 * noise(u * 6., v * 6.) + 0.10 * noise(u * 20., v * 20.);
    let vein = edge(u * 0.52 - v * 0.76 + n * 0.65);
    0.96 + 0.125 * n - 0.09 * (1. - vein * 10.).max(0.) - 0.075 * (1. - vein * 55.).max(0.)
}
impl Surface {
    fn new(t: &V, area: &str) -> Self {
        let field = |k: &str| format!("{area}{k}");
        let name = t[field("Material")].as_str().unwrap_or("PURE COLOR");
        let mut base = color(&t[field("Tint")], 0.14);
        if name == "BRICK CLAY NEW" || name == "BRICK CLAY BEVELED" {
            base[1] *= 0.76;
            base[2] *= 0.63;
        }
        if name.contains("DARK") || name.starts_with("BLACK") {
            base = base.map(|v| v * 0.44)
        }
        if name.contains("GRASS") {
            base[0] *= 0.55;
            base[2] *= 0.32
        }
        Self {
            base,
            pat: pattern(name).0,
            scale: num(t, &field("TextureScale"), 1.).clamp(0.1, 10.),
            full: num(t, &field("FullBright"), 0.66).clamp(0., 1.),
            shine: (1. - num(t, &field("Roughness"), 0.7)).clamp(0., 1.),
        }
    }
    fn sample(&self, x: f32, y: f32, light: f32, glint: f32, grain: f32, foot: f32) -> Rgb {
        use Pattern::*;
        let u = x / self.scale;
        let v = y / self.scale;
        let aa = foot / self.scale;
        let seam = |d: f32, w: f32| ((w - d) / aa + 0.5).clamp(0., 1.);
        let mut extra = 0.;
        let value = match self.pat {
            Solid => 1.,
            Grid(n, inv) => {
                let f = n / 16.;
                let d = edge(u * f).min(edge(v * f)) / f;
                let line = seam(d, 0.023 / f.sqrt());
                let major = seam(
                    edge(u * f * 0.25).min(edge(v * f * 0.25)) * 4. / f,
                    0.041 / f.sqrt(),
                );
                if inv {
                    extra = 115. * line + 33. * major;
                    0.6
                } else {
                    extra = 6. * line;
                    0.98 - 0.37 * line - 0.19 * major
                }
            }
            Check => {
                if ((u.floor() as i32) ^ (v.floor() as i32)) & 1 == 1 {
                    0.42
                } else {
                    1.
                }
            }
            Brick(size) => {
                let b = v * 2.15 / size;
                let a = u / size + ((b.floor() as i32) & 1) as f32 * 0.5;
                let d = edge(a).min(edge(b) / 2.15) * size;
                let line = seam(d, 0.021);
                extra = 14. * line;
                0.84 + 0.13 * hash(a.floor() as i32, b.floor() as i32) - 0.37 * line
                    + 0.085 * grain
                    + 0.07 * noise(u * 8., v * 8.)
                    + 0.08 * seam(d, 0.052)
            }
            Wood(dark) => {
                let b = v * 1.8;
                let row = b.floor() as i32;
                let a = u / 4. + hash(7, row);
                let d = edge(b).min(edge(a) * 6.) / 1.8;
                (if dark { 0.58 } else { 0.9 })
                    + 0.1 * hash(row, a.floor() as i32)
                    + 0.13 * noise(u * 1.8, b * 13. + noise(u, b))
                    + 0.035 * grain
                    - 0.27 * seam(d, 0.014)
            }
            Tiles(m) => {
                let a = u * 0.71;
                let b = v * 0.71;
                let d = edge(a).min(edge(b)) / 0.71;
                let body = if m {
                    marble(u, v)
                } else {
                    0.91 + 0.05 * noise(u * 3., v * 3.) + 0.045 * grain
                };
                body + hash(a.floor() as i32, b.floor() as i32) * 0.07 - 0.31 * seam(d, 0.017)
                    + 0.06 * seam(d, 0.044)
            }
            Marble => marble(u, v),
            Steel => {
                0.78 + 0.05 * noise(u, v * 80.) - 0.24 * seam(edge(u / 2.).min(edge(v)), 0.016)
                    + 0.10 * (v * 7.).sin()
            }
            Rock => {
                0.66 + 0.25 * noise(u * 3., v * 3.) + 0.17 * noise(u * 10., v * 10.) + grain * 0.14
            }
            Grass => 0.79 + 0.25 * noise(u * 32., v * 8.) + 0.18 * grain,
            Plaster => {
                0.92 + 0.072 * noise(u * 2., v * 2.)
                    + 0.045 * noise(u * 12., v * 12.)
                    + 0.055 * grain
            }
        };
        let factor = value * (1. + (light - 1.) * (1. - self.full * 0.72));
        self.base
            .map(|c| c * factor + extra + glint * self.shine * (1. - self.full) * 22.)
    }
}
fn pixel(rgb: Rgb) -> Pixel {
    let [r, g, b] = rgb.map(|c| c.round().clamp(0., 255.) as u8);
    Pixel::from_rgba(r, g, b, 255).unwrap()
}
pub fn scene(t: &V, w: u32, h: u32, aim: bool) -> Pixmap {
    let wall = Surface::new(t, "wall");
    let floor = Surface::new(t, "floor");
    let mut pic = Pixmap::new(w, h).unwrap();
    let width = w as f32;
    let height = h as f32;
    let aspect = width / height;
    let half = aspect * 0.38;
    let horizon = 0.45;
    let bottom = 0.765;
    let center = (bottom - horizon) * 6.25;
    for (i, p) in pic.pixels_mut().iter_mut().enumerate() {
        let x = (((i as u32 % w) as f32 + 0.5) / width - 0.5) * aspect;
        let y = ((i as u32 / w) as f32 + 0.5) / height;
        let side = x.abs() / half;
        let down = (y - horizon) / (bottom - horizon);
        let depth = 1. / side.max(down).max(1.);
        let fy = (y - horizon) * depth * 6.25;
        let grain = hash((i as u32 % w) as i32, (i as u32 / w) as i32);
        let (mat, u, v, fac) = if down > 1. && down > side {
            (
                &floor,
                x * 6.25 * depth,
                18. * (1. - depth),
                0.92 + 0.1 * (1. - depth),
            )
        } else if side > 1. {
            (
                &wall,
                x.signum() * (6.25 * half + 18. * (1. - depth)),
                fy,
                if x < 0. { 0.77 } else { 0.84 },
            )
        } else {
            (&wall, x * 6.25, fy, 1.)
        };
        let joint = (side.max(down) - 1.).abs();
        let shade = 1. - 0.19 / (1. + joint * 33.);
        let light = (1.03 - 0.1 * side * side - 0.14 * (y - horizon).abs()) * fac * shade;
        let spec = (1. - (x + 0.32).abs() * 1.25).max(0.) * (1. - y * 0.42);
        *p = pixel(mat.sample(
            u + 24.,
            v - center + 16.,
            light,
            spec,
            grain,
            6.25 / height / depth,
        ));
    }
    let base = color(&t["enemyBodyColor"], 1.);
    let glow = num(t, "enemyGlowUpBody", 1.).clamp(1., 1000.).ln().sqrt() / 2.63;
    let edge_rgb = color(&t["enemyOutlineColor"], 0.);
    let border = num(t, "enemyOutlineWidth", 0.).clamp(0., 10.) * height / 560.;
    let edge_glow = num(t, "enemyOutlineGlow", 1.).clamp(1., 1000.).ln() * 0.10;
    let full = num(t, "enemyColorFullBright", 0.7).clamp(0., 1.);
    let metal = num(t, "enemyColorMetallic", 0.).clamp(0., 1.);
    let rough = num(t, "enemyColorRoughness", 0.6).clamp(0., 1.);
    for (u, v, size) in [
        (0.235, 0.395, 0.049),
        (0.395, 0.603, 0.062),
        (0.652, 0.278, 0.043),
        (0.768, 0.554, 0.055),
        (0.5, if aim { 0.5 } else { 0.365 }, 0.052),
    ] {
        let r = height * size;
        let cx = u * width;
        let cy = v * height;
        let range =
            r * (1.15 + glow * 4. + if border > 0. { edge_glow * 3. } else { 0. }) + border + 1.;
        for y in (cy - range).max(0.) as u32..((cy + range).ceil() as u32).min(h) {
            for x in (cx - range).max(0.) as u32..((cx + range).ceil() as u32).min(w) {
                let a = (x as f32 + 0.5 - cx) / r;
                let b = (y as f32 + 0.5 - cy) / r;
                let d = (a * a + b * b).sqrt();
                let z = (1. - d * d).max(0.).sqrt();
                let diffuse = (-a * 0.42 - b * 0.59 + z * 0.69).clamp(0., 1.);
                let shine = (-a * 0.24 - b * 0.32 + z * 0.916)
                    .clamp(0., 1.)
                    .powf(10. + 60. * (1. - rough));
                let f = 1. + (1. - full) * (diffuse * 0.57 - 0.4);
                let idx = (y * w + x) as usize;
                let prev = pic.pixels()[idx];
                let rgb = [prev.red(), prev.green(), prev.blue()];
                let inside = ((1. - d) * r + 0.5).clamp(0., 1.);
                let rim = ((1. - d) * r + border + 0.5).clamp(0., 1.);
                let halo = |v: f32| v * 0.9 * (-(d - 1.).max(0.) * 2.5 / (v + 0.05)).exp();
                let light = halo(glow);
                let outline = if border > 0. { halo(edge_glow) } else { 0. };
                let result = [0, 1, 2].map(|c| {
                    let start = rgb[c] as f32;
                    let lit =
                        start + (255. - start) * (light * base[c] + outline * edge_rgb[c]) / 255.;
                    let back = if border > 0. {
                        lit + (edge_rgb[c] - lit) * rim
                    } else {
                        lit
                    };
                    let ball =
                        base[c] * (f + glow * 0.42) + shine * (1. - full) * (50. + metal * 95.);
                    back + (ball - back) * inside
                });
                pic.pixels_mut()[idx] = pixel(result);
            }
        }
    }
    pic
}
