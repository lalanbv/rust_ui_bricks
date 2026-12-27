//! 僅接受可確定時長與插值規則的類別動畫。解析錯誤必須在建置時指出。
use super::{Result, number};
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Track {
    pub origin: [f32; 2],
    duration: f32,
    ease: [f32; 4],
    pub movement: Vec<(f32, [f32; 4])>,
    alpha: Vec<(f32, f32)>,
}

/// <summary>讀取有界的數字列表，支援空白及逗號分隔的座標。</summary>
pub fn numbers(input: &str) -> Result<Vec<f32>> {
    input
        .split([',', ' ', '\n', '\r', '\t'])
        .filter(|s| !s.is_empty())
        .map(|s| number(s.strip_suffix("px").unwrap_or(s)))
        .collect()
}

/// <summary>提取配對的大括號區段，避免將巢狀的關鍵幀宣告當作類別。</summary>
fn blocks(mut text: &str) -> Result<Vec<(&str, &str)>> {
    let mut out = vec![];
    while !text.trim().is_empty() {
        let (key, rest) = text.split_once('{').ok_or("缺少動畫區段")?;
        let mut depth = 1;
        let end = rest
            .char_indices()
            .find_map(|(i, c)| {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some(i)
            })
            .ok_or("動畫區段沒有結束")?;
        out.push((key.trim(), rest[..end].trim()));
        text = &rest[end + 1..];
    }
    Ok(out)
}

/// <summary>宣告不得重複，以免日後樣式層疊改變已驗證的軌跡。</summary>
fn properties(s: &str) -> Result<BTreeMap<&str, &str>> {
    let mut map = BTreeMap::new();
    for line in s.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, v) = line.split_once(':').ok_or("缺少動效屬性值")?;
        if map.insert(k.trim(), v.trim()).is_some() {
            return Err("重複的動效屬性".into());
        }
    }
    Ok(map)
}

/// <summary>缺少的屬性不建立關鍵幀。掃光中央的透明度節點因此不會打斷水平移動。</summary>
fn frames(body: &str, t: &mut Track) -> Result<()> {
    for (times, values) in blocks(body)? {
        let props = properties(values)?;
        for at in times.split(',') {
            let pct = match at.trim() {
                "from" => 0.,
                "to" => 1.,
                v => number(v.strip_suffix('%').ok_or("時間需為百分比")?)? / 100.,
            };
            if !(0.0..=1.).contains(&pct) {
                return Err("時間越界".into());
            }
            for (property, value) in &props {
                match *property {
                    "opacity" => {
                        let a = number(value)?;
                        if !(0.0..=1.).contains(&a) {
                            return Err("透明度越界".into());
                        }
                        t.alpha.push((pct, a));
                    }
                    "transform" => {
                        let (kind, args) = value
                            .strip_suffix(')')
                            .and_then(|v| v.split_once('('))
                            .ok_or("無效的向量變換")?;
                        let args = if kind == "rotate" {
                            args.strip_suffix("deg").ok_or("旋轉角度需使用 deg")?
                        } else {
                            args
                        };
                        let xyz = match (kind, numbers(args)?.as_slice()) {
                            ("rotate", [angle]) => [0., 0., 1., angle.to_radians()],
                            ("translateX" | "translate", [x]) => [*x, 0., 1., 0.],
                            ("translateY", [y]) => [0., *y, 1., 0.],
                            ("translate", [x, y]) => [*x, *y, 1., 0.],
                            ("scale", [s]) if *s > 0. && *s <= 16. => [0., 0., *s, 0.],
                            _ => return Err("僅支援平移、旋轉與等比縮放".into()),
                        };
                        t.movement.push((pct, xyz));
                    }
                    _ => return Err("不支援的關鍵幀屬性".into()),
                }
            }
        }
    }
    validate(&mut t.alpha)?;
    validate(&mut t.movement)?;
    if t.movement.is_empty() && t.alpha.is_empty() {
        return Err("空的動畫軌道".into());
    }
    Ok(())
}

/// <summary>按時間排序並檢查首尾、節點總量和嚴格遞增條件。</summary>
fn validate<T>(points: &mut [(f32, T)]) -> Result<()> {
    if points.is_empty() {
        return Ok(());
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if points.len() > 64
        || points[0].0 != 0.
        || points[points.len() - 1].0 != 1.
        || points.windows(2).any(|w| w[0].0 >= w[1].0)
    {
        return Err("關鍵幀應由 0% 到 100%，不得重複或超過 64 個".into());
    }
    Ok(())
}

/// <summary>限制類別動畫語法，減少動效的選擇交由原生宿主負責。</summary>
pub fn parse(text: &str) -> Result<BTreeMap<&str, Track>> {
    let rules = blocks(text)?;
    let mut defs = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (selector, body) in &rules {
        if let Some(name) = selector.strip_prefix("@keyframes ")
            && defs.insert(name.trim(), *body).is_some()
        {
            return Err("重複的關鍵幀名稱".into());
        }
    }
    for (selector, body) in rules {
        if selector.starts_with("@keyframes ") {
            continue;
        }
        if selector == "@media (prefers-reduced-motion: reduce)"
            && body.ends_with("{ animation: none !important; }")
        {
            continue;
        }
        let class = selector.strip_prefix('.').ok_or("僅支援單一類別動畫")?;
        let mut props = properties(body)?;
        let anim = props.remove("animation").ok_or("缺少動畫")?;
        let (name, tail) = anim.split_once(' ').ok_or("缺少播放週期")?;
        let (duration, tail) = tail.trim().split_once(' ').ok_or("缺少曲線")?;
        let duration = if let Some(ms) = duration.strip_suffix("ms") {
            number(ms)? / 1000.
        } else {
            number(duration.strip_suffix('s').ok_or("缺少時間單位")?)?
        };
        if !(0.1..=3600.).contains(&duration) {
            return Err("播放週期需介於 0.1 到 3600 秒".into());
        }
        let ease = match tail
            .trim()
            .strip_suffix(" infinite")
            .ok_or("僅支援循環動畫")?
            .trim()
        {
            "linear" => [0., 0., 1., 1.],
            "ease-in-out" => [0.42, 0., 0.58, 1.],
            "ease" => [0.25, 0.1, 0.25, 1.],
            v => numbers(
                v.strip_prefix("cubic-bezier(")
                    .and_then(|s| s.strip_suffix(')'))
                    .ok_or("不支援的曲線")?,
            )?
            .try_into()
            .map_err(|_| "曲線需要四個控制值")?,
        };
        if ease.iter().any(|x| !(0.0..=1.).contains(x)) {
            return Err("曲線控制值越界".into());
        }
        let origin = numbers(props.remove("transform-origin").unwrap_or("0 0"))?
            .try_into()
            .map_err(|_| "縮放中心需要兩個座標")?;
        props.remove("will-change");
        if !props.is_empty() {
            return Err("不支援的動畫設定".into());
        }
        let mut t = Track {
            origin,
            duration,
            ease,
            ..Default::default()
        };
        frames(defs.get(name).ok_or("找不到關鍵幀")?, &mut t)?;
        if out.insert(class, t).is_some() || out.len() > 16 {
            return Err("動畫類別重複或超過限制".into());
        }
    }
    Ok(out)
}

impl Track {
    /// <summary>將固定大小的資料寫成唯讀切片，播放端無須建立字典或解譯文字。</summary>
    pub fn tokens(&self) -> TokenStream {
        let Self {
            duration,
            ease,
            origin,
            movement,
            alpha,
        } = self;
        let opacity = alpha.iter().map(|(t, a)| quote! {(#t,#a)});
        let path = movement.iter().map(|(t, v)| quote! {(#t,[#(#v),*])});
        quote! {Track{duration:#duration,ease:[#(#ease),*],origin:[#(#origin),*],movement:&[#(#path),*],alpha:&[#(#opacity),*]}}
    }
}
