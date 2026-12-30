// Draws the program icon from the same mark, then embeds icon + manifest + version.
use std::{env, fs, path::Path};

#[path = "src/glyph.rs"]
mod glyph;

fn picture(size: i32) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [40u32, size as u32, size as u32 * 2] {
        out.extend(v.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    let mark = (size * 11 / 16).max(12);
    let off = (size - mark) / 2;
    let radius = size as f32 * 0.22;
    for y in (0..size).rev() {
        for x in 0..size {
            // rounded square
            let half = size as f32 / 2.0;
            let dx = ((x as f32 + 0.5 - half).abs() - (half - radius)).max(0.0);
            let dy = ((y as f32 + 0.5 - half).abs() - (half - radius)).max(0.0);
            let a = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let g = if x >= off && x < off + mark && y >= off && y < off + mark {
                glyph::glyph_pixel(x - off, y - off, mark)
            } else {
                0.0
            };
            let mix = |c: f32| (c + (255.0 - c) * g) as u8;
            out.extend([mix(196.0), mix(74.0), mix(98.0), (a * 255.0) as u8]);
        }
    }
    out.extend(vec![0u8; (((size + 31) / 32 * 4) * size) as usize]);
    out
}

fn main() {
    let dir = env::var("OUT_DIR").unwrap();
    let sizes = [16, 20, 24, 32, 48, 64, 128, 256];
    let pics: Vec<_> = sizes.iter().map(|&s| picture(s)).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len();
    for (s, p) in sizes.iter().zip(&pics) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    pics.iter().for_each(|p| ico.extend(p));
    fs::write(Path::new(&dir).join("app.ico"), ico).unwrap();
    fs::copy("app.manifest", Path::new(&dir).join("app.manifest")).unwrap();

    let v = env!("CARGO_PKG_VERSION");
    let vc = v.replace('.', ",");
    let rc = format!(
        r#"1 ICON "app.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION {vc},0
PRODUCTVERSION {vc},0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "ScreenHop"
   VALUE "ProductName", "ScreenHop"
   VALUE "FileVersion", "{v}"
   VALUE "ProductVersion", "{v}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    let path = Path::new(&dir).join("app.rc");
    fs::write(&path, rc).unwrap();
    embed_resource::compile(&path, embed_resource::NONE).manifest_required().unwrap();
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=src/glyph.rs");
    println!("cargo:rerun-if-changed=build.rs");
}
