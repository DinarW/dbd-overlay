//! Serves the overlay to programs for streams on this computer. `overlay_core::stream`
//! says what they get.

use super::{on_main_thread, panes::hide_sent_back, screen, tell, Parts, SETTINGS};
use crate::platform::listen_to_pages;
use overlay_core::{
    settings::Settings,
    stream::{wanted_path, Refusal, Scene, PORT},
};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Manager};

/// Comes before the scripts of the windows, which then work in the stream's page too.
const BRIDGE: &str = r#"<head><script src="stream-window.js"></script>"#;
/// Everything comes from here, and no website can show the page.
const RULES: &str = "default-src 'self'; img-src 'self' data:; frame-ancestors 'self'";

const LONGEST_HEAD: usize = 16 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);
/// How often an unused connection is tried, to notice that the other end is gone.
const PULSE: Duration = Duration::from_secs(10);
/// OBS needs about ten at once.
const MOST_CONNECTIONS: usize = 64;

#[derive(Default)]
pub struct Stream {
    /// Set to false to end the thread that waits for connections.
    runs: Mutex<Option<Arc<AtomicBool>>>,
    shown: Mutex<Shown>,
}

#[derive(Default)]
struct Shown {
    scene: Option<Scene>,
    /// The same as text.
    text: Arc<str>,
    viewers: Vec<Sender<Arc<str>>>,
}

/// Starts or ends it, as the player wants it.
pub(super) fn follow(app: &AppHandle, settings: &Settings) {
    let stream = app.state::<Stream>();
    let mut runs = stream.runs.lock().unwrap();
    if settings.stream == runs.is_some() {
        return;
    }
    if let Some(running) = runs.take() {
        running.store(false, Ordering::SeqCst);
        // It is waiting for a connection.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT));
        *stream.shown.lock().unwrap() = Shown::default();
        on_main_thread(app, hide_sent_back);
        return;
    }
    let listener = listen();
    let failed = listener.is_err();
    if let Ok(listener) = listener {
        let running = Arc::new(AtomicBool::new(true));
        *runs = Some(running.clone());
        let app = app.clone();
        thread::spawn(move || serve(&app, &listener, &running));
    }
    drop(runs);
    tell(app, |overlay| overlay.see_stream(failed));
}

/// Only programs on this computer can connect. Right after it was switched off, the
/// old listener may still be there.
fn listen() -> io::Result<TcpListener> {
    let bind = || TcpListener::bind((Ipv4Addr::LOCALHOST, PORT));
    bind().or_else(|_| {
        thread::sleep(Duration::from_millis(200));
        bind()
    })
}

/// Shows viewers what the overlay draws now.
pub(super) fn update(app: &AppHandle) {
    let stream = app.state::<Stream>();
    if stream.runs.lock().unwrap().is_none() {
        return;
    }
    let screen = screen(app);
    let mut shown = stream.shown.lock().unwrap();
    let scene = app.state::<Parts>().overlay().scene(screen, &shown.scene);
    let Some(scene) = scene else { return };
    let Ok(text) = serde_json::to_string(&scene) else {
        return;
    };
    shown.scene = Some(scene);
    if *shown.text == *text {
        return;
    }
    shown.text = text.into();
    let text = shown.text.clone();
    shown
        .viewers
        .retain(|viewer| viewer.send(text.clone()).is_ok());
}

fn serve(app: &AppHandle, listener: &TcpListener, running: &AtomicBool) {
    let open = Arc::new(AtomicUsize::new(0));
    for connection in listener.incoming() {
        if !running.load(Ordering::SeqCst) {
            return;
        }
        let Ok(connection) = connection else {
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        if open.load(Ordering::SeqCst) >= MOST_CONNECTIONS {
            continue;
        }
        open.fetch_add(1, Ordering::SeqCst);
        let (app, open) = (app.clone(), open.clone());
        thread::spawn(move || {
            // The other end can go away at any time.
            let _ = answer(&app, connection);
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

fn answer(app: &AppHandle, mut connection: TcpStream) -> io::Result<()> {
    connection.set_read_timeout(Some(PATIENCE))?;
    connection.set_write_timeout(Some(PATIENCE))?;
    let head = read_head(&mut connection)?;
    let path = match wanted_path(&head) {
        Ok(path) => path,
        Err(refusal) => {
            let status = match refusal {
                Refusal::Method => "405 Method Not Allowed",
                Refusal::Host => "403 Forbidden",
                Refusal::Unreadable => "400 Bad Request",
            };
            return send(&mut connection, status, "text/plain", &[]);
        }
    };
    if path == "scenes" {
        return send_scenes(app, connection);
    }
    if path == "sound" {
        return send_sound(app, connection);
    }
    let found = match path.strip_prefix("picture/") {
        Some(map) => {
            let picture = app.state::<Parts>().pictures.read(map);
            picture.map(|picture| (picture, "image/png".to_owned()))
        }
        None => file(app, path),
    };
    match found {
        Some((body, kind)) => send(&mut connection, "200 OK", &kind, &body),
        None => send(&mut connection, "404 Not Found", "text/plain", &[]),
    }
}

/// One of the files in ui/.
fn file(app: &AppHandle, path: &str) -> Option<(Vec<u8>, String)> {
    let path = if path.is_empty() { "stream.html" } else { path };
    let asset = app.asset_resolver().get(path.to_owned())?;
    // It gives the start page for names that it doesn't know.
    if asset.mime_type == "text/html" && !path.ends_with(".html") {
        return None;
    }
    let is_window = path.ends_with(".html") && path != "stream.html";
    let body = if is_window {
        let text = String::from_utf8(asset.bytes).ok()?;
        text.replacen("<head>", BRIDGE, 1).into_bytes()
    } else {
        asset.bytes
    };
    Some((body, asset.mime_type))
}

fn read_head(connection: &mut TcpStream) -> io::Result<String> {
    let mut head = vec![];
    let mut part = [0; 1024];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let length = connection.read(&mut part)?;
        if length == 0 || head.len() > LONGEST_HEAD {
            return Err(io::ErrorKind::InvalidData.into());
        }
        head.extend(&part[..length]);
    }
    String::from_utf8(head).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn headers(status: &str, kind: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\n\
         Content-Security-Policy: {RULES}\r\nCross-Origin-Resource-Policy: same-origin\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n"
    )
}

fn send(connection: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> io::Result<()> {
    let length = body.len();
    let head = headers(status, kind);
    connection.write_all(format!("{head}Content-Length: {length}\r\n\r\n").as_bytes())?;
    connection.write_all(body)
}

/// Sends what the overlay draws, now and whenever it changes.
fn send_scenes(app: &AppHandle, mut connection: TcpStream) -> io::Result<()> {
    let (sender, scenes) = channel();
    {
        let stream = app.state::<Stream>();
        let mut shown = stream.shown.lock().unwrap();
        if !shown.text.is_empty() {
            let _ = sender.send(shown.text.clone());
        }
        shown.viewers.push(sender);
    }
    let head = headers("200 OK", "text/event-stream");
    connection.write_all(format!("{head}\r\nretry: 1000\n\n").as_bytes())?;
    loop {
        let message = match scenes.recv_timeout(PULSE) {
            Ok(scene) => format!("data: {scene}\n\n"),
            Err(RecvTimeoutError::Timeout) => ":\n\n".to_owned(),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        connection.write_all(message.as_bytes())?;
    }
}

/// Sends what the web pages play, for as long as it is wanted. See platform/sound.rs.
fn send_sound(app: &AppHandle, mut connection: TcpStream) -> io::Result<()> {
    let window = app.get_webview_window(SETTINGS);
    let window = window.ok_or(io::ErrorKind::NotFound)?;
    let head = headers("200 OK", "application/octet-stream");
    connection.write_all(format!("{head}\r\n").as_bytes())?;
    let stream = app.state::<Stream>();
    listen_to_pages(&window, |part| {
        if stream.runs.lock().unwrap().is_none() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        connection.write_all(part)
    })
}
