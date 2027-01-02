//! Listens to the web pages of the overlay, for streams. OBS can take the sound of a
//! program, but not of the browser inside one. Windows gives a program a copy of what
//! another one plays, and here it is asked for the overlay's own browser only.

use std::{
    io,
    mem::{size_of, ManuallyDrop},
    ptr::null_mut,
    slice,
    sync::mpsc::{channel, Sender},
    thread,
    time::{Duration, Instant},
};
use tauri::WebviewWindow;
use windows::{
    core::{implement, IUnknown, Interface, Ref, Result, HRESULT},
    Win32::{
        Media::Audio::{
            ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
            IActivateAudioInterfaceCompletionHandler,
            IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
            AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
            AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
            PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX, WAVE_FORMAT_PCM,
        },
        System::{
            Com::{StructuredStorage::PROPVARIANT, BLOB},
            Variant::VT_BLOB,
            WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
        },
    },
};

/// What `listen_to_pages` gives: two channels of 16 bits. Also in ui/stream-sound.js.
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const FRAME: usize = CHANNELS as usize * size_of::<i16>();

const PATIENCE: Duration = Duration::from_secs(5);
/// How long Windows may keep the sound for us, in units of 100 ns.
const BUFFER: i64 = 2_000_000;
const PAUSE: Duration = Duration::from_millis(5);
/// Some silence follows after such a break, so that `take` can say that it is over.
const LONGEST_BREAK: Duration = Duration::from_secs(1);

/// Gives `take` everything that the web pages play, until it returns an error.
/// Any window of the overlay will do, because they all share one browser.
pub fn listen_to_pages(
    window: &WebviewWindow,
    mut take: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
    let browser = browser(window).ok_or(io::ErrorKind::NotFound)?;
    let client = loopback(browser)?;
    let sound: IAudioCaptureClient = unsafe { client.GetService() }?;
    unsafe { client.Start() }?;
    let mut last = Instant::now();
    loop {
        while let Some(part) = next_part(&sound)? {
            take(&part)?;
            last = Instant::now();
        }
        if last.elapsed() > LONGEST_BREAK {
            take(&[0; FRAME])?;
            last = Instant::now();
        }
        thread::sleep(PAUSE);
    }
}

/// The process of the browser that shows the windows.
fn browser(window: &WebviewWindow) -> Option<u32> {
    let (send, process) = channel();
    let asked = window.with_webview(move |webview| {
        let mut process = 0;
        let found = unsafe {
            let page = webview.controller().CoreWebView2();
            page.and_then(|page| page.BrowserProcessId(&mut process))
        };
        let _ = send.send(found.ok().map(|()| process));
    });
    asked.ok()?;
    process.recv_timeout(PATIENCE).ok()?
}

/// Everything that the process and its children play.
fn loopback(process: u32) -> Result<IAudioClient> {
    let mut wanted = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // It points to `wanted`, which isn't its own to free.
    let mut parameters = ManuallyDrop::new(PROPVARIANT::default());
    unsafe {
        let inner = &mut *parameters.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB {
            cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: (&raw mut wanted).cast(),
        };
    }

    let (send, ready) = channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Ready(send).into();
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*parameters),
            &handler,
        )
    }?;
    // Without an answer, the result is an error.
    let _ = ready.recv_timeout(PATIENCE);
    let mut status = HRESULT(0);
    let mut client: Option<IUnknown> = None;
    unsafe { operation.GetActivateResult(&mut status, &mut client) }?;
    status.ok()?;
    let client: IAudioClient = client.ok_or_else(windows::core::Error::empty)?.cast()?;

    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: CHANNELS,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * FRAME as u32,
        nBlockAlign: FRAME as u16,
        wBitsPerSample: i16::BITS as u16,
        cbSize: 0,
    };
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
    unsafe { client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None) }?;
    Ok(client)
}

fn next_part(sound: &IAudioCaptureClient) -> Result<Option<Vec<u8>>> {
    unsafe {
        if sound.GetNextPacketSize()? == 0 {
            return Ok(None);
        }
        let (mut data, mut frames, mut flags) = (null_mut(), 0, 0);
        sound.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
        let length = frames as usize * FRAME;
        let silent = data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
        let part = if silent {
            vec![0; length]
        } else {
            slice::from_raw_parts(data, length).to_vec()
        };
        sound.ReleaseBuffer(frames)?;
        Ok(Some(part))
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
