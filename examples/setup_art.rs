use resvg::{tiny_skia, usvg};
fn main() {
    let tree = usvg::Tree::from_str(include_str!("../setup-art.svg"), &Default::default()).unwrap();
    let mut img = tiny_skia::Pixmap::new(164, 314).unwrap();
    resvg::render(&tree, Default::default(), &mut img.as_mut());
    let len = 164u32 * 314 * 3;
    let mut bmp = b"BM".to_vec();
    for val in [
        54 + len,
        0,
        54,
        40,
        164,
        314,
        0x180001,
        0,
        len,
        2835,
        2835,
        0,
        0,
    ] {
        bmp.extend(val.to_le_bytes());
    }
    for row in img.pixels().chunks_exact(164).rev() {
        for p in row {
            bmp.extend([p.blue(), p.green(), p.red()])
        }
    }
    std::fs::write("setup-art.bmp", bmp).unwrap()
}
