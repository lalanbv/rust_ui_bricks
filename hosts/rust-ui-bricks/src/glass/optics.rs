//! 用同心圓角輪廓描述玻璃截面。只有取樣座標會彎曲，版面與命中幾何保持原樣。
use super::backdrop::{Backdrop, Source};
use crate::skin::Ink;
use egui::{
    Mesh, Pos2, Rect, Shape, Vec2,
    epaint::{Vertex, WHITE_UV},
    vec2,
};

/// <summary>取樣圓角和直邊的法線。內圈縮成直角時保留相同頂點數，方便逐段縫合。</summary>
fn contour(rect: Rect, radius: f32, mut point: impl FnMut(Pos2, Vec2)) {
    let centers = rect.shrink(radius);
    let corners = [
        centers.right_bottom(),
        centers.left_bottom(),
        centers.left_top(),
        centers.right_top(),
    ];
    let normals = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y];
    for i in 0..4 {
        let next = (i + 1) % 4;
        let a = normals[i];
        let b = normals[next];
        for step in 0..10 {
            let angle = step as f32 * std::f32::consts::FRAC_PI_2 / 10.;
            let normal = a * angle.cos() + b * angle.sin();
            point(corners[i] + normal * radius, normal);
        }
        // 長邊也要有中間取樣點，游標經過時反光才會停留在局部。
        for step in 0..12 {
            let p = corners[i].lerp(corners[next], step as f32 / 12.);
            point(p + b * radius, b);
        }
    }
}

/// <summary>將相鄰的等長頂點環連成三角形，最後一段接回起點。</summary>
fn stitch(mesh: &mut Mesh, start: u32) {
    let count = mesh.vertices.len() as u32 - start;
    if start == 0 {
        return;
    }
    for i in 0..count {
        let a = start + i;
        let b = start + (i + 1) % count;
        mesh.add_triangle(a - count, b - count, a);
        mesh.add_triangle(a, b - count, b);
    }
}

/// <summary>在靠近邊界的窄帶向外取樣，內圈恢復一比一映射，中心不變形。背景座標隨捲動更新。</summary>
pub(super) fn lens(
    source: &Backdrop,
    blurred: &Source,
    rect: Rect,
    radius: f32,
    zoom: f32,
    style: crate::GlassStyle,
) -> Shape {
    let mut mesh = Mesh::with_texture(blurred.texture.id());
    let mut rim = Mesh::with_texture(source.original.texture.id());
    let depth = (17. * zoom).min(rect.size().min_elem() * 0.35);
    let bend = depth * f32::from(style.refraction) * 0.012;
    let mut inner = 0;
    // 最外沿先折回，緊接反向放大的一圈，形成可見的壓縮與翻轉。
    for (fraction, shift) in [(0., -0.60), (0.17, 1.), (0.46, 0.34), (1., 0.)] {
        inner = mesh.vertices.len() as u32;
        let inset = fraction * depth;
        contour(
            rect.shrink(inset),
            (radius - inset).max(0.),
            |pos, normal| {
                let uv = source.uv(pos + normal * (bend * shift));
                mesh.vertices.push(Vertex {
                    pos,
                    uv,
                    color: Ink::WHITE,
                });
                // 薄邊保留局部清晰的反射，逐步過渡到柔焦中心。
                if style.blur > 0 && style.refraction > 0 && fraction < 1. {
                    let clarity = (1. - fraction / 0.46) * 0.014 * f32::from(style.refraction);
                    rim.vertices.push(Vertex {
                        pos,
                        uv,
                        color: Ink::WHITE.gamma_multiply(clarity.min(1.)),
                    });
                }
            },
        );
        stitch(&mut mesh, inner);
        if rim.vertices.len() > inner as usize {
            stitch(&mut rim, inner);
        }
    }
    let center = mesh.vertices.len() as u32;
    mesh.vertices.push(Vertex {
        pos: rect.center(),
        uv: source.uv(rect.center()),
        color: Ink::WHITE,
    });
    for i in inner..center {
        mesh.add_triangle(i, if i + 1 == center { inner } else { i + 1 }, center);
    }
    if rim.is_empty() {
        Shape::mesh(mesh)
    } else {
        Shape::Vec(vec![Shape::mesh(mesh), Shape::mesh(rim)])
    }
}

/// <summary>左上主光和右下反射隨曲率增減。滑鼠只影響光線強度，不建立額外的互動區。</summary>
pub(super) fn reflection(
    rect: Rect,
    radius: f32,
    zoom: f32,
    highlight: u8,
    pointer: Option<Pos2>,
) -> Shape {
    let mut mesh = Mesh::default();
    let width = (5. * zoom).min(rect.size().min_elem() * 0.4);
    for (fraction, power) in [(0., 0.52), (0.23, 1.), (0.43, 0.26), (1., 0.)] {
        let start = mesh.vertices.len() as u32;
        let inset = fraction * width;
        contour(
            rect.shrink(inset),
            (radius - inset).max(0.),
            |pos, normal| {
                let dot = normal.dot(vec2(-0.48, -0.88));
                let glint = pointer.map_or(0., |p| {
                    (1. - p.distance(pos) / (132. * zoom)).clamp(0., 1.).powi(2)
                });
                let light = 0.12 + dot.max(0.).powi(2) + 0.64 * dot.min(0.).powi(4) + glint;
                let alpha = (2.55 * f32::from(highlight) * light * power) as u8;
                mesh.vertices.push(Vertex {
                    pos,
                    uv: WHITE_UV,
                    color: Ink::from_white_alpha(alpha),
                });
            },
        );
        stitch(&mut mesh, start);
    }
    Shape::mesh(mesh)
}
