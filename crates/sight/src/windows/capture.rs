//! Pictures of the game's window. While pictures are asked for one after the other the capture stays on, because starting
//! it again and again makes a game stutter; a moment after the last one it stops. The mouse is left out, and on Windows
//! 11 no yellow border is drawn.

use super::find::{picture_rect, Hwnd};
use crate::frame::thumb_diff;
use crate::{Frame, Rect};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

type Win<T> = windows::core::Result<T>;

const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
const BUFFERS: i32 = 2;
/// The first picture of a capture takes a moment.
const FIRST: Duration = Duration::from_millis(1000);
/// A window that is drawing sends its next picture well within this.
const NEXT: Duration = Duration::from_millis(50);
/// A capture that has been silent this long is started again: the window may stand still, or Windows may have let go of it.
const SILENT: Duration = Duration::from_secs(3);

pub struct Camera {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    rt_device: IDirect3DDevice,
    on: Option<Capture>,
}

/// A capture that is going on.
struct Capture {
    game: Hwnd,
    size: SizeInt32,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    /// When a picture last came.
    heard: Instant,
    /// The last picture: a window that stands still sends no new ones.
    last: Option<Frame>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Capture {
    /// The newest picture that has come since the last time.
    fn take(&self) -> Option<Direct3D11CaptureFrame> {
        let mut newest: Option<Direct3D11CaptureFrame> = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = newest.replace(f) {
                let _ = old.Close();
            }
        }
        newest
    }

    /// The picture as it is now, or None when no new one came.
    fn newest(&mut self) -> Option<Direct3D11CaptureFrame> {
        // What piled up since the last time is old. A newer one follows right away, unless the window stands still.
        let mut best = self.take();
        let wait = if best.is_some() || self.last.is_some() { NEXT } else { FIRST };
        let t0 = Instant::now();
        while t0.elapsed() < wait {
            std::thread::sleep(Duration::from_millis(4));
            if let Some(f) = self.take() {
                if let Some(old) = best.replace(f) {
                    let _ = old.Close();
                }
                break;
            }
        }
        if best.is_some() {
            self.heard = Instant::now();
        }
        best
    }
}

impl Camera {
    pub fn new() -> Win<Camera> {
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (Some(device), Some(context)) = (device, context) else { return Err(windows::core::Error::empty()) };
            let dxgi: IDXGIDevice = device.cast()?;
            let rt_device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
            Ok(Camera { device, context, rt_device, on: None })
        }
    }

    /// Stops the capture until the next picture is asked for.
    pub fn rest(&mut self) {
        self.on = None;
    }

    fn start(&self, game: Hwnd) -> Win<Capture> {
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(game.get())? };
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.rt_device, FORMAT, BUFFERS, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture()?;
        Ok(Capture { game, size, pool, session, heard: Instant::now(), last: None })
    }

    pub fn now(&mut self, game: Hwnd) -> Win<Option<Frame>> {
        let mut on = match self.on.take().filter(|c| c.game == game && c.heard.elapsed() < SILENT) {
            Some(c) => c,
            None => self.start(game)?,
        };
        if let Some(f) = on.newest() {
            let size = f.ContentSize()?;
            let picture = self.copy(&f);
            let _ = f.Close();
            on.last = Some(only_the_picture(game, picture?));
            if size != on.size {
                // The window changed size: the pictures from here on need more or less room.
                on.pool.Recreate(&self.rt_device, FORMAT, BUFFERS, size)?;
                on.size = size;
            }
        }
        let picture = on.last.clone();
        self.on = Some(on);
        Ok(picture)
    }

    /// Pictures every 150 ms until two in a row look like the one before, for at most 2.5 seconds.
    pub fn when_still(&mut self, game: Hwnd) -> Win<Option<Frame>> {
        let t0 = Instant::now();
        let Some(mut picture) = self.now(game)? else { return Ok(None) };
        let mut before = picture.thumb();
        let mut still = 0;
        while still < 2 && t0.elapsed() < Duration::from_millis(2500) {
            std::thread::sleep(Duration::from_millis(150));
            let Some(p) = self.now(game)? else { break };
            let t = p.thumb();
            still = if thumb_diff(&before, &t) < 1.5 { still + 1 } else { 0 };
            (picture, before) = (p, t);
        }
        Ok(Some(picture))
    }

    fn copy(&self, frame: &Direct3D11CaptureFrame) -> Win<Frame> {
        unsafe {
            let size = frame.ContentSize()?;
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let texture: ID3D11Texture2D = access.GetInterface()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            self.device.CreateTexture2D(&desc, None, Some(&mut staging))?;
            let Some(staging) = staging else { return Err(windows::core::Error::empty()) };
            self.context.CopyResource(&staging, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let (w, h) = ((size.Width.max(0) as u32).min(desc.Width) as usize, (size.Height.max(0) as u32).min(desc.Height) as usize);
            let mut img = Frame::new(w, h);
            let pitch = mapped.RowPitch as usize;
            let src = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h);
            if w > 0 {
                for (y, row) in img.rgba.chunks_exact_mut(w * 4).enumerate() {
                    let from = &src[y * pitch..][..w * 4];
                    for (d, s) in row.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                        d.copy_from_slice(&[s[2], s[1], s[0], 255]);
                    }
                }
            }
            self.context.Unmap(&staging, 0);
            Ok(img)
        }
    }
}

/// A window's capture also holds its title bar and borders. Cut them off.
fn only_the_picture(game: Hwnd, img: Frame) -> Frame {
    let Some(r) = picture_rect(game) else { return img };
    let mut outer = RECT::default();
    let ok = unsafe { DwmGetWindowAttribute(game.get(), DWMWA_EXTENDED_FRAME_BOUNDS, &mut outer as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32) };
    if ok.is_err() {
        return img;
    }
    let cut = Rect::new(r.x - outer.left, r.y - outer.top, r.w, r.h);
    if cut.x < 0 || cut.y < 0 || cut.right() as usize > img.w || cut.bottom() as usize > img.h || cut == img.whole() {
        return img;
    }
    img.crop(cut)
}
