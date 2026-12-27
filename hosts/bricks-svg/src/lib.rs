//! Rust UI Bricks（鏽磚）原生向量編譯器。僅在建置時接觸來源 XML。
#![forbid(unsafe_code)]
use bricks_svg_core::{MAX_BYTES, Track};
use proc_macro2::{Literal, TokenStream};
use quote::quote;
use std::path::PathBuf;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// <summary>引入相對於套件根目錄的 SVG。額外的編譯期相依讓檔案變更能觸發重建。</summary>
#[proc_macro]
pub fn include_svg(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let file = syn::parse_macro_input!(input as syn::LitStr);
    match read(&file.value()) {
        Ok(model) => quote! {{
            const _: &[u8]=include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/",#file));
            use ::rust_ui_bricks::svg::{Asset,Layer,Track};
            #model
        }}
        .into(),
        Err(e) => syn::Error::new(file.span(), e.to_string())
            .to_compile_error()
            .into(),
    }
}

/// <summary>只接受大小可控的本地檔案，不載入外部圖片、樣式或字型。</summary>
fn read(file: &str) -> Result<TokenStream> {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("無套件根目錄")?);
    let path = root.join(file);
    let meta = path.symlink_metadata()?;
    if !file.ends_with(".svg")
        || !meta.is_file()
        || meta.len() > MAX_BYTES as u64
        || std::path::Path::new(file).is_absolute()
    {
        return Err("請使用 256 KiB 內的本地 SVG".into());
    }
    let model = bricks_svg_core::from_file(&path, 256).map_err(std::io::Error::other)?;
    let digest = model.sha256;
    let view = model.view_box;
    let tracks = model.tracks.iter().map(tokens);
    let mut layers = Vec::with_capacity(model.layers.len());
    for layer in model.layers {
        let png = Literal::byte_string(&layer.pixels.encode_png()?);
        let chain = layer.tracks;
        let side = layer.side;
        let range = layer.sweep;
        layers.push(quote! {Layer{png:#png,tracks:&[#(#chain),*],side:#side,sweep:[#(#range),*]}});
    }
    Ok(
        quote! {Asset{source:#file,sha256:#digest,view_box:[#(#view),*],layers:&[#(#layers),*],tracks:&[#(#tracks),*]}},
    )
}

/// <summary>將固定大小的資料寫成唯讀切片，播放端無須建立字典或解譯文字。</summary>
fn tokens(track: &Track) -> TokenStream {
    let Track {
        duration,
        ease,
        origin,
        movement,
        alpha,
    } = track;
    let opacity = alpha.iter().map(|(t, a)| quote! {(#t,#a)});
    let path = movement.iter().map(|(t, v)| quote! {(#t,[#(#v),*])});
    quote! {Track{duration:#duration,ease:[#(#ease),*],origin:[#(#origin),*],movement:&[#(#path),*],alpha:&[#(#opacity),*]}}
}
