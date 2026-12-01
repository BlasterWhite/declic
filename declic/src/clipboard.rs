//! Lecture du presse-papier à l'ouverture du menu (F2, F3).
//!
//! On passe par `wl-paste` (wl-clipboard), qui marche sous GNOME : `wl-clipboard-rs` exige le
//! protocole data-control que Mutter ne fournit pas, et le presse-papier GDK demande que la
//! fenêtre ait déjà le focus.
use std::ffi::OsStr;
use std::io::Cursor;

use gtk4::gio;

use crate::claude::Image;

/// Côté le plus long envoyé à Claude (au-delà, l'API réduit l'image de toute façon).
pub const MAX_SIDE: u32 = 1568;

/// Taille maximale de la miniature (en pixels de l'image ; affichée à cette taille).
const THUMB: (u32, u32) = (120, 72);

pub enum Context {
    Image { image: Image, width: u32, height: u32, thumbnail: Vec<u8> },
    Text(String),
    Empty,
}

async fn wl_paste(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut argv: Vec<&OsStr> = vec![OsStr::new("wl-paste")];
    argv.extend(args.iter().map(OsStr::new));
    let proc = gio::Subprocess::newv(
        &argv,
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map_err(|e| format!("wl-paste introuvable (paquet wl-clipboard) : {e}"))?;
    let (out, _) = proc.communicate_future(None).await.map_err(|e| e.to_string())?;
    if !proc.is_successful() {
        return Err("presse-papier vide".into());
    }
    Ok(out.map(|b| b.to_vec()).unwrap_or_default())
}

pub async fn read() -> Result<Context, String> {
    let types = match wl_paste(&["--list-types"]).await {
        Ok(t) => String::from_utf8_lossy(&t).into_owned(),
        Err(e) if e.contains("introuvable") => return Err(e),
        Err(_) => return Ok(Context::Empty),
    };
    let types: Vec<&str> = types.lines().map(str::trim).collect();

    for mime in ["image/png", "image/jpeg"] {
        if types.contains(&mime) {
            let bytes = wl_paste(&["--type", mime]).await?;
            let mime: &'static str = if mime == "image/png" { "image/png" } else { "image/jpeg" };
            return gio::spawn_blocking(move || prepare_image(bytes, mime))
                .await
                .map_err(|_| "traitement de l'image interrompu".to_string())?;
        }
    }
    for mime in ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"] {
        if types.contains(&mime) {
            let bytes = wl_paste(&["--type", mime, "--no-newline"]).await?;
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if !text.trim().is_empty() {
                return Ok(Context::Text(text));
            }
        }
    }
    Ok(Context::Empty)
}

/// Image d'origine quelconque (fichier glissé, image collée) : PNG et JPEG passent tels
/// quels s'ils sont assez petits, les autres formats sont convertis en PNG.
pub fn prepare_any(bytes: Vec<u8>) -> Result<Context, String> {
    match image::guess_format(&bytes) {
        Ok(image::ImageFormat::Png) => prepare_image(bytes, "image/png"),
        Ok(image::ImageFormat::Jpeg) => prepare_image(bytes, "image/jpeg"),
        Ok(_) => {
            let img = image::load_from_memory(&bytes).map_err(|e| format!("image illisible : {e}"))?;
            let mut png = Cursor::new(Vec::new());
            img.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            prepare_image(png.into_inner(), "image/png")
        }
        Err(_) => Err("ce n'est pas une image".into()),
    }
}

/// Empreinte d'une image, pour ne pas joindre deux fois la même.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Réduit l'image à `MAX_SIDE` px sur le plus grand côté ; une image assez petite est
/// envoyée telle quelle (pas de ré-encodage).
pub fn prepare_image(bytes: Vec<u8>, media_type: &'static str) -> Result<Context, String> {
    let img = image::load_from_memory(&bytes).map_err(|e| format!("image illisible : {e}"))?;
    let (w, h) = (img.width(), img.height());
    let mut thumbnail = Cursor::new(Vec::new());
    img.thumbnail(THUMB.0, THUMB.1)
        .write_to(&mut thumbnail, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let thumbnail = thumbnail.into_inner();
    if w.max(h) <= MAX_SIDE {
        return Ok(Context::Image { image: Image { bytes, media_type }, width: w, height: h, thumbnail });
    }
    let scale = MAX_SIDE as f64 / w.max(h) as f64;
    let (nw, nh) = (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1));
    let small = img.resize_exact(nw, nh, image::imageops::FilterType::Triangle);
    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(Context::Image {
        image: Image { bytes: out.into_inner(), media_type: "image/png" },
        width: nw,
        height: nh,
        thumbnail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::new(w, h);
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn small_image_untouched() {
        let bytes = png(800, 600);
        let Context::Image { image, width, height, .. } = prepare_image(bytes.clone(), "image/png").unwrap() else {
            panic!()
        };
        assert_eq!((width, height), (800, 600));
        assert_eq!(image.bytes, bytes);
    }

    #[test]
    fn large_image_reduced() {
        let Context::Image { image, width, height, .. } = prepare_image(png(3840, 2160), "image/png").unwrap() else {
            panic!()
        };
        assert_eq!((width, height), (1568, 882));
        assert_eq!(image.media_type, "image/png");
        assert_eq!(image::load_from_memory(&image.bytes).unwrap().width(), 1568);
    }

    #[test]
    fn garbage_rejected() {
        assert!(prepare_image(vec![1, 2, 3], "image/png").is_err());
        assert!(prepare_any(b"pas une image".to_vec()).is_err());
    }

    #[test]
    fn other_formats_become_png() {
        let mut bmp = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image::RgbImage::new(40, 30))
            .write_to(&mut bmp, image::ImageFormat::Bmp)
            .unwrap();
        let Context::Image { image, width, .. } = prepare_any(bmp.into_inner()).unwrap() else { panic!() };
        assert_eq!((image.media_type, width), ("image/png", 40));
        assert_eq!(image::guess_format(&image.bytes).unwrap(), image::ImageFormat::Png);
        let png = png(10, 10);
        assert_eq!(fingerprint(&png), fingerprint(&png.clone()));
    }
}
