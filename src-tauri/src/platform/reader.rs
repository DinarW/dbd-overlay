//! Takes pictures of the game for `overlay_core::look`, and reads text in them
//! with the recognition built into Windows. They are ordinary pictures of the
//! screen. The game isn't asked for anything.

use super::{active_window, ActiveWindow};
use overlay_core::{
    layout::Rect,
    look::{Looks, Observer, Screen, INTERVAL},
    reader::{Line, Readable, Spot},
};
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::mpsc::channel,
    thread,
    time::Instant,
};
use windows::{
    core::{Result, HSTRING},
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL},
};

/// Starts looking at the game in the background and tells which alphabets are
/// possible.
pub fn start_reader(observer: impl Observer + Send + 'static) -> Readable {
    let (send, readable) = channel();
    thread::spawn(move || {
        let (engines, readable) = set_up();
        let _ = send.send(readable);
        let screen = GameScreen { engines };
        let mut looks = Looks::default();
        let mut pause = INTERVAL;
        loop {
            thread::sleep(pause);
            pause = looks.look(&screen, &observer, Instant::now());
        }
    });
    readable.recv().unwrap_or_default()
}

struct GameScreen {
    engines: Vec<OcrEngine>,
}

impl Screen for GameScreen {
    fn game(&self) -> Option<Rect> {
        active_window()
            .filter(|window| window.is_game())
            .and_then(ActiveWindow::picture)
    }

    fn picture(&self, spot: Spot, area: Rect) -> Option<(Vec<u8>, usize)> {
        photograph(spot, area)
    }

    fn read(&self, prepared: &[u8], width: usize) -> Vec<Vec<Line>> {
        let texts = self.engines.iter();
        texts
            .filter_map(|engine| read(engine, prepared, width).ok())
            .collect()
    }
}

/// Gets this thread ready for reading.
fn set_up() -> (Vec<OcrEngine>, Readable) {
    unsafe {
        // Fails only if this thread was set up already.
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        // The game goes first when the processor is busy.
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    let latin = engine(&["de", "en", "pl", "es", "pt"]);
    let cyrillic = engine(&["ru"]);
    let readable = Readable {
        latin: latin.is_some(),
        cyrillic: cyrillic.is_some(),
    };
    let engines = [latin, cyrillic].into_iter().flatten().collect();
    (engines, readable)
}

/// The first of these languages that Windows has text recognition for.
fn engine(languages: &[&str]) -> Option<OcrEngine> {
    languages.iter().find_map(|tag| {
        let language = Language::CreateLanguage(&HSTRING::from(*tag)).ok()?;
        OcrEngine::TryCreateFromLanguage(&language).ok()
    })
}

fn read(engine: &OcrEngine, gray: &[u8], width: usize) -> Result<Vec<Line>> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(gray)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        width as i32,
        (gray.len() / width) as i32,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            let place = word.BoundingRect()?;
            words.push(Rect {
                x: place.X as i32,
                y: place.Y as i32,
                width: place.Width as i32,
                height: place.Height as i32,
            });
        }
        lines.extend(Line::new(line.Text()?.to_string(), &words));
    }
    Ok(lines)
}

/// A picture of part of the screen as BGRA pixels, brought to the reading
/// height, and its width.
fn photograph(spot: Spot, area: Rect) -> Option<(Vec<u8>, usize)> {
    let (width, height) = (spot.read_width(area), spot.read_height());
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let mut info: BITMAPINFO = unsafe { zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        // Negative means the first row is the top one.
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..info.bmiHeader
    };
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(memory, bitmap);
        SetStretchBltMode(memory, HALFTONE);
        SetBrushOrgEx(memory, 0, 0, null_mut());
        let copied = StretchBlt(
            memory,
            0,
            0,
            width,
            height,
            screen,
            area.x,
            area.y,
            area.width,
            area.height,
            SRCCOPY,
        ) != 0;
        // The bitmap must be let go before its pixels can be fetched.
        SelectObject(memory, previous);
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        (copied && rows == height).then_some((pixels, width as usize))
    }
}
