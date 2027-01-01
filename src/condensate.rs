//! The smoke itself. Independent of windows: the live desktop, the offscreen
//! previews and the tests all go through `Engine::advance` and `Engine::sky`.
use super::*;
use std::cell::Cell;
use std::rc::Rc;
const FLOW: (u32, u32) = (192, 108);
const MAP: (u32, u32) = (320, 180);
const STAGE: (u32, u32) = (960, 600);
const FROST: (u32, u32) = (240, 150);
/// Four sheets of heavy smoke, one below the other.
const BANK: (u32, u32) = (960, 4 * 288);
const SILK: (u32, u32) = (768, 480);
type Row = [f32; 4];
/// Length of `Frame` in the shader.
const ROWS: usize = 39;
/// Bodies the air has to go around: the five of the strip, then the panels.
const SOLIDS: usize = 8;
const STRIP: usize = 5;
/// Rows of `Frame` that are filled in from somewhere else, and of `Item`.
const MAKE: usize = 35;
pub const ITEM: usize = 8;
type Compute = ID3D11ComputeShader;
type Target = ID3D11RenderTargetView;

// One scalar per lattice point, not an image of the plume. The sampler
// reconstructs the eight corners of the noise cell in a single instruction.
fn lattice(dev: &ID3D11Device) -> Result<(ID3D11ShaderResourceView, [ID3D11SamplerState; 2])> {
    const SIDE: u32 = 64;
    let samples: Vec<u8> = (0..SIDE.pow(3))
        .map(|i| {
            let coord = |x: u32| (x % SIDE) as i32 - 32;
            let n =
                (coord(i) + 57 * coord(i / SIDE) + 113 * coord(i / SIDE / SIDE)) as f32 * 0.1031;
            let n = n - n.floor();
            let n = n * (n + 33.33);
            ((n * (n + n)).fract() * 255.).round() as u8
        })
        .collect();
    let mut texture = None;
    let mut view = None;
    unsafe {
        dev.CreateTexture3D(
            &D3D11_TEXTURE3D_DESC {
                Width: SIDE,
                Height: SIDE,
                Depth: SIDE,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8_UNORM,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            },
            Some(&D3D11_SUBRESOURCE_DATA {
                pSysMem: samples.as_ptr().cast(),
                SysMemPitch: SIDE,
                SysMemSlicePitch: SIDE * SIDE,
            }),
            Some(&mut texture),
        )?;
        dev.CreateShaderResourceView(&texture.unwrap(), None, Some(&mut view))?;
    }
    let sampler = |mode| -> Result<ID3D11SamplerState> {
        let mut filter = None;
        unsafe {
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                    AddressU: mode,
                    AddressV: mode,
                    AddressW: mode,
                    MaxAnisotropy: 1,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    ..Default::default()
                },
                Some(&mut filter),
            )?;
        }
        Ok(filter.unwrap())
    };
    Ok((
        view.unwrap(),
        [
            sampler(D3D11_TEXTURE_ADDRESS_WRAP)?,
            sampler(D3D11_TEXTURE_ADDRESS_CLAMP)?,
        ],
    ))
}

/// Where the shaders find `Frame`, and after it `Item`.
const PARAMS: u32 = 11;
/// Numbers for a shader, in rows of four. Not a constant buffer: see `Frame` in
/// the shader for what the driver does to those.
struct Table {
    buffer: ID3D11Buffer,
    view: ViewRef,
}
impl Table {
    fn new(dev: &ID3D11Device, rows: usize) -> Result<Self> {
        let size = (rows * size_of::<Row>()) as u32;
        let (mut buffer, mut view) = (None, None);
        unsafe {
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
                    StructureByteStride: size,
                },
                None,
                Some(&mut buffer),
            )?;
            dev.CreateShaderResourceView(buffer.as_ref().unwrap(), None, Some(&mut view))?;
        }
        Ok(Self {
            buffer: buffer.unwrap(),
            view,
        })
    }
    /// Every filling gets fresh memory, so that nobody waits for the GPU.
    fn fill(&self, ctx: &ID3D11DeviceContext, rows: &[Row]) {
        let mut to = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            // This only fails when the device is gone, and then nothing is shown.
            if ctx
                .Map(&self.buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut to))
                .is_ok()
            {
                std::ptr::copy_nonoverlapping(rows.as_ptr(), to.pData.cast(), rows.len());
                ctx.Unmap(&self.buffer, 0);
            }
        }
    }
}

macro_rules! code {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".cso"))
    };
}
struct Kernels {
    stir: Compute,
    split: Compute,
    relax: Compute,
    project: Compute,
    carry: Compute,
    bank: Compute,
    silk: Compute,
    weave: Compute,
    stage: Compute,
    stage_breath: Compute,
    stage_void: Compute,
    frost: Compute,
    haze: Compute,
    drift: Compute,
}
pub(super) struct Pipeline {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub name: String,
    frame: Table,
    item: Table,
    lattice: ViewRef,
    filters: [Option<ID3D11SamplerState>; 2],
    run: Kernels,
    cover: ID3D11VertexShader,
    sky: ID3D11PixelShader,
    sky_breath: ID3D11PixelShader,
    sky_void: ID3D11PixelShader,
    /// Some of the smoke is gone into the lamp at the moment.
    leaving: Cell<bool>,
    /// The light is a hole, or was one until a moment ago.
    hollow: Cell<bool>,
    /// The driver has compiled what is only needed for that.
    known: Cell<bool>,
    condense: ID3D11PixelShader,
    condense_airy: ID3D11PixelShader,
    letters: ID3D11PixelShader,
    glyph: ID3D11PixelShader,
    /// Shreds of a window, the smoke they become, and what is left of the window.
    /// The shreds, the smoke in the air and what is whole. The last two once more for
    /// a screen that lies under a veil.
    flight: [ID3D11PixelShader; 5],
    blend: ID3D11BlendState,
    solid: ID3D11RasterizerState,
    velocity: [Texture; 2],
    pressure: [Texture; 2],
    diverge: Texture,
    map: [Texture; 2],
    stage: Texture,
    frost: [Texture; 2],
    /// Two complete moments of the smoke, and the one that is being made.
    bank: [Texture; 3],
    silk: [Texture; 3],
    /// The threads as they are in this frame.
    woven: Texture,
    now: Cell<[usize; 2]>,
    /// Whose moments these are.
    owner: Cell<usize>,
}
impl Pipeline {
    fn vendor() -> u32 {
        let asked = |flag: &str| std::env::args().any(|a| a == flag);
        match () {
            _ if asked("--vapor-nvidia") => 0x10de,
            _ if asked("--vapor-intel") => 0x8086,
            _ => 0,
        }
    }
    fn room(&self) -> &ID3D11PixelShader {
        match (self.leaving.get(), self.hollow.get()) {
            (true, _) => &self.sky_breath,
            (_, true) => &self.sky_void,
            _ => &self.sky,
        }
    }
    /// Another graphics chip shows the screens by now.
    pub fn outdone(&self) -> bool {
        outdone(&self.dev, Self::vendor())
    }
    pub fn new() -> Result<Self> {
        let vendor = Self::vendor();
        Self::on(device(vendor).or_else(|_| device(0))?)
    }
    fn on((dev, ctx, name): (ID3D11Device, ID3D11DeviceContext, String)) -> Result<Self> {
        let compute = |code: &[u8]| -> Result<Compute> {
            let mut s = None;
            unsafe { dev.CreateComputeShader(code, None, Some(&mut s))? };
            Ok(s.unwrap())
        };
        let pixel = |code: &[u8]| -> Result<ID3D11PixelShader> {
            let mut s = None;
            unsafe { dev.CreatePixelShader(code, None, Some(&mut s))? };
            Ok(s.unwrap())
        };
        let field = |size, format| Texture::new(&dev, size, format, true);
        let pair = |size, format| -> Result<[Texture; 2]> {
            Ok([field(size, format)?, field(size, format)?])
        };
        let three = |size, format| -> Result<[Texture; 3]> {
            Ok([
                field(size, format)?,
                field(size, format)?,
                field(size, format)?,
            ])
        };
        let (lattice, [wrap, edge]) = lattice(&dev)?;
        let (mut cover, mut blend, mut solid) = (None, None, None);
        unsafe {
            dev.CreateVertexShader(code!("cover"), None, Some(&mut cover))?;
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: 15,
            };
            dev.CreateBlendState(&desc, Some(&mut blend))?;
            dev.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut solid),
            )?;
        }
        let pipe = Self {
            frame: Table::new(&dev, ROWS)?,
            item: Table::new(&dev, ITEM)?,
            lattice: Some(lattice),
            filters: [Some(wrap), Some(edge)],
            run: Kernels {
                stir: compute(code!("stir"))?,
                split: compute(code!("split"))?,
                relax: compute(code!("relax"))?,
                project: compute(code!("project"))?,
                carry: compute(code!("carry"))?,
                bank: compute(code!("bank"))?,
                silk: compute(code!("silk"))?,
                weave: compute(code!("weave"))?,
                stage: compute(code!("stage"))?,
                stage_breath: compute(code!("stage_breath"))?,
                stage_void: compute(code!("stage_void"))?,
                frost: compute(code!("frost"))?,
                haze: compute(code!("haze"))?,
                drift: compute(code!("drift"))?,
            },
            cover: cover.unwrap(),
            sky: pixel(code!("sky"))?,
            sky_breath: pixel(code!("sky_breath"))?,
            sky_void: pixel(code!("sky_void"))?,
            leaving: Default::default(),
            hollow: Default::default(),
            known: Default::default(),
            condense: pixel(code!("condense"))?,
            condense_airy: pixel(code!("condense_airy"))?,
            letters: pixel(code!("letters"))?,
            glyph: pixel(code!("glyph"))?,
            flight: [
                pixel(code!("shed"))?,
                pixel(code!("plume"))?,
                pixel(code!("ghost"))?,
                pixel(code!("plume_veil"))?,
                pixel(code!("ghost_veil"))?,
            ],
            blend: blend.unwrap(),
            solid: solid.unwrap(),
            velocity: pair(FLOW, DXGI_FORMAT_R16G16_FLOAT)?,
            pressure: pair(FLOW, DXGI_FORMAT_R16_FLOAT)?,
            diverge: field(FLOW, DXGI_FORMAT_R16_FLOAT)?,
            map: pair(MAP, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            stage: field(STAGE, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            frost: pair(FROST, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            bank: three(BANK, DXGI_FORMAT_R8G8_UNORM)?,
            silk: three(SILK, DXGI_FORMAT_R8G8_UNORM)?,
            woven: field(SILK, DXGI_FORMAT_R8G8B8A8_UNORM)?,
            now: Default::default(),
            owner: Default::default(),
            dev,
            ctx,
            name,
        };
        pipe.rehearse()?;
        Ok(pipe)
    }
    /// The driver compiles a shader when it is used for the first time, which takes
    /// up to a tenth of a second until it has a copy on the disk. All of them are
    /// used here, for one row of tiles, so that it does not happen under a hand.
    fn rehearse(&self) -> Result<()> {
        let run = &self.run;
        self.load(&[[0.; 4]; ROWS]);
        for (kernel, out) in [
            (&run.stir, &self.velocity[0]),
            (&run.split, &self.diverge),
            (&run.relax, &self.pressure[0]),
            (&run.project, &self.velocity[0]),
            (&run.carry, &self.map[0]),
            (&run.bank, &self.bank[0]),
            (&run.silk, &self.silk[0]),
            (&run.weave, &self.woven),
            (&run.stage, &self.stage),
            (&run.stage_breath, &self.stage),
            (&run.frost, &self.frost[1]),
            (&run.haze, &self.frost[0]),
        ] {
            let one = 8. / out.desc.Height as f32;
            self.pass_to(kernel, [None; 4], &[out], [0., one]);
        }
        self.clear_flow();
        let (tile, item) = self.tile()?;
        self.begin(&tile.tex, POINT::default(), (8, 8), None)?;
        self.draw(&self.sky, item);
        self.draw(&self.sky_breath, item);
        unsafe {
            self.ctx.OMSetBlendState(&self.blend, None, u32::MAX);
        }
        for shader in [
            &self.condense,
            &self.condense_airy,
            &self.letters,
            &self.glyph,
        ]
        .into_iter()
        .chain(&self.flight)
        {
            self.draw(shader, item);
        }
        self.end();
        unsafe { self.ctx.Flush() };
        Ok(())
    }
    fn tile(&self) -> Result<(Texture, [Row; ITEM])> {
        let tile = Texture::new(&self.dev, (8, 8), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        let mut item = [[0.; 4]; ITEM];
        item[0] = [0., 0., 8., 8.];
        item[1] = item[0];
        Ok((tile, item))
    }
    /// The same for the two shaders of the hole, which most people never see.
    fn rehearse_hole(&self) -> Result<()> {
        if self.known.replace(true) {
            return Ok(());
        }
        let one = 8. / self.stage.desc.Height as f32;
        self.pass_to(&self.run.stage_void, [None; 4], &[&self.stage], [0., one]);
        let (tile, item) = self.tile()?;
        self.begin(&tile.tex, POINT::default(), (8, 8), None)?;
        self.draw(&self.sky_void, item);
        self.end();
        unsafe { self.ctx.Flush() };
        Ok(())
    }
    // Slots 1.. of `views` follow the register numbers of the shader.
    fn pass(&self, kernel: &Compute, views: [Option<&Texture>; 4], out: &[&Texture]) {
        self.pass_to(kernel, views, out, [0., 1.]);
    }
    /// The same for the rows from `from` to `to` only, see `from_` in the shader.
    fn pass_to(
        &self,
        kernel: &Compute,
        views: [Option<&Texture>; 4],
        out: &[&Texture],
        [from, to]: [f32; 2],
    ) {
        let (w, h) = (out[0].desc.Width, out[0].desc.Height);
        let first = (from * h as f32 / 8. + 0.01) as u32;
        let last = ((to * h as f32 / 8. - 0.01).ceil() as u32).min(h.div_ceil(8));
        let targets: [Option<ID3D11UnorderedAccessView>; 3] =
            std::array::from_fn(|i| out.get(i).and_then(|t| t.out.clone()));
        let views = views.map(|t| t.and_then(|t| t.srv.clone()));
        unsafe {
            let c = &self.ctx;
            c.CSSetShader(kernel, None);
            c.CSSetShaderResources(1, Some(&views));
            c.CSSetUnorderedAccessViews(0, 3, Some(targets.as_ptr()), None);
            c.Dispatch(w.div_ceil(8), last.saturating_sub(first), 1);
            c.CSSetUnorderedAccessViews(0, 3, Some([None, None, None].as_ptr()), None);
            c.CSSetShaderResources(1, Some(&[None, None, None, None]));
        }
    }
    fn clear_flow(&self) {
        for t in self.velocity.iter().chain(&self.pressure).chain(&self.map) {
            unsafe {
                self.ctx
                    .ClearUnorderedAccessViewFloat(t.out.as_ref().unwrap(), &[0.; 4]);
            }
        }
    }
    fn load(&self, data: &[Row; ROWS]) {
        unsafe {
            let c = &self.ctx;
            self.frame.fill(c, data);
            c.CSSetShaderResources(PARAMS, Some(std::slice::from_ref(&self.frame.view)));
            c.CSSetSamplers(0, Some(&self.filters));
            c.CSSetShaderResources(0, Some(std::slice::from_ref(&self.lattice)));
        }
    }
    /// Works out a part of one moment, from 0 to 1. `data` is the frame in which
    /// that moment was begun, so that all parts of it agree.
    fn bake(&self, data: &[Row; ROWS], slot: usize, from: f32, to: f32) {
        let mut data = *data;
        let part = |(_, h): (u32, u32)| {
            let row = |v: f32| (v.clamp(0., 1.) * h.div_ceil(8) as f32).ceil() as u32;
            [row(from), row(to) - row(from)]
        };
        let work = [
            (&self.run.bank, &self.bank[slot], BANK),
            (&self.run.silk, &self.silk[slot], SILK),
        ];
        let rows = work.map(|w| part(w.2));
        data[MAKE][2] = rows[0][0] as f32;
        data[MAKE][3] = rows[1][0] as f32;
        self.load(&data);
        let c = &self.ctx;
        for ((kernel, out, size), [_, n]) in work.into_iter().zip(rows) {
            if n == 0 {
                continue;
            }
            unsafe {
                c.CSSetShader(kernel, None);
                c.CSSetUnorderedAccessViews(0, 1, Some(&out.out), None);
                c.Dispatch(size.0.div_ceil(8), n, 1);
                c.CSSetUnorderedAccessViews(0, 1, Some(&None), None);
            }
        }
    }
    /// `slots`: the two moments that this frame lies between.
    fn simulate(&self, data: &[Row; ROWS], fluid: bool, rays: Option<[f32; 2]>, slots: [usize; 2]) {
        let [mut v, mut m] = self.now.get();
        self.load(data);
        let run = &self.run;
        let velocity = |i: usize| Some(&self.velocity[i]);
        if fluid {
            self.pass(
                &run.stir,
                [velocity(v), None, None, Some(&self.map[m])],
                &[&self.velocity[1 - v]],
            );
            v = 1 - v;
            self.pass(
                &run.split,
                [velocity(v), None, None, None],
                &[&self.diverge],
            );
            // Warm-started from the last frame, so a few sweeps are enough.
            for i in 0..8 {
                self.pass(
                    &run.relax,
                    [None, Some(&self.pressure[i & 1]), Some(&self.diverge), None],
                    &[&self.pressure[1 - (i & 1)]],
                );
            }
            self.pass(
                &run.project,
                [velocity(v), Some(&self.pressure[0]), None, None],
                &[&self.velocity[1 - v]],
            );
            v = 1 - v;
            self.pass(
                &run.carry,
                [velocity(v), None, None, Some(&self.map[m])],
                &[&self.map[1 - m]],
            );
            m = 1 - m;
        }
        self.now.set([v, m]);
        let Some(rows) = rays else {
            return;
        };
        let [a, b] = slots;
        let moments = [&self.bank[a], &self.bank[b], &self.silk[a], &self.silk[b]];
        unsafe {
            let views = moments.map(|t| t.srv.clone());
            self.ctx.CSSetShaderResources(6, Some(&views));
        }
        self.pass_to(
            &run.weave,
            [None, None, None, Some(&self.map[m])],
            &[&self.woven],
            rows,
        );
        unsafe {
            let woven = std::slice::from_ref(&self.woven.srv);
            self.ctx.CSSetShaderResources(10, Some(woven));
        }
        let stage = match (self.leaving.get(), self.hollow.get()) {
            (true, _) => &run.stage_breath,
            (_, true) => &run.stage_void,
            _ => &run.stage,
        };
        self.pass_to(
            stage,
            [None, None, velocity(v), Some(&self.map[m])],
            &[&self.stage],
            rows,
        );
        unsafe {
            self.ctx
                .CSSetShaderResources(6, Some(&[None, None, None, None, None]));
        }
        self.pass_to(
            &run.frost,
            [None, Some(&self.stage), None, None],
            &[&self.frost[1]],
            rows,
        );
        self.pass(
            &run.haze,
            [None, Some(&self.frost[1]), None, None],
            &[&self.frost[0]],
        );
    }
    /// The air takes the dye along. See `drift` in the shader.
    pub fn drift(&self, item: &[Row; ITEM], from: &Texture, to: &Texture) {
        let air = &self.velocity[self.now.get()[0]];
        unsafe {
            self.item.fill(&self.ctx, item);
            let tables = [self.frame.view.clone(), self.item.view.clone()];
            self.ctx.CSSetShaderResources(PARAMS, Some(&tables));
            self.ctx.CSSetSamplers(0, Some(&self.filters));
            self.ctx
                .CSSetShaderResources(0, Some(std::slice::from_ref(&self.lattice)));
        }
        self.pass(&self.run.drift, [Some(air), Some(from), None, None], &[to]);
    }
    fn faces(&self, shader: &ID3D11PixelShader, list: &[(ViewRef, [Row; ITEM])]) {
        for (view, item) in list {
            unsafe {
                self.ctx
                    .PSSetShaderResources(5, Some(std::slice::from_ref(view)));
            }
            self.draw(shader, *item);
        }
    }
    pub fn shed(
        &self,
        dye: &Texture,
        size: (u32, u32),
        list: &[(ViewRef, [Row; ITEM])],
    ) -> Result<()> {
        self.begin(&dye.tex, POINT::default(), size, None)?;
        unsafe {
            self.ctx.OMSetBlendState(&self.blend, None, u32::MAX);
        }
        self.faces(&self.flight[0], list);
        self.end();
        Ok(())
    }
    /// All of a flight: the smoke in the air, and over it what is still whole.
    pub fn plume(
        &self,
        (tex, at): (&ID3D11Texture2D, POINT),
        size: (u32, u32),
        dye: &Texture,
        air: &[Row; ITEM],
        list: &[(ViewRef, [Row; ITEM])],
        veil: bool,
    ) -> Result<()> {
        let kind = if veil { 2 } else { 0 };
        self.begin(tex, at, size, None)?;
        unsafe {
            self.ctx
                .PSSetShaderResources(1, Some(std::slice::from_ref(&dye.srv)));
            if veil {
                let air = &self.velocity[self.now.get()[0]].srv;
                self.ctx
                    .PSSetShaderResources(3, Some(std::slice::from_ref(air)));
            }
        }
        // Draws over whatever was there, also where there is nothing.
        self.draw(&self.flight[1 + kind], *air);
        unsafe {
            self.ctx.OMSetBlendState(&self.blend, None, u32::MAX);
        }
        self.faces(&self.flight[2 + kind], list);
        self.end();
        Ok(())
    }
    /// Something painted elsewhere, premultiplied, that never changes.
    pub fn picture(&self, pixels: &[u32], size: (u32, u32)) -> Result<ViewRef> {
        self.upload(pixels, size, DXGI_FORMAT_B8G8R8A8_UNORM)
    }
    fn upload(&self, pixels: &[u32], (w, h): (u32, u32), format: DXGI_FORMAT) -> Result<ViewRef> {
        ensure!(pixels.len() == (w * h) as usize && w > 0, "picture");
        let (mut tex, mut view) = (None, None);
        unsafe {
            self.dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: pixels.as_ptr().cast(),
                    SysMemPitch: w * 4,
                    ..Default::default()
                }),
                Some(&mut tex),
            )?;
            self.dev
                .CreateShaderResourceView(&tex.unwrap(), None, Some(&mut view))?;
        }
        Ok(view)
    }
    fn target(&self, tex: &ID3D11Texture2D) -> Result<Target> {
        let mut view = None;
        unsafe {
            self.dev
                .CreateRenderTargetView(tex, None, Some(&mut view))?
        };
        Ok(view.unwrap())
    }
    /// `part` is what may be drawn on, relative to the target.
    fn begin(
        &self,
        tex: &ID3D11Texture2D,
        at: POINT,
        size: (u32, u32),
        part: Option<RECT>,
    ) -> Result<()> {
        let part = part.unwrap_or(RECT {
            right: size.0 as i32,
            bottom: size.1 as i32,
            ..Default::default()
        });
        let view = self.target(tex)?;
        let views = [
            self.lattice.clone(),
            None,
            self.stage.srv.clone(),
            self.frost[0].srv.clone(),
            self.map[self.now.get()[1]].srv.clone(),
        ];
        let tables = [self.frame.view.clone(), self.item.view.clone()];
        unsafe {
            let c = &self.ctx;
            c.OMSetRenderTargets(Some(&[Some(view)]), None);
            c.OMSetBlendState(None, None, u32::MAX);
            c.RSSetState(&self.solid);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: at.x as f32,
                TopLeftY: at.y as f32,
                Width: size.0 as f32,
                Height: size.1 as f32,
                MinDepth: 0.,
                MaxDepth: 1.,
            }]));
            c.RSSetScissorRects(Some(&[RECT {
                left: at.x + part.left,
                top: at.y + part.top,
                right: at.x + part.right,
                bottom: at.y + part.bottom,
            }]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.VSSetShader(&self.cover, None);
            c.VSSetShaderResources(PARAMS, Some(&tables));
            c.PSSetShaderResources(PARAMS, Some(&tables));
            c.PSSetSamplers(0, Some(&self.filters));
            c.PSSetShaderResources(0, Some(&views));
            c.PSSetShaderResources(10, Some(std::slice::from_ref(&self.woven.srv)));
        }
        Ok(())
    }
    fn draw(&self, shader: &ID3D11PixelShader, item: [Row; ITEM]) {
        unsafe {
            let c = &self.ctx;
            self.item.fill(c, &item);
            c.PSSetShader(shader, None);
            c.Draw(4, 0);
        }
    }
    fn end(&self) {
        unsafe {
            self.ctx.OMSetRenderTargets(Some(&[None]), None);
            self.ctx
                .PSSetShaderResources(0, Some(&[const { None }; 11]));
        }
    }
}

// A critically damped response with an exact solution for any time step.
// A new destination preserves both the current shape and its velocity.
#[derive(Default, Clone, Copy)]
pub struct Drift {
    pub value: f32,
    pub velocity: f32,
}
impl Drift {
    pub fn sample(&mut self, target: f32, dt: f32, rate: f32, snap: bool) -> f32 {
        if snap {
            self.value = target;
            self.velocity = 0.;
        } else {
            let d = self.value - target;
            let v = self.velocity + rate * d;
            let decay = (-rate * dt).exp();
            self.value = target + (d + v * dt) * decay;
            self.velocity = (self.velocity - rate * v * dt) * decay;
        }
        self.value
    }
}

/// A region where the smoke should be dense. Coordinates are desktop pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plate {
    pub area: [f32; 4],
    pub radius: f32,
    pub density: f32,
    pub shown: bool,
    pub hot: bool,
    /// Changes its shape in sight instead of being there at once.
    pub morph: bool,
    /// Smoke while nobody is near, mist when the hand comes, solid under it.
    pub airy: bool,
    /// The hand has hold of it, and this is how much of it there is.
    pub pulled: Option<f32>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Mass {
    side: [Drift; 4],
    pub reveal: Drift,
    heat: Drift,
    /// 0 smoke, 1 solid.
    firm: Drift,
    airy: bool,
    radius: f32,
    density: f32,
    wait: f32,
    placed: bool,
    /// Light inside of a panel instead of a body. It only fades.
    plain: bool,
    /// How fast it comes and goes. Nothing here means that it just drifts in.
    pace: [f32; 2],
    /// It was asked for, the last time somebody said anything about it.
    here: bool,
    /// It leaves with the wind. Otherwise it is on its way in.
    pub gone: bool,
    /// The side the wind blew to when it set out. Later changes would show.
    pub wind: f32,
    /// No two of them move alike.
    seed: f32,
    halo: Halo,
}
/// The light on the rim of a panel. It travels along the edge, never across.
#[derive(Clone, Copy, Default)]
struct Halo {
    /// Way around the rim, clockwise from the top left, where all of it is 1.
    at: Drift,
    power: Drift,
    placed: bool,
}
/// How strong the light is that nobody is near.
const REST: f32 = 0.46;
/// From how far away, in layout units, a panel notices the hand.
const SENSE: f32 = 150.;
/// Smoke gathers from further away, so that it is solid before the hand is there.
const GATHER: [f32; 2] = [36., 300.];
/// Where the light comes from, in desktop pixels.
#[derive(Clone, Copy)]
pub(super) struct Lamp {
    pub sun: [f32; 2],
    pub hand: Option<[f32; 2]>,
    pub time: f32,
    pub scale: f32,
}
struct Rim {
    mid: [f32; 2],
    core: [f32; 2],
    r: f32,
}
impl Rim {
    fn new([l, t, r, b]: [f32; 4], radius: f32) -> Self {
        let half = [(r - l).max(1.) * 0.5, (b - t).max(1.) * 0.5];
        let r_ = radius.clamp(0.5, half[0].min(half[1]));
        Self {
            mid: [(l + r) * 0.5, (t + b) * 0.5],
            core: half.map(|h| h - r_),
            r: r_,
        }
    }
    /// Lengths of a horizontal side, a corner and a vertical side.
    fn parts(&self) -> [f32; 3] {
        let bend = self.r * std::f32::consts::FRAC_PI_2;
        [2. * self.core[0], bend, 2. * self.core[1]]
    }
    fn length(&self) -> f32 {
        let [a, c, b] = self.parts();
        2. * (a + b) + 4. * c
    }
    /// The nearest point of the rim, as a way around it.
    fn locate(&self, p: [f32; 2]) -> f32 {
        let q = [p[0] - self.mid[0], p[1] - self.mid[1]];
        let [cx, cy] = self.core;
        let c = [q[0].clamp(-cx, cx), q[1].clamp(-cy, cy)];
        let mut n = [q[0] - c[0], q[1] - c[1]];
        if n[0].abs() + n[1].abs() < 1e-3 {
            // Deep inside: straight out through the nearest side.
            n = if cx - q[0].abs() < cy - q[1].abs() {
                [q[0].signum(), 0.]
            } else {
                [0., q[1].signum()]
            };
        }
        let [a, bend, b] = self.parts();
        // Clockwise angle of the normal, 0 on the top side.
        let turn = n[0].atan2(-n[1]).rem_euclid(std::f32::consts::TAU);
        let side = (turn / std::f32::consts::FRAC_PI_2).min(3.9999);
        let (k, f) = (side.floor(), side.fract());
        let before = [0., a + bend, a + 2. * bend + b, 2. * a + 3. * bend + b][k as usize];
        let along = [c[0] + cx, c[1] + cy, cx - c[0], cy - c[1]][k as usize];
        // On a straight side the normal points one way, in a corner it turns.
        let long = [a, b, a, b][k as usize];
        let way = if f < 1e-4 { along } else { long + f * bend };
        ((before + way) / self.length()).rem_euclid(1.)
    }
    /// A point of the rim and the direction in which the way goes on.
    fn at(&self, way: f32) -> [f32; 4] {
        let [a, bend, b] = self.parts();
        let [cx, cy] = self.core;
        let mut s = way.rem_euclid(1.) * self.length();
        for k in 0..4 {
            let long = [a, b, a, b][k];
            // The corner at the end of this side, and the side's direction.
            let (x, y) = [(cx, -cy), (cx, cy), (-cx, cy), (-cx, -cy)][k];
            let (dx, dy) = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)][k];
            let f = if s < long {
                (s - long, 0.)
            } else if s < long + bend || k == 3 {
                (0., (s - long) / self.r)
            } else {
                s -= long + bend;
                continue;
            };
            let (sin, cos) = f.1.sin_cos();
            // The normal of a side is its direction turned to the left.
            let n = [dy * cos + dx * sin, -dx * cos + dy * sin];
            return [
                self.mid[0] + x + dx * f.0 + n[0] * self.r,
                self.mid[1] + y + dy * f.0 + n[1] * self.r,
                -n[1],
                n[0],
            ];
        }
        unreachable!()
    }
}
thread_local! {
    static ROLL: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
    static SIDE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.) };
}
/// Lets the next panels be others than the ones after the last start.
pub(super) fn shuffle(seed: u32) {
    ROLL.set(seed | 1);
}
pub fn roll() -> f32 {
    let mut x = ROLL.get();
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    ROLL.set(x);
    (x >> 12) as f32 / 1048576. * 37.
}
impl Mass {
    pub fn after(wait: f32) -> Self {
        Self {
            wait,
            ..Default::default()
        }
    }
    pub fn brisk() -> Self {
        Self {
            pace: [9., 5.6],
            ..Default::default()
        }
    }
    /// A small panel that has to be there as soon as the hand is.
    pub fn quick() -> Self {
        Self {
            pace: [20., 12.],
            ..Default::default()
        }
    }
    /// The light on what the hand is on.
    pub fn glint() -> Self {
        Self {
            plain: true,
            pace: [30., 13.],
            ..Default::default()
        }
    }
    /// A moment on its way, for a picture.
    pub fn at(mut self, reveal: f32, gone: bool, seed: f32) -> Self {
        self.reveal.value = reveal;
        self.gone = gone;
        self.seed = seed;
        self
    }
    pub fn follow(&mut self, p: &Plate, dt: f32, snap: bool) {
        self.wait -= dt;
        if p.shown != self.here {
            self.here = p.shown;
            // Called back halfway, the same smoke returns the way it went.
            if !(0.03..0.97).contains(&self.reveal.value) {
                self.gone = !p.shown;
                self.seed = roll();
                self.wind = SIDE.get();
            }
        }
        let jump = (0..4).any(|i| (self.side[i].value - p.area[i]).abs() > 1.) && !p.morph;
        let fresh = !self.placed || p.morph && self.reveal.value < 0.03;
        if p.shown && (jump || fresh) {
            // Never drag a panel across the screen under its own text.
            let far = (self.side[0].value - p.area[0]).abs() > 90.
                || (self.side[1].value - p.area[1]).abs() > 90.;
            for (s, v) in self.side.iter_mut().zip(p.area) {
                *s = Drift {
                    value: v,
                    velocity: 0.,
                };
            }
            if jump && self.placed && far {
                self.reveal = Default::default();
            }
            self.placed = true;
        }
        if p.shown {
            for (i, (s, v)) in self.side.iter_mut().zip(p.area).enumerate() {
                // The leading edge arrives first, the trailing edge follows.
                let lead = (v - s.value > 0.) == (i > 1);
                s.sample(v, dt, if lead { 34. } else { 21. }, snap);
            }
            self.radius = p.radius;
            self.density = p.density;
            self.airy = p.airy;
        }
        let shown = p.shown && self.wait <= 0.;
        let pace = if self.pace[0] > 0. {
            self.pace
        } else {
            [7.5, 11.]
        };
        let (target, rate) = match p.pulled.filter(|_| shown) {
            // As close to the hand as smoke can be.
            Some(k) => (k.clamp(0., 1.), 19.),
            None => (shown as u8 as f32, pace[usize::from(!shown)]),
        };
        self.reveal.sample(target, dt, rate, snap);
        if (self.reveal.value - target).abs() < 0.0015 {
            self.reveal = Drift {
                value: target,
                velocity: 0.,
            };
        }
        self.heat.sample(p.hot as u8 as f32, dt, 16., snap);
    }
    /// Moves the light on the rim: to the hand when it is near, and otherwise
    /// to the side that faces the lamp of the room. `most` is its full power.
    pub fn shine(&mut self, lamp: &Lamp, seed: f32, most: f32, dt: f32, snap: bool) {
        if !self.placed {
            return;
        }
        let area = self.side.map(|s| s.value);
        let rim = Rim::new(area, self.radius);
        let ease = |k: f32| k * k * (3. - 2. * k);
        let away = lamp.hand.map(|[x, y]| {
            let dx = (area[0] - x).max(x - area[2]).max(0.);
            let dy = (area[1] - y).max(y - area[3]).max(0.);
            dx.hypot(dy) / lamp.scale
        });
        let near = away.map_or(0., |d| ease(1. - (d / SENSE).min(1.)));
        // Who wants less motion gets a body that stays as it is.
        let firm = if !self.airy || snap {
            1.
        } else {
            let far = |d: f32| ((d - GATHER[0]) / (GATHER[1] - GATHER[0])).clamp(0., 1.);
            away.map_or(0., |d| ease(1. - far(d)))
                .max(self.heat.value.min(1.))
        };
        // It gathers at once and takes its time to come apart.
        let rate = if firm > self.firm.value { 11. } else { 2.2 };
        self.firm.sample(firm, dt, rate, snap || !self.halo.placed);
        let goal = match lamp.hand.filter(|_| near > 0.02) {
            Some(hand) => rim.locate(hand),
            None => {
                // It never quite stands still, like everything made of air.
                let sway = (lamp.time * 0.24 + seed).sin() * 22. * lamp.scale;
                rim.locate(lamp.sun) + sway / rim.length()
            }
        };
        let h = &mut self.halo;
        let snap = snap || !h.placed;
        // The short way around.
        let turn = (goal - h.at.value + 0.5).rem_euclid(1.) - 0.5;
        let goal = h.at.value + turn;
        h.at.sample(goal, dt, 7.5, snap);
        h.at.value = h.at.value.rem_euclid(1.);
        let want = (REST + (1. - REST) * near.max(self.heat.value * 0.7)) * most;
        h.power.sample(want, dt, 9., snap);
        h.placed = true;
    }
    /// The rows `halo` and `way` of the shader.
    fn light(&self, scale: f32) -> [Row; 2] {
        let area = self.side.map(|s| s.value);
        let rim = Rim::new(area, self.radius);
        let [x, y, dx, dy] = rim.at(self.halo.at.value);
        let power = self.halo.power.value.clamp(0., 1.);
        // On a large panel the light has further to go.
        let size = (rim.length() / scale / 420.).clamp(0.55, 2.2).sqrt();
        let reach = 34. * size * (0.62 + 0.38 * power);
        // On a small one it stays a gleam on the edge, not a bar of light.
        let thin = (area[2] - area[0]).min(area[3] - area[1]) / scale;
        let reach = reach.min(thin.max(12.) * 0.46);
        [[x, y, power, reach], [dx, dy, 1., 0.]]
    }
    pub fn sill(&self) -> ([f32; 4], f32) {
        (self.side.map(|s| s.value), self.reveal.value)
    }
    /// It stands there already, give or take the push of a finger.
    pub fn close(&self, area: &[f32; 4]) -> bool {
        self.placed && (0..4).all(|i| (self.side[i].value - area[i]).abs() < 5.)
    }
    pub fn here(&self) -> bool {
        self.here
    }
    /// Moves it there at once. Whoever does this has a spring of their own.
    pub fn set(&mut self, area: [f32; 4]) {
        self.side = area.map(|value| Drift {
            value,
            velocity: 0.,
        });
    }
    pub fn settled(&self) -> bool {
        self.reveal.velocity == 0.
            && self.side.iter().all(|s| s.velocity.abs() < 2.)
            // Swaying at rest is slow enough for the calm pace.
            && self.halo.at.velocity.abs() < 0.06
            && self.halo.power.velocity.abs() < 0.06
            && self.firm.velocity.abs() < 0.04
    }
}
/// The air of the room. One wind for all of the smoke: it breathes, sends a
/// gust now and then, turns around every few minutes, and a fast hand pushes it.
#[derive(Clone, Default)]
pub(super) struct Wind {
    /// Layout units per second, to the right.
    speed: Drift,
    push: f32,
    /// How far the air has gone since the beginning.
    way: f64,
    /// 0 for a closed room, 1 for a breeze.
    pub strength: f32,
}
impl Wind {
    /// Averages out over ten minutes or so, which also keeps `way` small.
    fn breeze(t: f32) -> f32 {
        let turn = (3.4 * (t * std::f32::consts::TAU / 640. + 0.35).sin()).tanh();
        let gust = (t * 0.083 + 0.9 * (t * 0.019).sin()).sin().max(0.).powi(8);
        turn * (12. + 4. * (t * 0.13).sin() + 3. * (t * 0.31 + 1.3).sin() + 26. * gust)
    }
    /// `hand` is how fast the hand goes sideways, in layout units per second.
    fn blow(&mut self, t: f32, hand: f32, dt: f32, snap: bool) {
        self.push = (self.push * (-0.75 * dt).exp() + hand * dt * 0.05).clamp(-34., 34.);
        let goal = (Self::breeze(t) + self.push) * self.strength;
        self.speed.sample(goal, dt, 1.7, snap || self.way == 0.);
        SIDE.set(1f32.copysign(self.speed.value));
        self.way += (self.speed.value * dt) as f64;
    }
}
#[derive(Clone, Copy)]
struct Burst {
    at: [f32; 2],
    power: f32,
    rise: f32,
    age: f32,
}
type Palette = [Row; 4];
/// Black, white and the greys between them: how bright the air, the key light,
/// the fill light and the edges are, as display values. A scene has no place for
/// a hue. The second numbers are the shape of the light: centre, radius in
/// heights of the screen, and the direction it shines from (-1 for a full disc).
pub const SCENES: [[[f32; 2]; 4]; 5] = [
    // An eclipse, clear of the clock on the left.
    [[0.062, 0.655], [0.98, 0.415], [0.55, 0.250], [0.90, 2.20]],
    // The edge of a planet, right across the room.
    [
        [0.062, 0.500],
        [0.98, 2.430],
        [0.54, 1.720],
        [0.91, std::f32::consts::FRAC_PI_2],
    ],
    // A low sun, half gone in the bank.
    [[0.062, 0.440], [0.92, 0.700], [0.52, 0.225], [0.88, -1.]],
    // A new moon, lit from below.
    [[0.062, 0.640], [0.95, 0.390], [0.53, 0.285], [0.88, 5.30]],
    // A hole that light falls into. -2 instead of a direction says so.
    [[0.056, 0.650], [0.97, 0.400], [0.55, 0.128], [0.90, HOLE]],
];
const HOLE: f32 = -2.;
/// Somewhere on the screen, so that one can always take hold of the light again.
fn within(scene: usize, to: [f32; 2]) -> [f32; 2] {
    let [x, y, r, _] = SCENES[scene.min(4)].map(|v| v[1]);
    let room = if r > 0.6 {
        [[-0.32, 0.32], [-0.46, 0.13]]
    } else {
        [[0.06 - x, 0.94 - x], [0.10 - y, 0.82 - y]]
    };
    [0, 1].map(|i| to[i].clamp(room[i][0], room[i][1]))
}
fn palette(scene: usize) -> Palette {
    SCENES[scene.min(4)].map(|[v, shape]| [v * v, v * v, v * v, shape])
}
/// Something written: a picture of it and its place on the desktop, corner and
/// size.
#[derive(Clone)]
pub(super) struct Note {
    pub view: ViewRef,
    pub area: Row,
}
pub(super) const MARGIN: f32 = 30.;
/// How much further smoke may fly that comes or goes.
pub(super) const REACH: f32 = 84.;
/// Seconds in which the smoke comes out of the lamp, and goes into it.
const INHALE: f32 = 1.7;
const EXHALE: f32 = 0.95;
/// When the smoke follows the first light, and when all of that is over.
const FOLLOW: f32 = 0.8;
const MORNING: f32 = 4.2;
// Where a front of a new scene has left every screen, softness included.
const FAR: f32 = 2.8;
/// Digits currently on screen and the ones they replace.
struct Digits {
    view: ViewRef,
    area: [f32; 4],
    age: f32,
}
/// A window of some program while somebody drags it.
#[derive(Default)]
struct Held {
    /// Where it is, in pixels, as long as it is held.
    now: Option<[f32; 4]>,
    /// Where it was in the last frame.
    last: Option<[f32; 4]>,
    speed: [Drift; 2],
    firm: Drift,
    /// Seconds since it was let go of.
    rest: f32,
}
/// A panel, as the air feels it.
struct Body {
    area: [f32; 4],
    firm: Drift,
}
/// The smoke is worked out for one moment after the other, a few rows in each
/// frame, and always ahead of time. What one sees lies between two moments that
/// are complete, so no part of the picture is ever older than another.
struct Moments {
    /// When they are, and how far the wind has come by then.
    at: [[f64; 2]; 3],
    slot: [usize; 3],
    /// Seconds between them.
    span: f32,
    /// How much of the third one is there.
    done: f32,
    /// The frame in which the third one was begun.
    from: [Row; ROWS],
    /// What the smoke stands for: depth of the pool, place of the lamp.
    room: [f32; 3],
}
pub(super) struct Engine {
    pub pipe: Rc<Pipeline>,
    pub size: [f32; 2],
    pub scale: f32,
    pub playback: f32,
    pub beat: f32,
    /// Seconds of smoke shown so far. Does not advance while hidden.
    pub time: f64,
    hand: [Drift; 2],
    pulse: Drift,
    mouse: [f32; 2],
    trail: [f32; 2],
    away: bool,
    /// The hand is on another screen, where one sees this smoke in a mirror.
    pub aside: bool,
    /// From where one looks into the room, -1 to 1.
    lean: [Drift; 2],
    quiet: f32,
    stirred: f32,
    clean: bool,
    bursts: Vec<Burst>,
    source: Option<([f32; 2], f32)>,
    scene: usize,
    colours: [Palette; 2],
    wave: Option<([f32; 2], f32)>,
    next: Option<(usize, [f32; 2])>,
    pub plates: Vec<Mass>,
    pub text: Mass,
    /// Height of the cold smoke on the floor, in layout units.
    pub floor: f32,
    /// The height it is on its way to, or 0 when somebody else sets it.
    pub level: f32,
    /// How much of it draws back for a moment, because something heavy has left.
    pub relief: f32,
    tide: Drift,
    /// Panels it pours from: place on the desktop, and whether it is meant to be
    /// there.
    pub sills: Vec<([f32; 4], bool)>,
    /// What the air goes around: the strip, then the panels. Air is slow, so it
    /// neither jumps aside for a panel nor falls back when that is gone.
    firm: [Drift; STRIP],
    bodies: Vec<Body>,
    moments: Option<Moments>,
    me: usize,
    pub wind: Wind,
    digits: Option<Digits>,
    veil: Row,
    reset: bool,
    count: u32,
    /// How much of the smoke is there, and whether it comes or goes.
    pub breath: f32,
    pub inhales: bool,
    /// Seconds since the first light of the day, while that goes on.
    dawn: Option<f32>,
    /// How far the light of each scene has been carried from its place, in parts of
    /// the screen, and where the one that shines is on its way there.
    carried: [[f32; 2]; SCENES.len()],
    shift: [Drift; 2],
    /// From the hand that holds the light to its middle.
    grip: Option<[f32; 2]>,
    warm: Drift,
    held: Held,
    /// Whether the next step looks through the smoke again, or keeps the last view.
    pub rays: bool,
    /// The rows of the screen that the next step is for, if not all of them.
    pub rows: Option<[i32; 2]>,
}
impl Engine {
    pub fn new(pipe: Rc<Pipeline>, size: [f32; 2], scale: f32, scene: usize) -> Self {
        let since = std::time::SystemTime::UNIX_EPOCH.elapsed();
        shuffle(since.map_or(1, |t| t.subsec_nanos()));
        let colours = [palette(scene); 2];
        pipe.clear_flow();
        if colours[0][3][3] == HOLE {
            let _ = pipe.rehearse_hole();
        }
        Self {
            size,
            scale,
            playback: 0.,
            beat: 0.,
            time: 3.,
            hand: [Drift {
                value: -1.,
                velocity: 0.,
            }; 2],
            pulse: Default::default(),
            mouse: [-1.; 2],
            trail: [-1.; 2],
            away: false,
            aside: false,
            lean: Default::default(),
            quiet: 100.,
            stirred: 100.,
            clean: true,
            bursts: vec![],
            source: None,
            scene,
            colours,
            wave: None,
            next: None,
            plates: vec![],
            text: Mass::after(0.2),
            floor: 0.,
            level: 0.,
            relief: 0.,
            tide: Drift::default(),
            sills: vec![],
            firm: Default::default(),
            bodies: vec![],
            moments: None,
            me: {
                let me = pipe.owner.get() + 1;
                pipe.owner.set(me);
                me
            },
            pipe,
            wind: Wind {
                strength: 1.,
                ..Default::default()
            },
            digits: None,
            veil: [0.5, -3., 1., 1.],
            reset: true,
            count: 0,
            breath: 1.,
            inhales: true,
            dawn: None,
            carried: Default::default(),
            shift: Default::default(),
            grip: None,
            warm: Drift::default(),
            held: Held {
                rest: 100.,
                ..Default::default()
            },
            rays: true,
            rows: None,
        }
    }
    /// The hand has left the desktop, so every light goes home.
    pub fn leave(&mut self) {
        self.away = true;
        self.stirred = self.stirred.min(3.);
    }
    /// Night, and then the first light. The smoke follows it.
    pub fn ignite(&mut self) {
        (self.dawn, self.breath, self.inhales) = (Some(0.001), 0., true);
    }
    /// The shape of the light where it is now: centre, radius, direction.
    fn light(&self) -> [f32; 4] {
        let [x, y, r, way] = SCENES[self.scene.min(4)].map(|v| v[1]);
        // A sun rises.
        let low = match self.dawn {
            Some(t) if way == -1. => {
                let k = (1. - t / (MORNING - 0.8)).max(0.);
                0.42 * k * k * k
            }
            _ => 0.,
        };
        [
            x + self.shift[0].value,
            y + self.shift[1].value + low,
            r,
            way,
        ]
    }
    /// Whether a hand at this place, from 0 to 1, is on the light.
    pub fn shines(&self, [x, y]: [f32; 2]) -> bool {
        let [cx, cy, r, way] = self.light();
        let far = ((x - cx) * self.size[0] / self.size[1]).hypot(y - cy);
        match r {
            _ if way == HOLE => far < 2.4 * r,
            // Only the edge of a planet can be seen.
            0.6.. => (far - r).abs() < 0.035,
            _ => far < r + 0.03,
        }
    }
    pub fn grab(&mut self, at: [f32; 2]) -> bool {
        if self.wave.is_some() || self.dawn.is_some() || !self.shines(at) {
            return false;
        }
        let l = self.light();
        self.grip = Some([l[0] - at[0], l[1] - at[1]]);
        true
    }
    /// It is heavy: it follows the hand, but not at once.
    pub fn haul(&mut self, at: [f32; 2]) {
        let Some(grip) = self.grip else { return };
        let home = SCENES[self.scene.min(4)].map(|v| v[1]);
        self.settle_light([0, 1].map(|i| at[i] + grip[i] - home[i]));
    }
    fn settle_light(&mut self, to: [f32; 2]) {
        self.carried[self.scene.min(4)] = within(self.scene, to);
        self.stirred = 0.;
    }
    pub fn carried(&mut self, to: [[f32; 2]; SCENES.len()]) {
        self.carried = std::array::from_fn(|i| within(i, to[i]));
    }
    /// It glides on for a little, and close to its own place it goes home. Returns
    /// where all of them are.
    pub fn drop_light(&mut self, home: bool) -> [[f32; 2]; SCENES.len()] {
        if self.grip.take().is_some() {
            let to = [0, 1].map(|i| self.shift[i].value + self.shift[i].velocity * 0.22);
            self.settle_light(if home || to[0].hypot(to[1]) < 0.03 {
                [0.; 2]
            } else {
                to
            });
        }
        self.carried
    }
    /// A window that is dragged over the desktop, in pixels, or none any more.
    pub fn tow(&mut self, area: Option<[f32; 4]>) {
        if area.is_none() && self.held.now.is_some() {
            self.held.rest = 0.;
        }
        self.held.now = area;
    }
    /// Somebody drags a window, or the air has not come to rest after that.
    pub fn towed(&self) -> bool {
        self.held.now.is_some() || self.held.rest < 3.5
    }
    /// How fast the window goes, and what the air feels of it.
    fn drag(&mut self, dt: f32, snap: bool) -> [Row; 2] {
        let h = &mut self.held;
        h.rest += dt;
        let mut speed = [0.; 2];
        if let (Some(now), Some(last)) = (h.now, h.last)
            && dt > 0.
        {
            for i in 0..2 {
                let way = (now[i] + now[i + 2] - last[i] - last[i + 2]) * 0.5;
                speed[i] = (way / self.size[i] / dt).clamp(-3., 3.);
            }
        }
        h.last = h.now.or(h.last.filter(|_| h.firm.value > 0.01));
        for (s, to) in h.speed.iter_mut().zip(speed) {
            s.sample(to, dt, 34., snap);
        }
        let here = h.now.is_some() as u8 as f32;
        h.firm
            .sample(here, dt, if here > 0. { 16. } else { 6. }, snap);
        let [x, y] = [h.speed[0].value, h.speed[1].value];
        let fast = (x * self.size[0] / self.size[1]).hypot(y);
        if h.now.is_some() && fast > 0.01 {
            self.stirred = 0.;
        }
        let firm = h.firm.value.clamp(0., 1.);
        let Some(area) = h.last.filter(|_| firm > 0.01 && !snap) else {
            return [[0.; 4]; 2];
        };
        [[x, y, firm, fast], area.map(|v| v / self.scale)]
    }
    /// The one lamp of the room, and the hand when there is one.
    pub fn lamp(&self) -> Lamp {
        let [w, h] = self.size;
        let l = self.light();
        let (sin, cos) = l[3].max(0.).sin_cos();
        let off = if l[3] < 0. { 0. } else { l[2] };
        let hand = [self.hand[0].value * w, self.hand[1].value * h];
        Lamp {
            sun: [l[0] * w + off * cos * h, (l[1] - off * sin) * h],
            hand: (!self.away && !self.aside && self.mouse[0] >= 0.).then_some(hand),
            time: self.time as f32,
            scale: self.scale,
        }
    }
    pub fn touch(&mut self, x: f32, y: f32, aside: bool) {
        self.away = false;
        if std::mem::replace(&mut self.aside, aside) != aside
            && (self.mouse[0] - x).abs().max((self.mouse[1] - y).abs()) > 0.2
        {
            // It came by another way than through this smoke.
            self.hand = [Drift {
                value: -1.,
                velocity: 0.,
            }; 2];
        }
        self.mouse = [x, y];
        self.quiet = 0.;
        self.stirred = 0.;
    }
    /// The smoke still comes or goes.
    pub fn breathes(&self) -> bool {
        self.breath != self.inhales as u8 as f32 || self.dawn.is_some()
    }
    /// A pointer is moving, or was a moment ago.
    pub fn active(&self) -> bool {
        self.quiet < 1.25
    }
    /// Something other than the slow plume is still visibly moving.
    pub fn lively(&self) -> bool {
        self.stirred < 4.5 || self.busy() || self.strip() || self.breathes()
    }
    /// The pills change, or an icon under the hand gives off smoke.
    fn strip(&self) -> bool {
        self.source.is_some() || self.plates.iter().any(|m| !m.settled())
    }
    /// How fast the whole room slides while one looks around, in pixels a second.
    pub fn slide(&self) -> f32 {
        let [x, y] = [0, 1].map(|i| self.lean[i].velocity.abs());
        (34. * x + 5. * y) * self.scale
    }
    /// Things move that may be anywhere.
    pub fn busy(&self) -> bool {
        self.wave.is_some()
            || self.playback > 0.
            || self.time < 5.
            || !self.bursts.is_empty()
            || !self.text.settled()
            || self.digits.as_ref().is_some_and(|d| d.age < 1.4)
            || self.held.now.is_some()
            || self.held.rest < 1.
            || self.grip.is_some()
            || self.shift.iter().any(|s| s.velocity.abs() > 0.002)
    }
    /// Where something moves fast: around the hand, and the strip with the smoke
    /// that rises from it. Left, top, right, bottom, or nothing when it could be
    /// everywhere. Rows as wide as the screen cost three times as much.
    pub fn band(&self) -> Option<[i32; 4]> {
        if self.breathes() {
            return None;
        }
        let hand = self.active() && self.hand[1].value >= 0.;
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        if hand {
            let [y, reach] = [self.hand[1].value * self.size[1], 210. * self.scale];
            (top, bottom) = (y - reach, y + reach);
            let [x, reach] = [self.hand[0].value * self.size[0], 330. * self.scale];
            // A fast one is somewhere else already when this is seen.
            let ahead = self.hand[0].velocity * self.size[0] / 60.;
            (left, right) = (x - reach + ahead.min(0.), x + reach + ahead.max(0.));
        }
        // What moves elsewhere can wait for the next whole picture.
        if if self.busy() {
            !hand
        } else {
            hand && self.strip()
        } {
            for m in self.plates.iter().filter(|m| m.reveal.value > 0.) {
                top = top.min(m.side[1].value - 230. * self.scale);
                bottom = bottom.max(m.side[3].value + MARGIN * self.scale);
                left = left.min(m.side[0].value - 150. * self.scale);
                right = right.max(m.side[2].value + 150. * self.scale);
            }
        }
        let [w, h] = self.size;
        let within = |v: f32, most: f32| v.clamp(0., most) as i32;
        let area = [
            within(left, w),
            within(top, h),
            within(right, w),
            within(bottom, h),
        ];
        (area[0] < area[2] && area[1] < area[3]).then_some(area)
    }
    pub fn burst(&mut self, at: [f32; 2], power: f32, rise: f32) {
        if self.bursts.len() >= 3 {
            self.bursts.remove(0);
        }
        self.bursts.push(Burst {
            at,
            power,
            rise,
            age: 0.,
        });
        self.stirred = 0.;
    }
    /// Smoke that keeps rising from one spot, such as the icon under the hand.
    pub fn emit(&mut self, source: Option<([f32; 2], f32)>) {
        self.source = source;
    }
    pub fn change(&mut self, scene: usize, from: [f32; 2]) {
        // One front at a time. The latest wish waits for the current one.
        if self.wave.is_some() {
            self.next = (scene != self.scene).then_some((scene, from));
            return;
        }
        if scene == self.scene {
            return;
        }
        self.scene = scene;
        self.grip = None;
        if SCENES[scene.min(4)][3][1] == HOLE {
            let _ = self.pipe.rehearse_hole();
        }
        self.shift = self.carried[scene.min(4)].map(|value| Drift {
            value,
            velocity: 0.,
        });
        self.colours = [self.colours[1], palette(scene)];
        if self.reset {
            // Nothing has been shown yet, so there is nothing to replace.
            self.colours[0] = self.colours[1];
            return;
        }
        self.wave = Some((from, 0.));
        self.burst(from, 900., 0.);
    }
    pub fn calm(&mut self, area: [f32; 4]) {
        let [w, h] = self.size;
        let [l, t, r, b] = area;
        self.veil = [
            (l + r) * 0.5 / w,
            (t + b) * 0.5 / h,
            w / (r - l).max(1.) * 1.35,
            h / (b - t).max(1.) * 1.05,
        ];
    }
    /// `pixels` holds previous, current and the blurred copies of both.
    pub fn digits(&mut self, pixels: &[u32], w: u32, h: u32, area: [f32; 4]) -> Result<()> {
        ensure!(pixels.len() == (w * h) as usize && w > 0, "digits");
        let view = self
            .pipe
            .upload(pixels, (w, h), DXGI_FORMAT_R8G8B8A8_UNORM)?;
        let first = self.digits.is_none();
        self.digits = Some(Digits {
            view,
            area,
            age: if first { 10. } else { 0. },
        });
        Ok(())
    }
    pub fn advance(&mut self, motion: bool, dt: f32, plates: &[Plate], clock: bool) {
        let dt = if motion { dt.clamp(0., 0.1) } else { 0. };
        let snap = !motion;
        self.time += dt as f64;
        self.quiet += dt;
        self.stirred += dt;
        self.ebb(dt, snap);
        let cut = snap || self.hand[0].value < 0. || self.mouse[0] < 0.;
        self.hand[0].sample(self.mouse[0], dt, 72., cut);
        self.hand[1].sample(self.mouse[1], dt, 72., cut);
        let pointer = [self.hand[0].value, self.hand[1].value];
        if cut {
            self.trail = pointer;
        }
        self.pulse.sample(self.beat * self.playback, dt, 26., snap);
        if let Some(t) = self.dawn {
            let next = t + dt.min(0.05);
            self.dawn = (!snap && self.inhales && next < MORNING).then_some(next);
            // The light throws the smoke that it brings along out into the room.
            if t < 1.3 && next >= 1.3 {
                let l = self.light();
                self.burst([l[0], l[1]], 2600., 0.);
            }
        }
        let first = self.time - dt as f64 <= 3.;
        let to = self.carried[self.scene.min(4)];
        let weight = if self.grip.is_some() { 13. } else { 5. };
        for (s, to) in self.shift.iter_mut().zip(to) {
            s.sample(to, dt, weight, snap || first);
        }
        self.warm
            .sample(self.grip.is_some() as u8 as f32, dt, 9., snap);
        let tow = self.drag(dt, snap);
        let light = self.light();
        self.colours[1] = palette(self.scene);
        (self.colours[1][0][3], self.colours[1][1][3]) = (light[0], light[1]);
        if self.wave.is_none() {
            self.colours[0] = self.colours[1];
        }
        // Panels gather one after another, not all in the same instant.
        while self.plates.len() < plates.len() {
            self.plates
                .push(Mass::after(0.055 * self.plates.len() as f32));
        }
        let lamp = self.lamp();
        for (i, (mass, plate)) in self.plates.iter_mut().zip(plates).enumerate() {
            mass.follow(plate, dt, snap);
            mass.shine(&lamp, i as f32 * 1.7, 1., dt, snap);
        }
        if let Some(d) = &mut self.digits {
            d.age += dt;
            let p = Plate {
                area: d.area,
                shown: clock,
                ..Default::default()
            };
            self.text.follow(&p, dt, snap);
        }
        if let Some((_, radius)) = &mut self.wave {
            let hurry = if self.next.is_some() { 2.4 } else { 1. };
            *radius += dt * hurry * (0.75 + *radius * 1.5);
            if *radius > FAR || snap {
                self.wave = None;
                self.colours[0] = self.colours[1];
            }
        }
        if self.wave.is_none()
            && let Some((scene, from)) = self.next.take()
        {
            self.change(scene, from);
        }
        for b in &mut self.bursts {
            b.age += dt;
        }
        self.bursts.retain(|b| b.age < 0.3);
        if self.source.is_some() {
            self.stirred = self.stirred.min(1.);
        }
        let fluid = motion && self.stirred < 9.;
        if !fluid && !self.clean {
            self.pipe.clear_flow();
            self.clean = true;
        }
        self.clean &= !fluid;
        let energy = if motion && self.mouse[0] >= 0. {
            (-2.6 * (self.quiet - dt).max(0.)).exp()
        } else {
            0.
        };
        let across = if cut { 0. } else { self.hand[0].velocity };
        let units = self.size[0] / self.scale;
        self.wind.blow(
            self.time as f32,
            across.clamp(-4., 4.) * units * energy,
            dt,
            snap,
        );
        let speed_of_air = self.wind.speed.value;
        let mut data = [[0f32; 4]; ROWS];
        let boot = ((self.time as f32 - 3.) / 1.5).clamp(0., 1.);
        let boot = if snap || self.dawn.is_some() {
            1.
        } else {
            boot * boot * (3. - 2. * boot)
        };
        let mut speed = [self.hand[0].velocity, self.hand[1].velocity];
        if cut {
            speed = [0.; 2];
        }
        data[0] = [
            self.time as f32,
            dt.min(1. / 28.),
            self.pulse.value.max(0.) + 0.9 * self.warm.value.max(0.),
            boot,
        ];
        let [w, h] = self.size;
        data[1] = [w, h, self.scale, w / h];
        data[2] = [
            pointer[0],
            pointer[1],
            speed[0].clamp(-5., 5.),
            speed[1].clamp(-5., 5.),
        ];
        // Light spreads, so there is some of it around these rows as well. They
        // begin where a group of the coarsest texture does.
        let group = 8. / FROST.1 as f32;
        let rows = self.rows.take().map_or([0., 1.], |rows| {
            let [top, bottom] = rows.map(|v| v as f32 / self.size[1] / group);
            let (top, bottom) = ((top - 1.).floor(), (bottom + 1.).ceil());
            [top.max(0.) * group, (bottom * group).min(1.)]
        });
        data[3] = [self.trail[0], self.trail[1], energy, rows[0]];
        self.trail = pointer;
        if let Some(([x, y], r)) = self.wave {
            data[4] = [x, y, r.max(0.001), (1. - r / FAR).max(0.)];
        }
        self.reset = false;
        data[5] = self.veil;
        data[6..10].copy_from_slice(&self.colours[0]);
        data[10..14].copy_from_slice(&self.colours[1]);
        for (row, b) in data[14..17].iter_mut().zip(&self.bursts) {
            *row = [b.at[0], b.at[1], b.power * (-15. * b.age).exp(), b.rise];
        }
        if let Some((at, power)) = self.source {
            data[17] = [at[0], at[1], power, 1.];
        }
        self.count = self.count.wrapping_add(1);
        let k = self.scale;
        data[19] = [self.floor, (self.floor > 0.) as u8 as f32, 0., 0.];
        data[22] = [
            self.wind.way as f32,
            speed_of_air,
            (speed_of_air.abs() / 30.).min(1.),
            speed_of_air / units,
        ];
        self.stand(dt, snap);
        // Heavy smoke pours from the two largest of them. It has to gather first,
        // and it goes on for a while after the panel has left.
        // A small one has none to give.
        // One that hangs high over the floor loses its smoke to the air on the way.
        let foot = self.size[1];
        let full = |b: &Body| {
            let high = (b.area[3] - b.area[1]) / k;
            let gap = (foot - b.area[3]) / k;
            ((high - 90.) / 120.).clamp(0., 1.) * ((330. - gap) / 200.).clamp(0., 1.)
        };
        let much = |b: &Body| b.firm.value * (b.area[3] - b.area[1]) / k * full(b);
        let mut tall: Vec<_> = self.bodies.iter().collect();
        tall.sort_by(|a, b| much(b).total_cmp(&much(a)));
        let third = tall.get(2).map_or(0., |b| much(b));
        for (i, b) in tall.into_iter().take(2).enumerate() {
            let own = (much(b) - third) / (0.2 * much(b)).max(1.);
            data[19][2 + i] = b.firm.value.clamp(0., 1.) * full(b) * own.clamp(0., 1.);
            data[20 + i] = b.area.map(|v| v / k);
        }
        let strip = self.plates.iter().zip(&self.firm);
        let strip = strip.map(|(m, firm)| (m.side.map(|s| s.value), firm.value));
        let panels = self.bodies.iter().map(|b| (b.area, b.firm.value));
        for (i, (area, firm)) in strip.chain(panels).take(SOLIDS).enumerate() {
            data[23 + i] = area.map(|v| v / k);
            data[33 + i / 4][i % 4] = firm.clamp(0., 1.);
        }
        // Far from all of them the air is not asked about each one.
        let (mut near, mut far) = ([f32::MAX, f32::MAX, 0., 0.], [f32::MAX, f32::MAX, 0., 0.]);
        for [l, t, r, b] in data[23..23 + SOLIDS].iter().filter(|s| s[2] - s[0] > 4.) {
            let [x, y] = [4.5 * (r - l) + 90., 4.5 * (b - t) + 90.];
            for (hull, x, y) in [(&mut near, 0., 0.), (&mut far, x, y)] {
                hull[0] = hull[0].min(l - x);
                hull[1] = hull[1].min(t - y);
                hull[2] = hull[2].max(r + x);
                hull[3] = hull[3].max(b + y);
            }
        }
        data[31] = near;
        data[32] = far;
        let [x, y] = lamp.sun.map(|v| v / k);
        // One looks around the room with the hand. It stays where one left it, so
        // that nothing has to move once the hand is still.
        for (lean, to) in self.lean.iter_mut().zip(self.mouse) {
            let to = if snap || to < 0. {
                lean.value
            } else {
                to * 2. - 1.
            };
            lean.sample(to.clamp(-1., 1.), dt, 2.6, snap);
        }
        data[36] = [x, y, self.lean[0].value, self.lean[1].value];
        data[37..].copy_from_slice(&tow);
        let (slots, mix, ways) = self.imagine(&data, dt, snap);
        self.breath = match self.inhales {
            _ if snap => self.inhales as u8 as f32,
            true if self.dawn.is_some_and(|t| t < FOLLOW) => 0.,
            true => (self.breath + dt.min(0.05) / INHALE).min(1.),
            false => (self.breath - dt.min(0.05) / EXHALE).max(0.),
        };
        data[MAKE] = [1. - self.breath, self.dawn.unwrap_or(0.), 0., 0.];
        self.pipe
            .leaving
            .set(self.breath < 1. || self.dawn.is_some());
        let hollow = self.colours.iter().any(|c| c[3][3] == HOLE);
        self.pipe.hollow.set(hollow);
        data[18] = [mix, ways[0], fluid as u8 as f32, ways[1]];
        let rays = self.rays.then_some(rows);
        self.pipe.simulate(&data, fluid, rays, slots);
    }
    /// The pool finds its level the way water does: slowly, and without a jolt.
    fn ebb(&mut self, dt: f32, snap: bool) {
        if self.level <= 0. {
            return;
        }
        self.relief *= if snap { 0. } else { (-dt / 9.).exp() };
        let to = self.level * (1. - self.relief);
        let first = self.floor == 0.;
        self.tide.sample(to, dt, 0.9, snap || first);
        self.floor = self.tide.value;
    }
    /// How much of each body the air has noticed.
    fn stand(&mut self, dt: f32, snap: bool) {
        const SLOW: f32 = 2.6;
        for (firm, m) in self.firm.iter_mut().zip(&self.plates) {
            firm.sample((m.here && m.placed) as u8 as f32, dt, SLOW, snap);
        }
        let near = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 24.);
        for (area, here) in &self.sills {
            match self.bodies.iter_mut().find(|b| near(&b.area, area)) {
                Some(b) => b.area = *area,
                None if *here => self.bodies.push(Body {
                    area: *area,
                    firm: Drift::default(),
                }),
                None => {}
            }
        }
        for b in &mut self.bodies {
            let here = self.sills.iter().any(|s| s.1 && near(&s.0, &b.area));
            b.firm.sample(here as u8 as f32, dt, SLOW, snap);
        }
        let sills = &self.sills;
        self.bodies
            .retain(|b| b.firm.value > 0.003 || sills.iter().any(|s| s.1 && near(&s.0, &b.area)));
        // The air has room for three of them. The others hardly turn it any more.
        self.bodies
            .sort_by(|a, b| b.firm.value.total_cmp(&a.firm.value));
        self.bodies.truncate(12);
    }
    /// Goes on with the next moment of the smoke. Returns the two moments that
    /// now lies between, how far it is to the second one, and their winds.
    fn imagine(&mut self, data: &[Row; ROWS], dt: f32, snap: bool) -> ([usize; 2], f32, [f32; 2]) {
        let now = self.time;
        let room = [data[19][0], data[36][0], data[36][1]];
        // A slow display gets few pictures, and each may only do a part of it.
        let span = (dt * 9.).clamp(0.24, 1.);
        let pipe = self.pipe.clone();
        let speed = self.wind.speed.value as f64;
        let way = self.wind.way;
        let begin = |time: f64| {
            let mut from = *data;
            let way = way + speed * (time - now);
            from[MAKE] = [time as f32, way as f32, 0., 0.];
            (from, [time, way])
        };
        let known = self.moments.as_ref().is_some_and(|m| {
            pipe.owner.get() == self.me
                && (if snap {
                    m.room == room
                } else {
                    (m.at[0][0] - 0.001..m.at[2][0]).contains(&now)
                })
        });
        if !known {
            pipe.owner.set(self.me);
            let next = [0., span, 2. * span].map(|t| begin(now + t as f64));
            for (i, (from, _)) in next.iter().enumerate().take(2) {
                pipe.bake(from, i, 0., 1.);
            }
            self.moments = Some(Moments {
                at: next.map(|n| n.1),
                slot: [0, 1, 2],
                span,
                done: 0.,
                from: next[2].0,
                room,
            });
        }
        let m = self.moments.as_mut().expect("made above");
        if !snap {
            if now >= m.at[1][0] {
                pipe.bake(&m.from, m.slot[2], m.done, 1.);
                m.at.rotate_left(1);
                m.slot.rotate_left(1);
                m.span = span;
                let (from, at) = begin(m.at[1][0] + span as f64);
                (m.from, m.at[2], m.done) = (from, at, 0.);
                m.room = room;
            }
            let [a, b] = [m.at[0][0], m.at[1][0]];
            let part = (((now - a) / (b - a).max(0.001)) as f32 + 0.04).min(1.);
            if part > m.done {
                pipe.bake(&m.from, m.slot[2], m.done, part);
                m.done = part;
            }
        }
        let [a, b] = [m.at[0], m.at[1]];
        let mix = (((now - a[0]) / (b[0] - a[0]).max(0.001)) as f32).clamp(0., 1.);
        ([m.slot[0], m.slot[1]], mix, [a[1] as f32, b[1] as f32])
    }
    /// Lit smoke, panels and digits, at the resolution of the target.
    /// With a `part` everything outside that rectangle stays as it is.
    pub fn sky(&self, tex: &ID3D11Texture2D, at: POINT, part: Option<RECT>) -> Result<()> {
        let size = (self.size[0] as u32, self.size[1] as u32);
        self.pipe.begin(tex, at, size, part)?;
        let origin = [at.x as f32, at.y as f32, self.size[0], self.size[1]];
        let mut item = [[0.; 4]; ITEM];
        item[0] = [0., 0., self.size[0], self.size[1]];
        item[1] = origin;
        item[3] = [1., 1., 0., 0.];
        // Nothing lies behind the sky, so it does not pay for blending.
        self.pipe.draw(self.pipe.room(), item);
        unsafe {
            self.pipe
                .ctx
                .OMSetBlendState(&self.pipe.blend, None, u32::MAX);
        }
        for (i, m) in self.plates.iter().enumerate() {
            self.plate(m, origin, [0.; 2], i as f32 * 5.3, None);
        }
        if let Some(d) = &self.digits
            && self.text.reveal.value > 0.002
        {
            let area = d.area;
            item[0] = [
                area[0],
                area[1] - 26. * self.scale,
                area[2] - area[0],
                area[3] - area[1] + 26. * self.scale,
            ];
            item[2] = Self::centre(area);
            item[3] = [0., self.text.reveal.value.min(1.), 0., 1.];
            let k = (d.age / 1.15).min(1.);
            item[4] = [0., 0., 0., k * k * (3. - 2. * k)];
            unsafe {
                self.pipe
                    .ctx
                    .PSSetShaderResources(5, Some(std::slice::from_ref(&d.view)));
            }
            self.pipe.draw(&self.pipe.glyph, item);
        }
        self.pipe.end();
        Ok(())
    }
    /// The same smoke on another screen. A factor and a shift take its
    /// pixels to the ones here.
    pub fn echo(
        &self,
        tex: &ID3D11Texture2D,
        at: POINT,
        size: [i32; 2],
        part: Option<RECT>,
        [k, left, top]: [f32; 3],
    ) -> Result<()> {
        self.pipe
            .begin(tex, at, (size[0] as u32, size[1] as u32), part)?;
        let [w, h] = size.map(|v| v as f32);
        let mut item = [[0.; 4]; ITEM];
        item[0] = [0., 0., w, h];
        item[1] = [at.x as f32, at.y as f32, w, h];
        item[3] = [k, k, left, top];
        self.pipe.draw(self.pipe.room(), item);
        self.pipe.end();
        Ok(())
    }
    /// One panel in its own window. `corner` is that window on the desktop.
    /// `ink` is what is written on the first of the masses, while that moves.
    pub fn sheet(
        &self,
        tex: &ID3D11Texture2D,
        at: POINT,
        size: (u32, u32),
        corner: [f32; 2],
        masses: &[Mass],
        ink: Option<&Note>,
    ) -> Result<()> {
        self.clear(tex, at, size)?;
        let origin = [at.x as f32, at.y as f32, size.0 as f32, size.1 as f32];
        for (i, m) in masses.iter().enumerate() {
            let ink = ink.filter(|_| i == 0);
            self.plate(m, origin, corner, 60. + i as f32 * 3.1, ink);
        }
        self.pipe.end();
        Ok(())
    }
    /// A small panel with words that belong to it. Each has its own strength.
    pub fn tag(
        &self,
        tex: &ID3D11Texture2D,
        at: POINT,
        size: (u32, u32),
        corner: [f32; 2],
        body: &Mass,
        words: &[(&Note, f32)],
    ) -> Result<()> {
        self.clear(tex, at, size)?;
        let origin = [at.x as f32, at.y as f32, size.0 as f32, size.1 as f32];
        self.plate(body, origin, corner, 26.5, None);
        let area = body.side.map(|s| s.value);
        for (note, power) in words.iter().filter(|w| w.1 > 0.002) {
            let side = 7. * self.scale;
            let mut item = [[0.; 4]; ITEM];
            item[0] = [
                area[0] - corner[0],
                area[1] - corner[1],
                area[2] - area[0],
                area[3] - area[1],
            ];
            item[1] = origin;
            item[2] = Self::centre([area[0] + side, area[1], area[2] - side, area[3]]);
            item[3] = [2. * self.scale, *power, 5. * self.scale, 0.];
            item[4] = [corner[0], corner[1], 0., 0.];
            item[7] = note.area;
            self.write(&note.view);
            self.pipe.draw(&self.pipe.letters, item);
        }
        self.pipe.end();
        Ok(())
    }
    fn write(&self, view: &ViewRef) {
        unsafe {
            self.pipe
                .ctx
                .PSSetShaderResources(5, Some(std::slice::from_ref(view)));
        }
    }
    fn clear(&self, tex: &ID3D11Texture2D, at: POINT, size: (u32, u32)) -> Result<()> {
        self.pipe.begin(tex, at, size, None)?;
        let view = self.pipe.target(tex)?;
        unsafe {
            // The atlas behind this surface may hold neighbours.
            self.pipe.ctx.cast::<ID3D11DeviceContext1>()?.ClearView(
                &view,
                &[0.; 4],
                Some(&[RECT {
                    left: at.x,
                    top: at.y,
                    right: at.x + size.0 as i32,
                    bottom: at.y + size.1 as i32,
                }]),
            );
        }
        unsafe {
            self.pipe
                .ctx
                .OMSetBlendState(&self.pipe.blend, None, u32::MAX);
        }
        Ok(())
    }
    fn centre([l, t, r, b]: [f32; 4]) -> Row {
        [(l + r) * 0.5, (t + b) * 0.5, (r - l) * 0.5, (b - t) * 0.5]
    }
    fn plate(&self, m: &Mass, origin: Row, corner: [f32; 2], seed: f32, ink: Option<&Note>) {
        if !m.placed || m.reveal.value < 0.002 {
            return;
        }
        let area = m.side.map(|s| s.value);
        let still = m.reveal.value >= 1. || m.plain;
        let pad = (MARGIN + if still { 0. } else { REACH }) * self.scale;
        let [halo, mut way] = m.light(self.scale);
        way[3] = m.seed;
        way[2] = 0.;
        if let Some(note) = ink.filter(|_| m.reveal.value < 1.) {
            self.write(&note.view);
            way[2] = 1.;
        }
        let set_out = if m.plain {
            0.
        } else {
            (1. + m.gone as u8 as f32).copysign(m.wind)
        };
        let firm = if m.airy {
            m.firm.value.clamp(0., 1.)
        } else {
            1.
        };
        let shader = if m.airy && m.density * firm < 0.60 {
            &self.pipe.condense_airy
        } else {
            &self.pipe.condense
        };
        self.pipe.draw(
            shader,
            [
                [
                    area[0] - corner[0] - pad,
                    area[1] - corner[1] - pad,
                    area[2] - area[0] + 2. * pad,
                    area[3] - area[1] + 2. * pad,
                ],
                origin,
                Self::centre(area),
                [
                    m.radius,
                    m.reveal.value.min(1.),
                    m.heat.value,
                    m.density * firm,
                ],
                [corner[0], corner[1], seed, set_out],
                halo,
                way,
                ink.map_or([0., 0., 1., 1.], |n| n.area),
            ],
        );
    }
    /// Lets the GPU catch up, so that frames without a screen do not pile up.
    pub fn settle(&self) -> Result<()> {
        unsafe { self.pipe.ctx.Flush() };
        Completion::new(&self.pipe.ctx)?.wait()
    }
    /// Offscreen copy of what the desktop would show, for previews and tests.
    pub fn picture(&self) -> Result<Vec<u32>> {
        let p = &self.pipe;
        let (w, h) = (self.size[0] as u32, self.size[1] as u32);
        let out = Texture::new(&p.dev, (w, h), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        self.sky(&out.tex, POINT::default(), None)?;
        self.read(&out)
    }
    pub fn read(&self, out: &Texture) -> Result<Vec<u32>> {
        let p = &self.pipe;
        let (w, h) = (out.desc.Width as usize, out.desc.Height as usize);
        let read = out.staging(&p.dev)?;
        let done = Completion::new(&p.ctx)?;
        let mut pixels = Vec::with_capacity(w * h);
        unsafe {
            p.ctx.CopyResource(&read, &out.tex);
            done.wait()?;
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            p.ctx.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for y in 0..h {
                let row = m.pData.cast::<u8>().add(y * m.RowPitch as usize);
                pixels.extend_from_slice(std::slice::from_raw_parts(row.cast::<u32>(), w));
            }
            p.ctx.Unmap(&read, 0);
        }
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A panel in the hand is as far along as the hand is, on the way there and back.
    /// Let go it is there, or it was never there.
    #[test]
    fn a_pulled_panel_goes_with_the_hand() {
        let mut p = Plate {
            area: [0., 0., 300., 400.],
            shown: true,
            pulled: Some(0.5),
            ..Default::default()
        };
        let mut m = Mass::default();
        let mut run = |p: &Plate, seconds: f32| {
            for _ in 0..(seconds * 60.) as usize {
                m.follow(p, 1. / 60., false);
            }
            m.reveal.value
        };
        assert!((run(&p, 0.35) - 0.5).abs() < 0.02);
        p.pulled = Some(0.2);
        assert!((run(&p, 0.35) - 0.2).abs() < 0.02);
        p.pulled = None;
        assert_eq!(run(&p, 2.), 1.);
        (p.pulled, p.shown) = (Some(0.7), false);
        assert_eq!(run(&p, 2.), 0.);
    }
    #[test]
    fn every_panel_leaves_in_its_own_way() {
        let there = Plate {
            area: [100., 100., 400., 500.],
            shown: true,
            ..Default::default()
        };
        let away = Plate {
            shown: false,
            ..there
        };
        let run = |m: &mut Mass, p: &Plate, n| (0..n).for_each(|_| m.follow(p, 1. / 60., false));
        SIDE.set(-1.);
        let mut m = Mass::brisk();
        run(&mut m, &there, 180);
        assert!(!m.gone && m.reveal.value == 1. && m.wind == -1.);
        let first = m.seed;
        run(&mut m, &away, 6);
        assert!(m.gone && m.seed != first);
        // The wind turns halfway, and somebody calls the panel back. The same
        // smoke returns the way it went.
        let (seed, side) = (m.seed, m.wind);
        SIDE.set(1.);
        run(&mut m, &there, 6);
        assert!(m.gone && m.seed == seed && m.wind == side);
        assert!(m.reveal.value > 0.03 && m.reveal.value < 0.97);
        // It is gone about a second after it was sent away.
        run(&mut m, &there, 180);
        run(&mut m, &away, 75);
        assert!(m.gone && m.wind == 1. && m.reveal.value < 0.02);
    }
    /// One test at a time on the GPU, whose queue is shared with everyone else.
    static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        GPU.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Lets the GPU catch up, so that no wait covers more than a few frames.
    fn breathe(e: &Engine, frame: usize) -> Result<()> {
        if frame % 10 == 9 {
            e.settle()?;
        }
        Ok(())
    }
    #[test]
    fn springs_agree_at_every_refresh_rate_and_never_jump_when_turned() {
        let run = |hz: f32| {
            let mut d = Drift::default();
            let mut path = vec![];
            for i in 0..(hz as usize) {
                // The goal turns around while the spring is still moving.
                let goal = if (i as f32) < hz * 0.1 { 1. } else { -0.5 };
                let before = d;
                d.sample(goal, 1. / hz, 24., false);
                assert!((d.value - before.value).abs() < 24. * 1.6 / hz);
                path.push(d.value);
            }
            path
        };
        let fine = run(960.);
        for hz in [60., 120., 240.] {
            let step = (960. / hz) as usize;
            for (i, v) in run(hz).into_iter().enumerate() {
                assert!((v - fine[(i + 1) * step - 1]).abs() < 0.002, "{hz} {i}");
            }
        }
        assert!((fine[959] + 0.5).abs() < 0.001);
    }
    #[test]
    fn plates_form_again_where_they_are_wanted() {
        let mut p = Plate {
            area: [0., 0., 100., 40.],
            shown: true,
            ..Default::default()
        };
        let mut m = Mass::default();
        m.follow(&p, 1., true);
        p.area = [800., 0., 900., 40.];
        m.follow(&p, 0.004, false);
        assert_eq!(m.side[0].value, 800.);
        assert!(m.reveal.value < 0.1);
    }
    #[test]
    fn a_moment_made_in_parts_is_the_same_moment() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let mut e = Engine::new(pipe.clone(), [960., 600.], 1., 0);
        (e.time, e.floor) = (40., 146.);
        e.advance(true, 0., &[], false);
        let m = e.moments.as_ref().unwrap();
        let whole = |t: &Texture| -> Result<Vec<u8>> {
            let read = t.staging(&pipe.dev)?;
            let done = Completion::new(&pipe.ctx)?;
            let mut out = vec![];
            unsafe {
                pipe.ctx.CopyResource(&read, &t.tex);
                done.wait()?;
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                pipe.ctx.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                let two = t.desc.Format == DXGI_FORMAT_R8G8_UNORM;
                let wide = t.desc.Width as usize * if two { 2 } else { 4 };
                for y in 0..t.desc.Height as usize {
                    let row = m.pData.cast::<u8>().add(y * m.RowPitch as usize);
                    out.extend_from_slice(std::slice::from_raw_parts(row, wide));
                }
                pipe.ctx.Unmap(&read, 0);
            }
            Ok(out)
        };
        pipe.bake(&m.from, 2, 0., 1.);
        let want = [whole(&pipe.bank[2])?, whole(&pipe.silk[2])?];
        assert!(want[0].iter().any(|v| *v > 100));
        // Something else first, so that nothing is left of it by chance.
        let mut other = m.from;
        other[MAKE][0] += 300.;
        pipe.bake(&other, 2, 0., 1.);
        assert!(whole(&pipe.bank[2])? != want[0]);
        for part in [[0., 0.013], [0.013, 0.31], [0.31, 0.311], [0.311, 1.]] {
            pipe.bake(&m.from, 2, part[0], part[1]);
        }
        assert!(whole(&pipe.bank[2])? == want[0] && whole(&pipe.silk[2])? == want[1]);
        Ok(())
    }
    /// Where the smoke that falls from a panel runs into the bank on the floor,
    /// one goes over into the other. There is no line between them.
    /// The renderer that Windows brings along belongs to no maker and does only what
    /// is written down. What it draws as well does not hang on one driver.
    #[test]
    fn every_maker_of_chips_gets_the_same_picture() -> Result<()> {
        let _gpu = alone();
        let (mut dev, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )?;
        }
        let plain = (dev.unwrap(), ctx.unwrap(), "WARP".to_owned());
        let draw = |pipe: Pipeline| -> Result<Vec<u32>> {
            let mut e = Engine::new(Rc::new(pipe), [960., 600.], 0.625, 0);
            e.floor = 73.;
            e.touch(0.62, 0.40, false);
            for i in 0..90 {
                e.advance(true, 1. / 30., &[], false);
                breathe(&e, i)?;
            }
            e.picture()
        };
        let (a, b) = (draw(Pipeline::on(plain)?)?, draw(Pipeline::new()?)?);
        let (mut sum, mut far) = (0u64, 0);
        for (a, b) in a.iter().zip(&b) {
            for shift in [0, 8, 16] {
                let off = (a >> shift & 255).abs_diff(b >> shift & 255);
                sum += off as u64;
                far += (off > 12) as usize;
            }
        }
        let n = a.len() * 3;
        let mean = sum as f64 / n as f64;
        println!("{mean:.3} mean, {far} of {n} far off");
        assert!(mean < 1.5 && far * 200 < n, "{mean:.2} {far} of {n}");
        assert!(b.iter().any(|p| p >> 8 & 255 > 200), "nothing is lit");
        Ok(())
    }
    #[test]
    fn the_chip_that_shows_the_screen_draws_it() {
        const GIB: usize = 1 << 30;
        let first = |chips: &[(bool, usize)]| {
            let by = |i: &usize| rank(chips[*i].0, chips[*i].1);
            (0..chips.len()).min_by_key(by).unwrap()
        };
        // A laptop, alone and with a screen on its large chip.
        assert_eq!(first(&[(false, 8 * GIB), (true, GIB / 8)]), 1);
        assert_eq!(first(&[(true, 8 * GIB), (true, GIB / 8)]), 1);
        // A desktop computer whose small chip has nothing plugged in.
        assert_eq!(first(&[(false, GIB / 2), (true, 12 * GIB)]), 1);
        // What is in use now stays in use.
        let (dev, ..) = device(0).unwrap();
        assert!(!outdone(&dev, 0));
        // No screen at all, as on a remote session.
        assert_eq!(first(&[(false, 12 * GIB), (false, GIB / 2)]), 1);
    }
    #[test]
    fn two_kinds_of_smoke_meet_without_an_edge() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let light = |c: u32| (c >> 8 & 255) as i32;
        let mut torn = 0;
        for (area, start) in [
            ([580., 336., 786., 556.], 40.),
            ([100., 250., 264., 414.], 40.),
            ([306., 262., 652., 554.], 90.),
        ] {
            let mut e = Engine::new(pipe.clone(), [960., 600.], 0.5, 0);
            (e.time, e.floor) = (start, 146.);
            for i in 0..360 {
                e.sills = vec![(area, true)];
                e.advance(true, 1. / 60., &[], false);
                if i < 120 || i % 24 > 0 {
                    continue;
                }
                let now = e.picture()?;
                let at = |x: usize, y: usize| light(now[y * 960 + x]);
                // How far down the edge at this pixel has come by now.
                let mut runs = vec![0u32; 960];
                for y in 380..580 {
                    let before = std::mem::replace(&mut runs, vec![0; 960]);
                    for x in 4..955 {
                        // A slope goes on to both sides, an edge is steep in one
                        // place. Dust is not longer than two pixels.
                        let step = |a: usize| (at(a, y) - at(a + 1, y)).abs();
                        let alone = step(x) - step(x - 1).max(step(x + 1));
                        let wide = (at(x - 3, y) - at(x + 4, y)).abs();
                        if alone.min(wide) > 4 {
                            runs[x] = 1 + before[x - 1].max(before[x]).max(before[x + 1]);
                            torn += (runs[x] > 3) as u32;
                        }
                    }
                }
            }
        }
        println!("torn: {torn}");
        assert!(torn < 60, "torn edges: {torn}");
        Ok(())
    }
    #[test]
    fn the_pool_sinks_and_comes_back_without_a_jolt() -> Result<()> {
        let _gpu = alone();
        let mut e = Engine::new(Rc::new(Pipeline::new()?), [960., 600.], 0.5, 0);
        e.level = 160.;
        e.advance(true, 1. / 60., &[], false);
        assert_eq!(e.floor, 160.);
        // Something heavy leaves.
        (e.level, e.relief) = (150., 0.3);
        let (mut low, mut last, mut most) = (e.floor, e.floor, 0f32);
        for _ in 0..60 * 60 {
            e.advance(true, 1. / 60., &[], false);
            most = most.max((e.floor - last).abs());
            (low, last) = (low.min(e.floor), e.floor);
        }
        // It is seen, no frame moves it by a pixel, and the new level stays.
        assert!((108. ..135.).contains(&low), "{low}");
        assert!(most < 0.5, "{most}");
        assert!((e.floor - 150.).abs() < 0.5, "{}", e.floor);
        Ok(())
    }
    /// Somebody opens and closes panels as fast as they can. The smoke behind
    /// them moves, but it neither leaps nor falls apart into squares.
    #[test]
    fn the_bank_holds_together_while_panels_come_and_go() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let mut e = Engine::new(pipe.clone(), [960., 600.], 1., 0);
        (e.time, e.floor) = (40., 146.);
        let places = [[250., 120., 700., 520.], [560., 160., 900., 520.]];
        let light = |c: u32| (c >> 8 & 255) as i32;
        let mut panels = [Mass::brisk(); 2];
        let mut last: Option<Vec<u32>> = None;
        let (mut on, mut off, mut leap) = ([0f64; 2], [0f64; 2], 0f64);
        for i in 0..240 {
            // Six times a second, one panel and then the other.
            let open = (i / 10) % 2 == 0;
            let which = (i / 40) % 2;
            for (n, m) in panels.iter_mut().enumerate() {
                let p = Plate {
                    area: places[n],
                    shown: open && n == which,
                    ..Default::default()
                };
                m.follow(&p, 1. / 60., false);
            }
            let sill = |(n, m): (usize, &Mass)| (places[n], m.here);
            e.sills = panels.iter().enumerate().map(sill).collect();
            e.advance(true, 1. / 60., &[], false);
            if i < 60 || i % 6 > 1 {
                continue;
            }
            let now = e.picture()?;
            let row = |y: usize| &now[y * 960..(y + 1) * 960];
            for y in (420..590).step_by(3) {
                for (x, pair) in row(y).windows(2).enumerate() {
                    let step = (light(pair[0]) - light(pair[1])).abs() as f64;
                    let sum = if x % 8 == 7 { &mut on } else { &mut off };
                    *sum = [sum[0] + step, sum[1] + 1.];
                }
            }
            if let Some(old) = last.take().filter(|_| i % 6 == 1) {
                let far = |(a, b): (&u32, &u32)| (light(*a) - light(*b)).abs() as f64;
                let rows = 400 * 960..590 * 960;
                let sum: f64 = old[rows.clone()].iter().zip(&now[rows]).map(far).sum();
                let sum = sum / (190. * 960.);
                leap = leap.max(sum);
            }
            last = Some(now);
        }
        let edges = (on[0] / on[1]) / (off[0] / off[1]);
        assert!((0.93..1.07).contains(&edges), "squares: {edges}");
        assert!(leap < 1.6, "leaps: {leap}");
        Ok(())
    }
    #[test]
    fn the_wind_turns_around_and_never_runs_away() {
        let mut w = Wind {
            strength: 1.,
            ..Default::default()
        };
        let (mut least, mut most, mut far) = (0f32, 0f32, 0f64);
        for i in 0..24 * 3600 * 3 {
            let before = w.speed.value;
            w.blow(i as f32 / 24., 0., 1. / 24., false);
            // Nobody sees it change its mind.
            assert!(i < 2 || (w.speed.value - before).abs() < 1.2);
            least = least.min(w.speed.value);
            most = most.max(w.speed.value);
            far = far.max(w.way.abs());
        }
        assert!((-52. ..-20.).contains(&least) && (20. ..52.).contains(&most));
        assert!(far < 60_000., "{far}");
        // A hand that goes by takes the air along for a while.
        let calm = Wind::breeze(100.);
        for _ in 0..20 {
            w.blow(100., 3000., 1. / 60., false);
        }
        assert!(w.push > 25. && w.push <= 34. && calm.abs() < 60.);
        w.strength = 0.;
        for _ in 0..600 {
            w.blow(100., 0., 1. / 60., false);
        }
        assert!(w.speed.value.abs() < 0.1);
    }
    #[test]
    fn the_rows_that_are_shown_are_worked_out_in_full() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let see = |rows: Option<[i32; 2]>| {
            let mut e = Engine::new(pipe.clone(), [960., 600.], 1., 0);
            (e.time, e.floor) = (40., 146.);
            e.advance(true, 0., &[], false);
            // Meanwhile the light went somewhere else.
            e.touch(480., 420., false);
            for _ in 0..30 {
                e.advance(true, 1. / 60., &[], false);
            }
            e.rows = rows;
            e.advance(true, 1. / 60., &[], false);
            assert!(e.rows.is_none());
            e.picture()
        };
        let (all, some) = (see(None)?, see(Some([300, 540]))?);
        let shown = 300 * 960..540 * 960;
        let (a, b) = (&all[shown.clone()], &some[shown]);
        let (mean, most) = difference(a, b);
        assert!(mean < 0.02 && most <= 2, "{mean} {most}");
        Ok(())
    }
    #[test]
    fn a_new_scene_replaces_every_pixel_of_the_old_one() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let start = |scene| {
            let mut e = Engine::new(pipe.clone(), [960., 600.], 1., scene);
            e.time = 40.;
            e
        };
        let still = |e: &mut Engine| {
            (e.reset, e.moments) = (true, None);
            e.advance(true, 0.0001, &[], false);
            e.picture()
        };
        let mut e = start(0);
        for _ in 0..12 {
            e.advance(true, 1. / 60., &[], false);
        }
        e.change(2, [0.05, 0.3]);
        // A second wish waits for the first front instead of cutting it short.
        e.change(3, [0.9, 0.1]);
        let mut frames = 0;
        while e.wave.is_some() {
            e.advance(true, 1. / 60., &[], false);
            breathe(&e, frames)?;
            frames += 1;
            assert!(frames < 240);
        }
        assert_eq!((e.scene, e.next.is_none()), (3, true));
        // Let the push of the click fade before comparing with a fresh start.
        for i in 0..60 * 14 {
            e.advance(true, 1. / 60., &[], false);
            breathe(&e, i)?;
        }
        let mut fresh = start(3);
        fresh.time = e.time - 0.5;
        for i in 0..30 {
            fresh.advance(true, 1. / 60., &[], false);
            breathe(&fresh, i)?;
        }
        // The wind has carried the air somewhere else by now, which is no trace
        // of the old scene.
        (fresh.time, fresh.wind) = (e.time, e.wind.clone());
        let (mean, _) = difference(&still(&mut fresh)?, &still(&mut e)?);
        assert!(mean < 0.8, "{mean}");
        Ok(())
    }
    #[test]
    fn text_stays_readable_on_the_brightest_smoke() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        // In every scene as a panel, and as a pill in the cold smoke at the bottom:
        // smoke that nobody is near, mist, and almost solid.
        let cases = [(0.5, false), (0.1, true), (0.6, true), (0.75, true)];
        for (scene, (hand, airy)) in (0..5).flat_map(|s| cases.map(|c| (s, c))) {
            let mut e = Engine::new(pipe.clone(), [960., 600.], 1., scene);
            e.time = 24.;
            // The panel lies over the thickest part of the plume.
            let (area, rows) = if airy {
                e.floor = 146.;
                ([320., 548., 860., 588.], 559..577)
            } else {
                ([320., 120., 860., 520.], 140..500)
            };
            let plate = Plate {
                area,
                radius: 24.,
                density: if airy { 0.62 } else { 0.4 },
                shown: true,
                hot: !airy,
                airy,
                ..Default::default()
            };
            for i in 0..90 {
                e.touch(0.4 + 0.004 * i as f32, hand, false);
                e.advance(true, 1. / 60., &[plate], false);
                breathe(&e, i)?;
            }
            let picture = e.picture()?;
            let channel = |c: u32| {
                let c = (c & 255) as f32 / 255.;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            let mut worst: f32 = 0.;
            for y in rows {
                for x in 340..840 {
                    let c = picture[y * 960 + x];
                    let l =
                        0.2126 * channel(c >> 16) + 0.7152 * channel(c >> 8) + 0.0722 * channel(c);
                    worst = worst.max(l);
                }
            }
            let contrast = 1.05 / (worst + 0.05);
            println!("scene {scene}, hand {hand}: white text at least {contrast:.1}:1");
            assert!(contrast >= 7., "{scene}, {hand}: {contrast}");
        }
        Ok(())
    }
    #[test]
    fn the_first_light_ends_as_the_same_room() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        for scene in [0, 2, 4] {
            let mut pictures = vec![];
            for dawn in [true, false] {
                let mut e = Engine::new(pipe.clone(), [480., 300.], 0.5, scene);
                (e.time, e.floor) = (24., 146.);
                if dawn {
                    e.ignite();
                    assert!(e.breathes() && e.lively());
                }
                for i in 0..(9.5 * 60.) as usize {
                    e.advance(true, 1. / 60., &[], false);
                    breathe(&e, i)?;
                }
                assert!(!e.breathes() && e.dawn.is_none());
                pictures.push(e.picture()?);
                assert!(pictures[0].iter().any(|c| c >> 8 & 255 > 200));
            }
            let (mean, _) = difference(&pictures[0], &pictures[1]);
            println!("scene {scene}: {mean:.2}");
            assert!(mean < 3., "{scene}: {mean}");
        }
        Ok(())
    }
    #[test]
    fn nobody_sees_the_first_light_who_wants_it_still() -> Result<()> {
        let _gpu = alone();
        let mut e = Engine::new(Rc::new(Pipeline::new()?), [480., 300.], 0.5, 0);
        e.ignite();
        e.advance(false, 1. / 60., &[], false);
        assert!(e.dawn.is_none() && !e.breathes());
        Ok(())
    }
    #[test]
    fn the_light_can_be_carried_and_finds_its_way_home() -> Result<()> {
        let _gpu = alone();
        let mut e = Engine::new(Rc::new(Pipeline::new()?), [960., 600.], 1., 0);
        let run = |e: &mut Engine, n: usize| -> Result<()> {
            for i in 0..n {
                e.advance(true, 1. / 60., &[], false);
                breathe(e, i)?;
            }
            Ok(())
        };
        run(&mut e, 2)?;
        let home = e.light();
        assert!(!e.grab([0.05, 0.9]), "there is no light");
        assert!(e.grab([home[0], home[1]]));
        // It is heavy: after one frame it is hardly on its way, after a second there.
        e.haul([home[0] - 0.3, home[1] + 0.1]);
        run(&mut e, 1)?;
        assert!((e.light()[0] - home[0]).abs() < 0.05);
        run(&mut e, 60)?;
        assert!((e.light()[0] - home[0] + 0.3).abs() < 0.01);
        assert!((e.lamp().sun[0] - e.size[0] * home[0]).abs() > 100.);
        let kept = e.drop_light(false);
        run(&mut e, 60)?;
        assert!((kept[0][0] + 0.3).abs() < 0.03 && !e.busy(), "{kept:?}");
        // Another scene has a place of its own, and this one is remembered.
        e.change(2, [0.5, 0.9]);
        assert!(!e.grab([0.05, 0.05]) && e.shift[0].value == 0.);
        run(&mut e, 200)?;
        e.change(0, [0.5, 0.9]);
        assert_eq!(e.shift[0].value, kept[0][0]);
        run(&mut e, 200)?;
        // Nobody can lose it outside the screen.
        let l = e.light();
        assert!(e.grab([l[0], l[1]]));
        e.haul([-4., 9.]);
        run(&mut e, 90)?;
        let l = e.light();
        assert!((0.05..0.95).contains(&l[0]) && (0.05..0.85).contains(&l[1]));
        // Close to its own place it goes home by itself.
        e.haul([home[0] + 0.01, home[1]]);
        run(&mut e, 90)?;
        assert_eq!(e.drop_light(false)[0], [0.; 2]);
        run(&mut e, 90)?;
        assert!((e.light()[0] - home[0]).abs() < 1e-3);
        Ok(())
    }
    #[test]
    fn a_window_takes_the_smoke_along_and_leaves_it_in_peace() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let run = |towed: bool| -> Result<Vec<u32>> {
            let mut e = Engine::new(pipe.clone(), [960., 600.], 1., 0);
            (e.time, e.floor) = (24., 146.);
            for i in 0..60 {
                let x = 8. * i as f32;
                if towed {
                    e.tow(Some([x, 330., x + 300., 560.]));
                }
                e.advance(true, 1. / 60., &[], false);
                assert_eq!(e.towed(), towed);
                breathe(&e, i)?;
            }
            let picture = e.picture()?;
            if towed {
                e.tow(None);
                for i in 0..240 {
                    e.advance(true, 1. / 60., &[], false);
                    breathe(&e, i)?;
                }
                assert!(!e.towed() && e.held.speed.iter().all(|s| s.value.abs() < 1e-3));
            }
            Ok(picture)
        };
        let (with, without) = (run(true)?, run(false)?);
        let (mean, worst) = difference(&with, &without);
        println!("a window moves the picture by {mean:.2}, at most {worst}");
        assert!(mean > 0.8 && worst > 40, "{mean} {worst}");
        Ok(())
    }
    #[test]
    fn the_time_stays_readable_wherever_the_light_is_put() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let mut worst = 0;
        for scene in 0..5 {
            for to in [[-0.52, -0.2], [-0.45, 0.02], [-0.6, 0.1]] {
                let mut e = Engine::new(pipe.clone(), [960., 600.], 1., scene);
                e.time = 24.;
                // The digits, as they stand on a small screen.
                let clock = [40., 96., 304., 214.];
                e.calm(clock);
                let mut all = [[0.; 2]; SCENES.len()];
                all[scene] = to;
                e.carried(all);
                for i in 0..90 {
                    e.advance(true, 1. / 60., &[], i == 0);
                    breathe(&e, i)?;
                }
                let picture = e.picture()?;
                // Where the time and the date are written in it.
                let digits = (112..182).flat_map(|y| (72..264).map(move |x| [x, y]));
                let date = (192..210).flat_map(|y| (104..232).map(move |x| [x, y]));
                let bright = digits
                    .chain(date)
                    .filter(|[x, y]| picture[y * 960 + x] >> 8 & 255 > 118)
                    .count();
                println!("scene {scene} at {to:?}: {bright} bright points behind the time");
                worst = worst.max(bright);
            }
        }
        assert!(worst < 60, "{worst}");
        Ok(())
    }
    #[test]
    fn stirring_leaves_no_teeth_on_the_edges() -> Result<()> {
        let _gpu = alone();
        let pipe = Rc::new(Pipeline::new()?);
        let (mut hard, mut gentle) = (vec![], vec![]);
        for scene in 0..5 {
            for (circles, count) in [(true, &mut hard), (false, &mut gentle)] {
                // As many pixels as the light has, so nothing is enlarged.
                let mut e = Engine::new(pipe.clone(), [960., 600.], 1., scene);
                e.time = 24.;
                for i in 0..240 {
                    let t = i as f32;
                    let (x, y) = if circles {
                        let r = 0.10 + 0.09 * t / 240.;
                        let (y, x) = (t * 0.16).sin_cos();
                        (0.58 + r * x, 0.50 + 1.5 * r * y)
                    } else {
                        // An idle hand wanders over the whole plume.
                        (
                            0.55 + 0.24 * (t * 0.047).sin(),
                            0.52 + 0.26 * (t * 0.071 + 1.).sin(),
                        )
                    };
                    e.touch(x, y, false);
                    e.advance(true, 1. / 60., &[], false);
                    breathe(&e, i)?;
                }
                let picture = e.picture()?;
                let at = |x: usize, y: usize| (picture[y * 960 + x] >> 8 & 255) as i32;
                // A tooth goes up and down again in every other row or column.
                let zigzag = |v: [i32; 5]| {
                    let d: [i32; 4] = std::array::from_fn(|i| v[i + 1] - v[i]);
                    d.iter().all(|d| d.abs() > 4) && d.windows(2).all(|d| d[0] * d[1] < 0)
                };
                let mut teeth = 0;
                for y in 2..598 {
                    for x in 2..958 {
                        teeth += (zigzag(std::array::from_fn(|i| at(x, y + i - 2)))
                            || zigzag(std::array::from_fn(|i| at(x + i - 2, y))))
                            as u32;
                    }
                }
                count.push(teeth);
            }
        }
        println!("teeth hard {hard:?} gentle {gentle:?}");
        // Unfiltered, the scenes have 1077 to 1485 and 451 to 1014 of them.
        assert!(hard.iter().chain(&gentle).all(|n| *n < 220));
        Ok(())
    }
    #[test]
    fn two_halves_make_the_whole_screen() -> Result<()> {
        let _gpu = alone();
        let mut e = Engine::new(Rc::new(Pipeline::new()?), [960., 600.], 1., 0);
        e.time = 24.;
        e.floor = 146.;
        let plate = Plate {
            area: [300., 280., 660., 420.],
            radius: 20.,
            density: 0.6,
            shown: true,
            ..Default::default()
        };
        for _ in 0..60 {
            e.advance(true, 1. / 60., &[plate], false);
        }
        let whole = e.picture()?;
        let out = Texture::new(&e.pipe.dev, (960, 600), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        for (top, bottom) in [(0, 330), (330, 600)] {
            let part = RECT {
                left: 0,
                top,
                right: 960,
                bottom,
            };
            e.sky(&out.tex, POINT::default(), Some(part))?;
        }
        assert!(e.read(&out)? == whole);
        Ok(())
    }
    #[test]
    fn the_light_goes_around_the_rim_and_never_across() {
        let rim = Rim::new([100., 200., 500., 300.], 20.);
        // Every point of the way lies on the rim, and is found again.
        for i in 0..400 {
            let way = i as f32 / 400.;
            let [x, y, dx, dy] = rim.at(way);
            assert!((dx.hypot(dy) - 1.).abs() < 1e-3);
            let near = rim.locate([x, y]);
            let off = (near - way + 0.5).rem_euclid(1.) - 0.5;
            assert!(off.abs() < 1e-3, "{way} {near}");
        }
        assert!(rim.at(rim.locate([300., 190.]))[1] == 200.);
        assert!(rim.at(rim.locate([300., 290.]))[1] == 300.);
        let mut m = Mass::default();
        let p = Plate {
            area: [100., 200., 500., 300.],
            radius: 20.,
            shown: true,
            ..Default::default()
        };
        m.follow(&p, 1., true);
        let mut lamp = Lamp {
            sun: [300., 0.],
            hand: None,
            time: 0.,
            scale: 1.,
        };
        m.shine(&lamp, 0., 1., 0., true);
        let rest = m.halo.power.value;
        // The hand comes to the lower edge, right below the light.
        lamp.hand = Some([300., 296.]);
        for _ in 0..240 {
            let before = m.halo.at.value;
            m.shine(&lamp, 0., 1., 1. / 120., false);
            let step = (m.halo.at.value - before + 0.5).rem_euclid(1.) - 0.5;
            assert!(step.abs() < 0.03, "{step}");
        }
        let [x, y, ..] = rim.at(m.halo.at.value);
        assert!((x - 300.).abs() < 1. && y == 300.);
        assert!(m.halo.power.value > 0.99 && rest < 0.5);
        // Without a hand it goes home and becomes quiet.
        lamp.hand = None;
        for _ in 0..240 {
            m.shine(&lamp, 0., 1., 1. / 120., false);
        }
        assert!(rim.at(m.halo.at.value)[1] == 200. && m.halo.power.value < 0.5);
        // Smoke, mist, solid: one way without a step, there and back.
        let airy = Plate { airy: true, ..p };
        m.follow(&airy, 1., true);
        for _ in 0..600 {
            m.shine(&lamp, 0., 1., 1. / 120., false);
        }
        assert!(m.firm.value < 0.01 && m.settled(), "{}", m.firm.value);
        let mut last = 0.;
        for y in (300..700).rev() {
            lamp.hand = Some([300., y as f32]);
            m.shine(&lamp, 0., 1., 1. / 120., false);
            assert!((-0.001..0.05).contains(&(m.firm.value - last)));
            last = m.firm.value;
        }
        assert!(last > 0.98, "{last}");
        lamp.hand = Some([300., 460.]);
        for _ in 0..600 {
            m.shine(&lamp, 0., 1., 1. / 120., false);
        }
        assert!((0.2..0.8).contains(&m.firm.value), "{}", m.firm.value);
        // Who wants less motion has a strip that stays solid.
        m.shine(&lamp, 0., 1., 0., true);
        assert!(m.firm.value == 1.);
        lamp.hand = None;
        // The sway alone never keeps the screen busy, not even on a small pill.
        let p = Plate {
            area: [100., 200., 198., 244.],
            ..p
        };
        m.follow(&p, 1., true);
        for i in 0..60 * 40 {
            lamp.time = i as f32 / 60.;
            m.shine(&lamp, 0., 1., 1. / 60., i == 0);
            assert!(m.settled(), "{i}");
        }
    }
    /// Mean and worst difference, in display steps, between two pictures.
    fn difference(a: &[u32], b: &[u32]) -> (f64, u32) {
        let (mut sum, mut worst) = (0u64, 0);
        for (a, b) in a.iter().zip(b) {
            for k in [0, 8, 16] {
                let d = (a >> k & 255).abs_diff(b >> k & 255);
                sum += d as u64;
                worst = worst.max(d);
            }
        }
        (sum as f64 / (a.len() * 3) as f64, worst)
    }
    /// `cargo test --release smoke_memory -- --ignored --nocapture`, with
    /// `SMOKE_VENDOR` for one of several chips.
    #[test]
    #[ignore = "prints what the driver keeps for each part"]
    fn smoke_memory() -> Result<()> {
        use windows::Win32::System::{Memory::*, ProcessStatus::*, Threading::*};
        let _gpu = alone();
        let mut last = [0.; 2];
        let mut say = |name: &str| unsafe {
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = size_of_val(&m) as u32;
            m.cb = size;
            let _ = K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                std::ptr::from_mut(&mut m).cast(),
                size,
            );
            // What is private, committed and in memory, region by region.
            let mut info = PSAPI_WORKING_SET_EX_INFORMATION::default();
            let (mut at, mut here, mut large) = (0usize, 0usize, vec![]);
            let mut r = MEMORY_BASIC_INFORMATION::default();
            while VirtualQuery(Some(at as _), &mut r, size_of_val(&r)) != 0 {
                if r.State == MEM_COMMIT {
                    let mut n = 0;
                    for page in (0..r.RegionSize).step_by(4096) {
                        info.VirtualAddress = (r.BaseAddress as usize + page) as _;
                        let size = size_of_val(&info) as u32;
                        let _ = K32QueryWorkingSetEx(
                            GetCurrentProcess(),
                            std::ptr::from_mut(&mut info).cast(),
                            size,
                        );
                        let f = info.VirtualAttributes.Flags;
                        // Valid, and not shared.
                        n += (f & 1 == 1 && f >> 15 & 1 == 0) as usize * 4096;
                    }
                    here += n;
                    if n > 700 << 10 {
                        large.push((n >> 10, r.Type.0 >> 16, r.AllocationBase as usize));
                    }
                }
                at = r.BaseAddress as usize + r.RegionSize;
            }
            let now = [m.PrivateUsage, here].map(|v| v as f64 / 1048576.);
            println!(
                "{name:>12}: private {:.1} ({:+.1})  in memory {:.1} ({:+.1}) MiB",
                now[0],
                now[0] - last[0],
                now[1],
                now[1] - last[1]
            );
            if std::env::var("SMOKE_REGIONS").is_ok() {
                println!("              {large:x?}");
                let mut heaps = [HANDLE::default(); 32];
                let n = GetProcessHeaps(&mut heaps) as usize;
                for h in &heaps[..n.min(32)] {
                    let mut e = PROCESS_HEAP_ENTRY::default();
                    // Used and free bytes, and the used blocks by size.
                    let (mut used, mut free, mut big) = (0usize, 0usize, [0usize; 4]);
                    let _ = HeapLock(*h);
                    while HeapWalk(*h, &mut e).is_ok() {
                        let size = e.cbData as usize;
                        if e.wFlags & 4 != 0 {
                            used += size;
                            let i = [4 << 10, 64 << 10, 512 << 10];
                            big[i.iter().filter(|&&v| size >= v).count()] += size >> 10;
                        } else if e.wFlags & 3 == 0 {
                            free += size;
                        }
                    }
                    let _ = HeapUnlock(*h);
                    if used + free > 1 << 20 {
                        println!(
                            "              heap {:x}: used {} KB free {} KB, by size {big:?}",
                            h.0,
                            used >> 10,
                            free >> 10
                        );
                    }
                }
            }
            last = now;
        };
        let vendor = std::env::var("SMOKE_VENDOR").ok();
        let vendor = vendor.and_then(|v| v.parse().ok()).unwrap_or(0);
        say("nothing");
        let bare = device(vendor)?;
        println!("{}", bare.2);
        say("device");
        unsafe { bare.1.Flush() };
        drop(bare);
        say("no device");
        let pipe = Rc::new(Pipeline::on(device(vendor)?)?);
        say("pipeline");
        let mut e = Engine::new(pipe.clone(), [1920., 1200.], 1.25, 0);
        for _ in 0..120 {
            e.advance(true, 1. / 60., &[], false);
        }
        unsafe { pipe.ctx.Flush() };
        say("two seconds");
        let info = [1u32, 0];
        unsafe {
            use windows::{Win32::Graphics::Dxgi::IDXGIDevice3, core::Interface};
            pipe.ctx.ClearState();
            pipe.ctx.Flush();
            pipe.dev.cast::<IDXGIDevice3>()?.Trim();
            say("trim");
            let at = std::ptr::from_ref(&info).cast();
            HeapSetInformation(None, HeapOptimizeResources, Some(at), 8)?;
            HeapCompact(GetProcessHeap()?, HEAP_FLAGS(0));
        }
        say("compact");
        drop(e);
        let dev = pipe.dev.clone();
        drop(pipe);
        say("no smoke");
        unsafe { dev.GetImmediateContext()?.Flush() };
        std::thread::sleep(std::time::Duration::from_millis(400));
        unsafe { dev.GetImmediateContext()?.Flush() };
        say("flushed");
        drop(dev);
        say("dropped");
        std::thread::sleep(std::time::Duration::from_millis(1500));
        say("later");
        let begin = std::time::Instant::now();
        let made = device(vendor)?;
        let first = begin.elapsed();
        let pipe = Pipeline::on(made)?;
        println!("device {first:?}, all {:?}", begin.elapsed());
        say("once more");
        drop(pipe);
        say("dropped");
        Ok(())
    }
    /// Takes a share of the graphics chip away for a while, so that the others see a
    /// weaker one: `BURDEN` milliseconds of work out of every sixteen.
    #[test]
    #[ignore = "keeps the graphics chip busy on purpose"]
    fn burden() -> Result<()> {
        let read = |k: &str, or: f64| {
            let v = std::env::var(k).ok();
            v.and_then(|v| v.parse().ok()).unwrap_or(or)
        };
        let (much, long) = (read("BURDEN", 6.), read("BURDEN_SECONDS", 40.));
        // 32902 is Intel, 4318 is NVIDIA.
        let pipe = Rc::new(Pipeline::on(device(read("BURDEN_VENDOR", 0.) as u32)?)?);
        let mut e = Engine::new(pipe.clone(), [1920., 1200.], 1.25, 0);
        e.floor = 146.;
        e.advance(true, 1. / 60., &[], false);
        let done = Completion::new(&pipe.ctx)?;
        let begin = std::time::Instant::now();
        let (mut busy, mut turns) = (0., 0);
        while begin.elapsed().as_secs_f64() < long {
            let turn = std::time::Instant::now();
            // One of these takes about 2.4 ms on the smallest chips.
            for _ in 0..(much / 2.4).round() as u32 {
                pipe.pass(
                    &pipe.run.stage,
                    [None, None, Some(&pipe.velocity[0]), Some(&pipe.map[0])],
                    &[&pipe.stage],
                );
            }
            unsafe { pipe.ctx.Flush() };
            done.wait()?;
            busy += turn.elapsed().as_secs_f64() * 1000.;
            turns += 1;
            std::thread::sleep(std::time::Duration::from_millis(16).saturating_sub(turn.elapsed()));
        }
        println!(
            "{}: {:.1} ms in each of {turns} turns",
            pipe.name,
            busy / turns as f64
        );
        Ok(())
    }
    /// `cargo test --release smoke_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "prints GPU time per pass, needs a quiet machine"]
    fn smoke_cost() -> Result<()> {
        let _gpu = alone();
        // `SMOKE_CHIP=8086` for Intel, whichever shows the screens.
        let chip = std::env::var("SMOKE_CHIP").ok();
        let chip = chip.and_then(|v| u32::from_str_radix(&v, 16).ok());
        let pipe = Rc::new(Pipeline::on(device(chip.unwrap_or(0))?)?);
        println!("{}", pipe.name);
        // `SMOKE_SCENE=4` for the one with the hole.
        let scene = std::env::var("SMOKE_SCENE").map_or(0, |v| v.parse().unwrap_or(0));
        let mut e = Engine::new(pipe.clone(), [1920., 1200.], 1.25, scene);
        // The room as it is on the desktop, with its bank of cold smoke.
        e.floor = 146.;
        let plates = [Plate {
            area: [100., 100., 1000., 700.],
            radius: 24.,
            density: 0.6,
            shown: true,
            ..Default::default()
        }];
        for _ in 0..90 {
            e.advance(true, 1. / 60., &plates, false);
        }
        let p = &pipe;
        let done = Completion::new(&p.ctx)?;
        let clock = |name: &str, n: u32, run: &mut dyn FnMut()| -> Result<()> {
            // An idle GPU runs slowly. Give it a moment to wake up.
            for _ in 0..n {
                run();
            }
            unsafe { p.ctx.Flush() };
            done.wait()?;
            let t = std::time::Instant::now();
            for _ in 0..n {
                run();
            }
            unsafe { p.ctx.Flush() };
            done.wait()?;
            println!(
                "{name:>9}: {:.3} ms",
                t.elapsed().as_secs_f64() * 1000. / n as f64
            );
            Ok(())
        };
        let (k, v, m) = (&p.run, &p.velocity, &p.map);
        let out = Texture::new(&p.dev, (1920, 1200), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        // Three windows that go up in smoke over all of the screen.
        let room = [0., 0., 1920., 1200.];
        let face = (vec![0xff80_8080u32; 64 * 64], (64, 64));
        let ghost = |i: usize| Ghost {
            area: [100. + 400. * i as f32, 120., 900. + 400. * i as f32, 800.],
            face: Some(face.clone()),
        };
        let list = (0..3).map(ghost).collect();
        let mut f = flight::Flight::bare(p, room, list, [900., 1180.], true)?;
        for _ in 0..24 {
            f.step(1. / 60.);
            f.blow(p, 1. / 60.)?;
        }
        let over = Texture::new(&p.dev, f.size(), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
        clock("flight", 40, &mut || {
            f.blow(p, 1. / 60.).unwrap();
            f.paint(p, &over.tex, POINT::default()).unwrap();
        })?;
        // The same screen under cold smoke, with three places in it.
        let list = (0..3).map(ghost).collect();
        let mut f = flight::Flight::bare(p, room, list, [900., 1180.], false)?;
        f.cover(1140., [900., 600.], None);
        for _ in 0..70 {
            f.step(1. / 60.);
            f.blow(p, 1. / 60.)?;
        }
        clock("veil", 40, &mut || {
            f.blow(p, 1. / 60.).unwrap();
            f.paint(p, &over.tex, POINT::default()).unwrap();
        })?;
        clock("stir", 100, &mut || {
            p.pass(&k.stir, [Some(&v[0]), None, None, Some(&m[0])], &[&v[1]])
        })?;
        clock("relax", 200, &mut || {
            p.pass(
                &k.relax,
                [None, Some(&p.pressure[0]), Some(&p.diverge), None],
                &[&p.pressure[1]],
            )
        })?;
        clock("carry", 100, &mut || {
            p.pass(&k.carry, [Some(&v[0]), None, None, Some(&m[0])], &[&m[1]])
        })?;
        let m0 = e.moments.as_ref().unwrap();
        let (from, slots) = (m0.from, m0.slot);
        clock("bank+silk", 12, &mut || p.bake(&from, slots[2], 0., 1.))?;
        unsafe {
            let views = [
                &p.bank[slots[0]],
                &p.bank[slots[1]],
                &p.silk[slots[0]],
                &p.silk[slots[1]],
            ]
            .map(|t| t.srv.clone());
            p.ctx.CSSetShaderResources(6, Some(&views));
        }
        clock("weave", 100, &mut || {
            p.pass(&k.weave, [None, None, None, Some(&m[0])], &[&p.woven])
        })?;
        unsafe {
            let woven = std::slice::from_ref(&p.woven.srv);
            p.ctx.CSSetShaderResources(10, Some(woven));
        }
        clock("stage", 100, &mut || {
            p.pass(
                &k.stage,
                [None, None, Some(&v[0]), Some(&m[0])],
                &[&p.stage],
            )
        })?;
        clock("frost", 100, &mut || {
            p.pass(&k.frost, [None, Some(&p.stage), None, None], &[&p.frost[1]])
        })?;
        clock("haze", 100, &mut || {
            p.pass(
                &k.haze,
                [None, Some(&p.frost[1]), None, None],
                &[&p.frost[0]],
            )
        })?;
        clock("sky+panel", 60, &mut || {
            e.sky(&out.tex, POINT::default(), None).unwrap()
        })?;
        // A panel of ordinary size: at rest, on its way, and almost gone.
        for reveal in [1., 0.9, 0.5, 0.2] {
            let area = [200., 200., 900., 860.];
            let mut body = Mass::brisk();
            let plate = Plate {
                area,
                radius: 25.,
                density: 0.78,
                shown: true,
                ..Default::default()
            };
            body.follow(&plate, 0., true);
            let body = body.at(reveal, false, 0.4);
            let size = (700 + 228, 660 + 228);
            let sheet = Texture::new(&p.dev, size, DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
            clock(&format!("p {reveal}"), 60, &mut || {
                let at = POINT::default();
                e.sheet(&sheet.tex, at, size, [86., 86.], &[body], None)
                    .unwrap()
            })?;
        }
        e.plates.clear();
        clock("sky", 60, &mut || {
            e.sky(&out.tex, POINT::default(), None).unwrap()
        })?;
        // What a screen costs, all of it and only what is around a hand.
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let k = h as f32 / 1080.;
            let big = Texture::new(&p.dev, (w, h), DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
            let old = (
                std::mem::replace(&mut e.size, [w as f32, h as f32]),
                e.scale,
            );
            e.scale = k;
            let (cx, cy, r) = (w as i32 / 2, h as i32 / 2, (210. * k) as i32);
            for (name, part) in [
                ("all", None),
                ("rows", Some([0, cy - r, w as i32, cy + r])),
                (
                    "patch",
                    Some([cx - r * 3 / 2, cy - r, cx + r * 3 / 2, cy + r]),
                ),
            ] {
                let part = part.map(|[left, top, right, bottom]| RECT {
                    left,
                    top,
                    right,
                    bottom,
                });
                clock(&format!("{h} {name}"), 60, &mut || {
                    e.sky(&big.tex, POINT::default(), part).unwrap()
                })?;
            }
            (e.size, e.scale) = old;
        }
        // Wound up as tightly as a hand can, which is when edges cost the most.
        let mut turn = 0.;
        let mut swirl = |e: &mut Engine| {
            turn += 0.16 * 60. / 165.;
            let (y, x) = f32::sin_cos(turn);
            e.touch(0.58 + 0.17 * x, 0.50 + 0.25 * y, false);
            e.advance(true, 1. / 165., &[], false);
        };
        for i in 0..600 {
            swirl(&mut e);
            breathe(&e, i)?;
        }
        clock("stirred", 240, &mut || swirl(&mut e))?;
        // A new scene lights up the whole screen again in every frame.
        clock("spread", 100, &mut || {
            e.wave = Some(([0.5, 0.5], 1.2));
            e.advance(true, 1. / 165., &[], false);
        })?;
        clock("sky wave", 60, &mut || {
            e.sky(&out.tex, POINT::default(), None).unwrap()
        })?;
        e.wave = None;
        for hz in [24., 60., 165.] {
            clock(&format!("sim@{hz}"), 120, &mut || {
                e.advance(true, 1. / hz, &[], false)
            })?;
        }
        Ok(())
    }
}
