//! Screen recording: what the computer plays (WASAPI loopback of the default output; the microphone is never opened).
use super::plan::HZ;
use windows::Win32::{
    Media::Audio::{
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient,
        IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
    },
    System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree},
};

pub(super) struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    id: Option<String>,
}

unsafe fn default_output() -> Option<IMMDevice> {
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
    devices.GetDefaultAudioEndpoint(eRender, eConsole).ok()
}

unsafe fn id_of(device: &IMMDevice) -> Option<String> {
    let p = device.GetId().ok()?;
    let id = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    id
}

impl Loopback {
    /// None without an output device. Windows converts to 16-bit stereo at HZ, whatever the device runs at.
    pub(super) unsafe fn open() -> Option<Loopback> {
        let device = default_output()?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: HZ as u32, nAvgBytesPerSec: HZ as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, &format, None).ok()?; // one second of room
        let capture = client.GetService().ok()?;
        client.Start().ok()?;
        Some(Loopback { client, capture, id: id_of(&device) })
    }

    /// Is another output the default now? This one still answers then, but nothing plays on it any more.
    pub(super) unsafe fn left(&self) -> bool {
        default_output().and_then(|d| id_of(&d)).is_some_and(|id| self.id.as_ref() != Some(&id))
    }

    /// Appends what played since the last call. False when the device is gone (headphones unplugged).
    pub(super) unsafe fn read(&self, out: &mut Vec<u8>) -> bool {
        loop {
            let Ok(waiting) = self.capture.GetNextPacketSize() else { return false };
            if waiting == 0 {
                return true;
            }
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
            if self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                return false;
            }
            let bytes = frames as usize * 4;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                out.resize(out.len() + bytes, 0);
            } else {
                out.extend_from_slice(std::slice::from_raw_parts(data, bytes));
            }
            if self.capture.ReleaseBuffer(frames).is_err() {
                return false;
            }
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
