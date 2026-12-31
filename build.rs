use std::{env, fs, path::PathBuf, slice};
use windows::{
    core::{s, PCSTR},
    Win32::Graphics::Direct3D::{Fxc::D3DCompile, ID3DBlob},
};
fn main() {
    println!("cargo:rerun-if-changed=src/streak.hlsl");
    let src = include_bytes!("src/streak.hlsl");
    for (entry, profile, name) in [
        (s!("vs"), s!("vs_5_0"), "vs.bin"),
        (s!("ps"), s!("ps_5_0"), "ps.bin"),
    ] {
        let mut shader = None;
        let mut err: Option<ID3DBlob> = None;
        unsafe {
            let result = D3DCompile(
                src.as_ptr().cast(),
                src.len(),
                PCSTR::null(),
                None,
                None,
                entry,
                profile,
                1 << 15,
                0,
                &mut shader,
                Some(&mut err),
            );
            if let Some(e) = err {
                println!(
                    "cargo:warning={}",
                    String::from_utf8_lossy(slice::from_raw_parts(
                        e.GetBufferPointer().cast(),
                        e.GetBufferSize()
                    ))
                );
            }
            result.expect("HLSL compilation failed");
            let shader = shader.unwrap();
            let bytes =
                slice::from_raw_parts(shader.GetBufferPointer().cast(), shader.GetBufferSize());
            fs::write(
                PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(name),
                bytes,
            )
            .unwrap();
        }
    }
}
