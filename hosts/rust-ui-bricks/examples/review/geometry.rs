//! 可選的原生排版量測。所有座標保留邏輯點，劇本即使採兩倍像素輸出也能直接比較。
use rust_ui_bricks::egui::{self, FullOutput, Rect, Shape, pos2};
use std::{
    fs::OpenOptions,
    io::{self, BufWriter, Write},
    path::Path,
};

/// <summary>保存字形排版行框與繪製裁切框，讓檢查程式能分辨文字本身越界和視窗捲動。</summary>
fn rows(out: &mut impl Write, shape: &Shape, clip: Rect, case: &str) -> io::Result<()> {
    match shape {
        Shape::Vec(group) => {
            for child in group {
                rows(out, child, clip, case)?;
            }
        }
        Shape::Text(text) if text.angle == 0. => {
            for row in &text.galley.rows {
                let label = row.text().replace(['\t', '\r', '\n'], " ");
                if !label.trim().is_empty() {
                    // 自動換行會把同行前方其他元件的寬度記成首行縮排。只從首字到末字量測，
                    // 否則同行的麵包屑和說明文字都會被錯判成相互遮蓋。
                    let mut r = row.rect().translate(text.pos.to_vec2());
                    if let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) {
                        let x = r.left();
                        r.min.x = x + first.pos.x;
                        r.max.x = x + last.pos.x + last.advance_width;
                    }
                    let kind = if text.galley.elided { "elided" } else { "line" };
                    record(out, case, kind, r, clip, &label)?;
                }
            }
        }
        Shape::Rect(boxed) if boxed.fill.a() > 0 && boxed.rect.height() >= 12. => {
            record(out, case, "box", boxed.rect, clip, "")?;
        }
        _ => {}
    }
    Ok(())
}

/// <summary>只記錄視口內有像素的項目，原框和可見框分開輸出。</summary>
fn record(
    out: &mut impl Write,
    case: &str,
    kind: &str,
    r: Rect,
    clip: Rect,
    label: &str,
) -> io::Result<()> {
    let visible = r.intersect(clip);
    if visible.is_positive() {
        writeln!(
            out,
            "{case}\t{kind}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{label}",
            r.left(),
            r.top(),
            r.right(),
            r.bottom(),
            visible.left(),
            visible.top(),
            visible.right(),
            visible.bottom()
        )?;
    }
    Ok(())
}

/// <summary>僅在明確指定量測時，將當幀畫面和輔助節點追加到新建預覽目錄，不改變原本擷取內容。</summary>
pub fn trace(dir: &Path, key: &str, [w, h]: [usize; 2], frame: &FullOutput) -> io::Result<()> {
    if std::env::var_os("BRICKS_LAYOUT_TRACE").is_none() {
        return Ok(());
    }
    let mut out = BufWriter::new(
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("geometry.tsv"))?,
    );
    let screen = Rect::from_min_max(egui::Pos2::ZERO, pos2(w as f32, h as f32));
    let case = format!("{key}\t{w}\t{h}");
    for s in &frame.shapes {
        rows(&mut out, &s.shape, s.clip_rect.intersect(screen), &case)?;
    }
    if let Some(tree) = &frame.platform_output.accesskit_update {
        use egui::accesskit::Role;
        for (_, node) in &tree.nodes {
            if matches!(
                node.role(),
                Role::Button
                    | Role::CheckBox
                    | Role::TextInput
                    | Role::Switch
                    | Role::RadioButton
                    | Role::SpinButton
                    | Role::Slider
                    | Role::Tab
                    | Role::ComboBox
            ) && let Some(b) = node.bounds()
            {
                let r = Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                );
                record(
                    &mut out,
                    &case,
                    &format!("{:?}", node.role()),
                    r,
                    screen,
                    &node
                        .label()
                        .unwrap_or_default()
                        .replace(['\t', '\n', '\r'], " "),
                )?;
            }
        }
    }
    out.flush()
}
