//! Compile the shaders of the smoke once at build time using Windows' shader compiler.
use std::{env, ffi::CString, fs, path::PathBuf};
use windows::{
    Win32::Graphics::Direct3D::{D3D_SHADER_MACRO, Fxc::*, ID3DBlob},
    core::{PCSTR, s},
};

fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}
#[path = "src/emblem.rs"]
#[allow(dead_code)]
mod emblem;

/// Icons as a resource, in the form the linker takes. The first is the mark of Aether.
fn icon_resource(apps: usize) -> Vec<u8> {
    const LARGE: [usize; 8] = [16, 20, 24, 32, 40, 48, 64, 128];
    const SMALL: [usize; 4] = [16, 24, 32, 48];
    let mut out = vec![];
    let mut add = |kind: u16, id: u16, body: &[u8]| {
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes());
        for v in [0xffff, kind, 0xffff, id, 0, 0, 0x1010, 0, 0, 0, 0, 0u16] {
            out.extend(v.to_le_bytes());
        }
        out.extend(body);
        out.resize(out.len().next_multiple_of(4), 0);
    };
    add(0, 0, &[]);
    let mut id = 0u16;
    for which in 0..=apps {
        let sizes = if which == 0 { &LARGE[..] } else { &SMALL };
        let mut group = [0u16, 1, sizes.len() as u16].map(u16::to_le_bytes).concat();
        for &n in sizes {
            id += 1;
            let mut body = vec![];
            for v in [40, n as u32, 2 * n as u32, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
                body.extend(v.to_le_bytes());
            }
            let dots = match which {
                0 => emblem::icon(n, true),
                i => emblem::app(i - 1, n),
            };
            for row in dots.chunks_exact(n).rev() {
                for c in row {
                    // Colours are not multiplied by alpha in an icon.
                    let a = c >> 24;
                    let g = ((c & 255) * 255).checked_div(a).unwrap_or(0).min(255);
                    body.extend((a << 24 | g << 16 | g << 8 | g).to_le_bytes());
                }
            }
            // The mask of old systems, all of it opaque.
            body.resize(body.len() + n.div_ceil(32) * 4 * n, 0);
            add(3, id, &body);
            group.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            group.extend((body.len() as u32).to_le_bytes());
            group.extend(id.to_le_bytes());
        }
        add(14, which as u16 + 1, &group);
    }
    out
}
fn main() {
    println!("cargo:rerun-if-changed=src/emblem.rs");
    println!("cargo:rerun-if-changed=src/vapor.hlsl");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, apps) in [("aether-lab", 0), ("aether-shell", 0), ("aether-app", 8)] {
        let res = dir.join(format!("{name}.res"));
        fs::write(&res, icon_resource(apps)).unwrap();
        println!("cargo:rustc-link-arg-bin={name}={}", res.display());
    }
    for name in [
        "stir",
        "split",
        "relax",
        "project",
        "carry",
        "bank",
        "silk",
        "weave",
        "stage",
        "frost",
        "haze",
        "cover",
        "sky",
        "condense",
        "letters",
        "glyph",
        "stage_breath",
        "sky_breath",
        "condense_airy",
        "stage_void",
        "sky_void",
        "drift",
        "shed",
        "plume",
        "ghost",
        "plume_veil",
        "ghost_veil",
    ] {
        let model = match name {
            "cover" => s!("vs_5_0"),
            "sky" | "sky_breath" | "sky_void" | "condense" | "condense_airy" | "letters"
            | "glyph" | "shed" | "plume" | "ghost" | "plume_veil" | "ghost_veil" => {
                s!("ps_5_0")
            }
            _ => s!("cs_5_0"),
        };
        let src = fs::read("src/vapor.hlsl").unwrap();
        let mut shader = None;
        let mut messages = None;
        // The same shader once more, for while the room breathes, and for a body that
        // is coming apart. Who does neither does not pay for it.
        let (plain, define) = match name.rsplit_once('_') {
            Some((plain, "breath")) => (plain, s!("BREATH")),
            Some((plain, "airy")) => (plain, s!("AIRY")),
            Some((plain, "void")) => (plain, s!("VOID")),
            Some((plain, "veil")) => (plain, s!("VEIL")),
            _ => (name, s!("")),
        };
        let entry = CString::new(plain).unwrap();
        let macros = [
            D3D_SHADER_MACRO {
                Name: define,
                Definition: s!("1"),
            },
            D3D_SHADER_MACRO::default(),
        ];
        let macros = (plain != name).then_some(macros.as_ptr());
        let result = unsafe {
            D3DCompile(
                src.as_ptr().cast(),
                src.len(),
                s!("src/vapor.hlsl"),
                macros,
                None,
                PCSTR(entry.as_ptr().cast()),
                model,
                D3DCOMPILE_OPTIMIZATION_LEVEL3 | D3DCOMPILE_ENABLE_STRICTNESS,
                0,
                &mut shader,
                Some(&mut messages),
            )
        };
        if let Some(msg) = messages {
            println!(
                "cargo:warning={name} {}",
                String::from_utf8_lossy(bytes(&msg)).trim_end_matches('\0')
            );
        }
        result.unwrap();
        fs::write(dir.join(format!("{name}.cso")), bytes(&shader.unwrap())).unwrap();
    }
}
