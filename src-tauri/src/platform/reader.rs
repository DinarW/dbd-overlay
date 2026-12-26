//! Reads the map name from the screen with the text recognition built into
//! Windows. It takes an ordinary picture of the screen and doesn't ask the game
//! for anything.

use super::{active_window, ActiveWindow};
use overlay_core::{
    ending::is_over,
    layout::Rect,
    reader::{find_in_details, find_map, prepare, Line, Readable, Sighting, Spot},
    title::find_title,
    watch::{has_dark_bar, has_lone_text, Watch},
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
/// `wanted` is asked before each picture of an area is taken. `on_map` gets each
/// map that was found and returns how it was seen. `on_missed` is told when a
/// match may have started without its map being found, and `on_over` when a match
/// has ended.
pub fn start_reader(
    wanted: impl Fn(Spot, Rect) -> bool + Send + 'static,
    on_map: impl Fn(Spot, &'static str) -> Sighting + Send + 'static,
    on_missed: impl Fn() + Send + 'static,
    on_over: impl Fn() + Send + 'static,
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
        let mut watch = Watch::default();
        let mut pause = INTERVAL;
        let look = |spot: Spot, game: Rect| {
            let area = Some(spot.area(game)).filter(|area| wanted(spot, *area))?;
            let (picture, width) = photograph(spot, area)?;
            let pixels = prepare(&picture, width);
            Some((picture, pixels, width))
        };
        let read_all = |pixels: &[u8], width| -> Vec<Vec<Line>> {
            engines
                .iter()
                .filter_map(|e| read(e, pixels, width).ok())
                .collect()
        };
        loop {
            thread::sleep(pause);
            pause = INTERVAL;
            let game = active_window()
                .filter(|window| window.is_game())
                .and_then(ActiveWindow::picture);
            let Some(game) = game else {
                watch.lose_sight();
                continue;
            };
            let mut sighting = None;
            if let Some((picture, pixels, width)) = look(Spot::Title, game) {
                let now = Instant::now();
                let bar = has_dark_bar(&picture, width);
                if watch.see_bar(bar, now) {
                    on_missed();
                }
                let mut map = find_title(&pixels, width, bar);
                if map.is_none() && watch.should_read(bar, now) {
                    let texts = read_all(&pixels, width);
                    map = texts.iter().find_map(|lines| find_map(lines, bar));
                }
                sighting = map.map(|map| on_map(Spot::Title, map));
            } else {
                watch.lose_sight();
            }
            if sighting.is_none() {
                let details = look(Spot::Details, game)
                    .filter(|(_, pixels, width)| has_lone_text(pixels, *width));
                if let Some((_, pixels, width)) = details {
                    let texts = read_all(&pixels, width);
                    let map = texts.iter().find_map(|lines| find_in_details(lines));
                    sighting = map.map(|map| on_map(Spot::Details, map));
                }
            }
            if let Some(sighting) = sighting {
                watch.found(sighting, Instant::now());
            }
            let button = look(Spot::Button, game);
            let end =
                watch.see_end(button.is_some_and(|(_, pixels, width)| is_over(&pixels, width)));
            if end == Some(Sighting::New) {
                on_over();
            }
            if [sighting, end].contains(&Some(Sighting::Unsure)) {
                pause = SECOND_LOOK;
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
