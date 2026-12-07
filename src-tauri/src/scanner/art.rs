use lofty::picture::{Picture, PictureType};
use lofty::tag::Tag;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

const THUMB_SIZE: u32 = 300;

/// Pick the front cover (or the first picture) from a tag.
/// Delete every cached thumbnail. A missing directory is fine (nothing was ever cached).
pub fn clear_cache(art_dir: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(art_dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn pick_picture(tag: &Tag) -> Option<&Picture> {
    tag.pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())
}

/// Extract embedded art, resize to a thumbnail, and save it into `art_dir`.
/// Files are named by a hash of the source bytes, so tracks sharing a cover share one file.
/// Returns the absolute thumbnail path, or `None` if there is no usable art.
pub fn cache_cover(tag: &Tag, art_dir: &Path) -> Option<String> {
    let pic = pick_picture(tag)?;
    cache_bytes(pic.data(), art_dir)
}

fn cache_bytes(bytes: &[u8], art_dir: &Path) -> Option<String> {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let out = art_dir.join(format!("{:016x}.jpg", hasher.finish()));

    if !out.exists() {
        let img = image::load_from_memory(bytes).ok()?;
        let thumb = img.thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgb8();
        fs::create_dir_all(art_dir).ok()?;
        thumb.save(&out).ok()?;
    }
    Some(out.to_string_lossy().into_owned())
}

/// Preferred cover file names (without extension), best first.
const COVER_NAMES: &[&str] = &[
    "cover", "folder", "front", "album", "albumart", "albumartsmall", "artwork", "art", "thumb", "thumbnail",
    "poster", "default",
];
const COVER_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp"];
const COVER_MAX_BYTES: u64 = 40 * 1024 * 1024;

/// Look for a cover image (cover.jpg, folder.png, front.jpg, ...) in the track's folder, matching
/// names case-insensitively, and cache it as a thumbnail. Used when a track has no embedded art.
pub fn folder_cover(track_path: &Path, art_dir: &Path) -> Option<String> {
    let dir = track_path.parent()?;
    let mut best: Option<(usize, std::path::PathBuf)> = None;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let (Some(stem), Some(ext)) = (
            p.file_stem().and_then(|s| s.to_str()).map(str::to_lowercase),
            p.extension().and_then(|s| s.to_str()).map(str::to_lowercase),
        ) else {
            continue;
        };
        if !COVER_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let Some(rank) = COVER_NAMES.iter().position(|n| *n == stem) else {
            continue;
        };
        if best.as_ref().map_or(true, |(r, _)| rank < *r) {
            best = Some((rank, p));
        }
    }
    let (_, path) = best?;
    if fs::metadata(&path).ok()?.len() > COVER_MAX_BYTES {
        return None;
    }
    cache_bytes(&fs::read(&path).ok()?, art_dir)
}

/// Longest edge of an uploaded artist picture; plenty for a banner, small enough to load fast.
const ARTIST_IMAGE_MAX: u32 = 1600;
/// Refuse absurdly large source files before decoding them.
const ARTIST_IMAGE_MAX_BYTES: u64 = 40 * 1024 * 1024;

/// Decode a user-picked image (jpeg/png/webp), downscale it, and save it into `dest_dir` as a
/// JPEG named by a hash of the result, so re-uploading a different image yields a new path
/// (no stale webview cache). Returns the absolute path.
pub fn import_artist_image(src: &Path, dest_dir: &Path) -> Result<String, String> {
    let meta = fs::metadata(src).map_err(|e| format!("Couldn't read that file: {e}"))?;
    if !meta.is_file() {
        return Err("That isn't a file.".into());
    }
    if meta.len() > ARTIST_IMAGE_MAX_BYTES {
        return Err("That image is too large (limit 40 MB).".into());
    }
    let img = image::open(src).map_err(|_| "That file isn't a supported image (use JPG, PNG or WebP).".to_string())?;
    save_artist_image(img, dest_dir)
}

/// Like `import_artist_image`, for an image already in memory (a download).
pub fn import_artist_image_bytes(bytes: &[u8], dest_dir: &Path) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|_| "The downloaded picture couldn't be decoded.".to_string())?;
    save_artist_image(img, dest_dir)
}

fn save_artist_image(img: image::DynamicImage, dest_dir: &Path) -> Result<String, String> {
    let rgb = img.thumbnail(ARTIST_IMAGE_MAX, ARTIST_IMAGE_MAX).to_rgb8();

    let mut hasher = DefaultHasher::new();
    rgb.as_raw().hash(&mut hasher);
    let out = dest_dir.join(format!("{:016x}.jpg", hasher.finish()));
    if !out.exists() {
        fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        rgb.save(&out).map_err(|e| format!("Couldn't save the image: {e}"))?;
    }
    Ok(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_and_downscales_artist_image_and_rejects_non_images() {
        let base = std::env::temp_dir().join(format!("callatune_art_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let src = base.join("big.png");
        image::RgbImage::from_pixel(3200, 1000, image::Rgb([200, 30, 30])).save(&src).unwrap();
        let out = import_artist_image(&src, &base.join("out")).unwrap();
        let img = image::open(&out).unwrap();
        assert_eq!((img.width(), img.height()), (1600, 500));

        let bad = base.join("notes.png");
        fs::write(&bad, b"not an image").unwrap();
        assert!(import_artist_image(&bad, &base.join("out")).is_err());
        assert!(import_artist_image(&base.join("missing.png"), &base.join("out")).is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
