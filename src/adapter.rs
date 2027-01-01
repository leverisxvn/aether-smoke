//! The chip that draws, and what everything on it is made with. No shader is compiled
//! and no texture is made while something moves.
use super::*;
use std::time::Instant;
use windows::{
    Win32::{
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        System::Threading::{CreateEventW, WaitForSingleObject},
        UI::WindowsAndMessaging::*,
    },
    core::Interface,
};

#[path = "desktop_gpu.rs"]
mod desktop_gpu;
pub use desktop_gpu::{DOCK, Drift, Ghost, Offscreen, Plate, SCENES, Tip, Vapor};
type ViewRef = Option<ID3D11ShaderResourceView>;

struct Texture {
    tex: ID3D11Texture2D,
    srv: ViewRef,
    out: Option<ID3D11UnorderedAccessView>,
    desc: D3D11_TEXTURE2D_DESC,
}
impl Texture {
    fn new(
        d: &ID3D11Device,
        size: (u32, u32),
        format: DXGI_FORMAT,
        writable: bool,
    ) -> Result<Self> {
        Self::made(
            d,
            size,
            format,
            writable,
            format == DXGI_FORMAT_B8G8R8A8_UNORM,
        )
    }
    /// One that is worked out and drawn on.
    fn canvas(d: &ID3D11Device, size: (u32, u32), format: DXGI_FORMAT) -> Result<Self> {
        Self::made(d, size, format, true, true)
    }
    fn made(
        d: &ID3D11Device,
        size: (u32, u32),
        format: DXGI_FORMAT,
        writable: bool,
        drawn: bool,
    ) -> Result<Self> {
        let dynamic = !writable && format == DXGI_FORMAT_R8G8B8A8_UNORM;
        let desc = D3D11_TEXTURE2D_DESC {
            Usage: if dynamic {
                D3D11_USAGE_DYNAMIC
            } else {
                D3D11_USAGE_DEFAULT
            },
            CPUAccessFlags: if dynamic {
                D3D11_CPU_ACCESS_WRITE.0 as u32
            } else {
                0
            },
            Width: size.0,
            Height: size.1,
            ArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0
                | if drawn { D3D11_BIND_RENDER_TARGET.0 } else { 0 }
                | if writable {
                    D3D11_BIND_UNORDERED_ACCESS.0
                } else {
                    0
                }) as u32,
            ..Default::default()
        };
        unsafe {
            let (mut tex, mut srv, mut out) = (None, None, None);
            d.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let tex = tex.unwrap();
            d.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            if writable {
                d.CreateUnorderedAccessView(&tex, None, Some(&mut out))?;
            }
            Ok(Self {
                tex,
                srv,
                out,
                desc,
            })
        }
    }
    fn staging(&self, dev: &ID3D11Device) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..self.desc
        };
        let mut out = None;
        unsafe {
            dev.CreateTexture2D(&desc, None, Some(&mut out))?;
        }
        Ok(out.unwrap())
    }
}

/// Which chip comes first. One that a screen hangs on need not copy its pictures to
/// another, and of those the one with the least memory of its own draws the least
/// power. Whether the charger is plugged in does not matter: it may be pulled at any
/// time, and a large chip would then stay awake for nothing.
fn rank(shows: bool, own: usize) -> (bool, usize) {
    (!shows, own)
}
type Chip = ((bool, usize), IDXGIAdapter1, DXGI_ADAPTER_DESC1);
fn chips(vendor: u32) -> Result<Vec<Chip>> {
    let mut adapters = vec![];
    unsafe {
        let fac: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut i = 0;
        while let Ok(adapter) = fac.EnumAdapters1(i) {
            i += 1;
            let mut info = DXGI_ADAPTER_DESC1::default();
            adapter.GetDesc1(&mut info)?;
            if info.Flags & 2 == 0 && (vendor == 0 || vendor == info.VendorId) {
                adapters.push((
                    rank(adapter.EnumOutputs(0).is_ok(), info.DedicatedVideoMemory),
                    adapter,
                    info,
                ));
            }
        }
    }
    adapters.sort_by_key(|a| a.0);
    Ok(adapters)
}
/// Whether another chip has become the better choice, because a screen was plugged
/// in or taken away.
fn outdone(dev: &ID3D11Device, vendor: u32) -> bool {
    let used = || -> Result<DXGI_ADAPTER_DESC> {
        let dx: IDXGIDevice = dev.cast()?;
        let mut info = DXGI_ADAPTER_DESC::default();
        unsafe { dx.GetAdapter()?.GetDesc(&mut info)? };
        Ok(info)
    };
    let (Ok(used), Ok(chips)) = (used(), chips(vendor)) else {
        return false;
    };
    let same = |c: &Chip| c.2.AdapterLuid == used.AdapterLuid;
    // One that lost its place to an equal keeps it.
    let place = chips.iter().find(|c| same(c)).map(|c| c.0);
    place.is_some_and(|p| chips[0].0 < p)
}
fn device(vendor: u32) -> Result<(ID3D11Device, ID3D11DeviceContext, String)> {
    unsafe {
        for (_, adapter, info) in chips(vendor)? {
            let name = String::from_utf16_lossy(&info.Description);
            let name = name.trim_end_matches('\0').to_owned();
            let (mut d, mut ctx) = (None, None);
            if D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT
                    | D3D11_CREATE_DEVICE_SINGLETHREADED
                    | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut d),
                None,
                Some(&mut ctx),
            )
            .is_ok()
            {
                return Ok((d.unwrap(), ctx.unwrap(), name));
            }
        }
    }
    anyhow::bail!("No compatible hardware D3D11 adapter")
}

// Sleep until the transfer completes. A blocking driver Map may spin
// on a core for the duration of the dispatch on hybrid laptops.
struct Completion(ID3D11DeviceContext3, HANDLE);
impl Completion {
    fn new(ctx: &ID3D11DeviceContext) -> Result<Self> {
        Ok(Self(ctx.cast()?, unsafe {
            CreateEventW(None, false, false, None)?
        }))
    }
    fn wait(&self) -> Result<()> {
        unsafe {
            self.0.Flush1(D3D11_CONTEXT_TYPE_ALL, self.1);
            ensure!(
                WaitForSingleObject(self.1, 1500) == WAIT_OBJECT_0,
                "GPU timeout"
            );
        }
        Ok(())
    }
}
impl Drop for Completion {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.1);
        }
    }
}
