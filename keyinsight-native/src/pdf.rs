//! PDF → bounded grayscale TIFF → external Audiveris → playable MusicXML.
use hayro::{hayro_syntax::Pdf, RenderCache, RenderSettings};
use keyinsight_core::score::{ImportedPiece, MusicXmlEncoder, MusicXmlImporter};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use tiff::encoder::{colortype::Gray8, Compression, TiffEncoder};

#[cfg(test)]
mod tests;

pub fn audiveris() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if cfg!(target_os = "macos") {
        for root in [
            Some(PathBuf::from("/")),
            std::env::var_os("HOME").map(PathBuf::from),
        ]
        .into_iter()
        .flatten()
        {
            candidates.push(root.join("Applications/Audiveris.app/Contents/MacOS/Audiveris"));
        }
    }
    if let Some(root) = std::env::var_os("ProgramFiles") {
        candidates.push(PathBuf::from(root).join("Audiveris/Audiveris.exe"));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths).filter(|p| p.is_absolute()) {
            for name in ["Audiveris", "audiveris"] {
                candidates.push(dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)));
            }
        }
    }
    candidates.into_iter().find(|path| {
        let Ok(meta) = path.metadata() else {
            return false;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o111 == 0 {
                return false;
            }
        }
        meta.is_file()
    })
}

fn rasterize(pdf: &Path, tiff: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let document = Pdf::new(fs::read(pdf)?).map_err(|_| "Unreadable PDF")?;
    if document.pages().is_empty() {
        return Err("PDF contains no pages".into());
    }
    let cache = RenderCache::new();
    let mut output = TiffEncoder::new(File::create(tiff)?)?.with_compression(Compression::Lzw);
    for page in document.pages().iter() {
        let (w, h) = page.render_dimensions();
        let (w, h) = (f64::from(w), f64::from(h));
        // Stay below Audiveris's 20 MP sheet limit even for screen exports.
        let scale = (300.0_f64 / 72.0).min((16_000_000.0 / (w * h)).sqrt());
        let (width, height) = ((w * scale).floor() as u32, (h * scale).floor() as u32);
        if width == 0 || height == 0 || width.max(height) > u16::MAX as u32 {
            return Err("Invalid PDF page dimensions".into());
        }
        let settings = RenderSettings {
            x_scale: scale as f32,
            y_scale: scale as f32,
            width: Some(width as u16),
            height: Some(height as u16),
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        };
        let pixels = hayro::render(page, &cache, &Default::default(), &settings);
        let gray: Vec<u8> = pixels
            .data()
            .iter()
            .map(|p| {
                ((77 * u32::from(p.r) + 150 * u32::from(p.g) + 29 * u32::from(p.b)) >> 8) as u8
            })
            .collect();
        output.write_image::<Gray8>(width, height, &gray)?;
    }
    Ok(())
}

fn find_output(dir: &Path, extension: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        })
}

fn keep_log(dir: &Path, output: &str) -> Option<PathBuf> {
    let logs = if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/KeyInSight")
    } else {
        super::app_data_dir()?.join("Logs")
    };
    fs::create_dir_all(&logs).ok()?;
    let mut file = tempfile::Builder::new()
        .prefix("Audiveris-")
        .suffix(".log")
        .tempfile_in(logs)
        .ok()?;
    if let Some(log) = find_output(dir, "log") {
        std::io::copy(&mut File::open(log).ok()?, &mut file).ok()?;
    }
    writeln!(file, "{output}").ok()?;
    Some(file.keep().ok()?.1)
}

fn read_score(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut archive = zip::ZipArchive::new(File::open(path)?)?;
    let name = archive
        .file_names()
        .find(|name| {
            !name.starts_with("META-INF/")
                && (name.ends_with(".xml") || name.ends_with(".musicxml"))
        })
        .ok_or("No score in compressed MusicXML")?
        .to_owned();
    let mut data = Vec::new();
    let mut file = archive.by_name(&name)?;
    if file.size() > 64 * 1024 * 1024 {
        return Err("MusicXML exceeds 64 MB".into());
    }
    file.read_to_end(&mut data)?;
    Ok(data)
}

pub fn convert(pdf: &Path, program: &Path) -> Result<ImportedPiece, String> {
    let dir = tempfile::Builder::new()
        .prefix("KeyInSight-omr-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let name = pdf.file_stem().unwrap_or_default().to_string_lossy();
    let pages = dir.path().join(format!("{name}.tiff"));
    rasterize(pdf, &pages).map_err(|e| format!("Could not render PDF: {e}"))?;
    let output = Command::new(program)
        .args(["-batch", "-export", "-output"])
        .arg(dir.path())
        .arg("--")
        .arg(pages)
        .output()
        .map_err(|e| format!("Could not start Audiveris: {e}"))?;
    let result = (|| {
        if !output.status.success() {
            return Err(format!("Audiveris exited with {}", output.status));
        }
        let mxl = find_output(dir.path(), "mxl").ok_or("Audiveris produced no score")?;
        let data = read_score(&mxl).map_err(|e| e.to_string())?;
        MusicXmlImporter::adapt_omr(&data, &name).map_err(|e| e.to_string())
    })();
    let piece = result.map_err(|err| {
        let log = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let path = keep_log(dir.path(), &log)
            .map(|p| format!(" [log: {}]", p.display()))
            .unwrap_or_default();
        let lines: Vec<_> = log.lines().filter(|s| !s.is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(3)..].join(" ");
        format!("{err}. {tail}{path}")
    })?;
    // Best effort, never overwrite a user's existing MusicXML edition.
    if let Some(parent) = pdf.parent() {
        if let Ok(mut temp) = tempfile::NamedTempFile::new_in(parent) {
            if temp
                .write_all(MusicXmlEncoder::encode(&piece.exercise).as_bytes())
                .is_ok()
            {
                let _ = temp.persist_noclobber(pdf.with_extension("musicxml"));
            }
        }
    }
    Ok(piece)
}

type Outcome = Result<keyinsight_core::score::RepertoirePiece, String>;
pub type Completion = Box<dyn FnOnce(Outcome)>;

pub struct Job {
    result: std::sync::mpsc::Receiver<Outcome>,
    done: Completion,
}

impl Job {
    pub fn start(path: PathBuf, program: PathBuf, done: Completion) -> Result<Self, String> {
        let (tx, result) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("PDF import".into())
            .spawn(move || {
                let result =
                    convert(&path, &program).map(|piece| keyinsight_core::score::RepertoirePiece {
                        slug: format!(
                            "import:{}",
                            path.file_stem().unwrap_or_default().to_string_lossy()
                        ),
                        title: piece.title,
                        exercise: piece.exercise,
                    });
                let _ = tx.send(result);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { result, done })
    }

    pub fn poll(self) -> Option<Self> {
        use std::sync::mpsc::TryRecvError;
        let result = match self.result.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => {
                agg_gui::animation::request_draw_after(std::time::Duration::from_millis(150));
                return Some(self);
            }
            Err(TryRecvError::Disconnected) => Err("PDF conversion stopped unexpectedly.".into()),
        };
        (self.done)(result);
        None
    }
}
