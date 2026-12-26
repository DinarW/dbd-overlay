//! Reads the map name from the screen with the text recognition built into
//! Windows. It takes an ordinary picture of the screen and doesn't ask the game
//! for anything.

use super::{active_window, Readable};
use overlay_core::{
    layout::Rect,
    reader::{prepare, read_width, title_area, Line, Sighting, READ_HEIGHT},
    watch::{has_black_bar, Watch},
};
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::mpsc::channel,
    thread,
    time::{Duration, Instant},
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

/// The title is on screen for a few seconds, so this gives several tries.
const INTERVAL: Duration = Duration::from_secs(1);
/// The pause before looking again at a title that was just seen for the first
/// time.
const SECOND_LOOK: Duration = Duration::from_millis(300);

/// Starts reading in the background and tells which alphabets are possible.
/// `wanted` is asked before each picture of an area is taken. `on_lines` gets
/// what each alphabet found and whether the picture has a black bar, and returns
/// which map that was, if any.
pub fn start_reader(
    wanted: impl Fn(Rect) -> bool + Send + 'static,
    on_lines: impl Fn(&[Vec<Line>], bool) -> Option<Sighting> + Send + 'static,
) -> Readable {
    let (send, readable) = channel();
    thread::spawn(move || {
        unsafe {
            // Fails only if this thread was set up already.
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            // The game goes first when the processor is busy.
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let latin = engine(&["de", "en"]);
        let cyrillic = engine(&["ru"]);
        let _ = send.send(Readable {
            latin: latin.is_some(),
            cyrillic: cyrillic.is_some(),
        });
        let engines: Vec<OcrEngine> = [latin, cyrillic].into_iter().flatten().collect();
        if engines.is_empty() {
            return;
        }
        let mut watch = Watch::default();
        let mut pause = INTERVAL;
        loop {
            thread::sleep(pause);
            pause = INTERVAL;
            let picture = active_window()
                .filter(|window| window.is_game())
                .and_then(|game| game.picture().map(title_area))
                .filter(|area| wanted(*area))
                .and_then(photograph);
            let Some((picture, width)) = picture else {
                watch.lose_sight();
                continue;
            };
            let pixels = prepare(&picture, width);
            let bar = has_black_bar(&picture, width);
            if !watch.should_read(bar, &pixels, width, Instant::now()) {
                continue;
            }
            let found: Vec<Vec<Line>> = engines
                .iter()
                .filter_map(|e| read(e, &pixels, width).ok())
                .collect();
            if let Some(sighting) = on_lines(&found, bar) {
                watch.found(sighting, Instant::now());
                if sighting == Sighting::Unsure {
                    pause = SECOND_LOOK;
                }
            }
        }
    });
    readable.recv().unwrap_or_default()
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
        READ_HEIGHT,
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

/// A picture of part of the screen as BGRA pixels, shrunk to the reading
/// height, and its width.
fn photograph(area: Rect) -> Option<(Vec<u8>, usize)> {
    let width = read_width(area);
    let mut pixels = vec![0u8; (width * READ_HEIGHT * 4) as usize];
    let mut info: BITMAPINFO = unsafe { zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        // Negative means the first row is the top one.
        biHeight: -READ_HEIGHT,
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
        let bitmap = CreateCompatibleBitmap(screen, width, READ_HEIGHT);
        let previous = SelectObject(memory, bitmap);
        SetStretchBltMode(memory, HALFTONE);
        SetBrushOrgEx(memory, 0, 0, null_mut());
        let copied = StretchBlt(
            memory,
            0,
            0,
            width,
            READ_HEIGHT,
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
            READ_HEIGHT as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        (copied && rows == READ_HEIGHT).then_some((pixels, width as usize))
    }
}
