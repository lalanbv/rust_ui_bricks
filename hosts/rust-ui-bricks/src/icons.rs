//! 原生線條圖示。色彩和縮放由呼叫端的繪製區域決定。
use crate::skin::*;
/// <summary>導覽、工具與資料列共用的圖示。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Layers,
    Dashboard,
    Records,
    Settings,
    Tiles,
    Layout,
    Search,
    Share,
    Calendar,
    Trash,
    Ticket,
    Person,
    Swap,
    Office,
    Menu,
    Undo,
    Redo,
    Save,
}
impl Icon {
    /// <summary>線性圖示使用相同的端點和筆畫寬度，避免依賴特定圖示字型。</summary>
    pub fn draw(self, s: &Sheet<'_>, x: i32, y: i32, c: Ink) {
        let line = |v: &[(i32, i32)]| {
            s.path(
                &v.iter().map(|&(a, b)| (a + x, b + y)).collect::<Vec<_>>(),
                1.4,
                c,
            )
        };
        let rect = |a, b, w, h| s.tile((x + a, y + b, w, h), 1, CLEAR, c);
        match self {
            Self::Save => {
                line(&[(-6, -6), (3, -6), (6, -3), (6, 6), (-6, 6), (-6, -6)]);
                line(&[(-3, -6), (-3, -2), (2, -2), (2, -6)]);
                line(&[(-3, 6), (-3, 1), (3, 1), (3, 6)]);
            }
            Self::Dashboard => {
                rect(-6, -6, 5, 8);
                rect(1, -6, 5, 4);
                rect(1, 0, 5, 6);
                rect(-6, 4, 5, 2);
            }
            Self::Records => {
                rect(-6, -6, 12, 12);
                line(&[(-2, -5), (-2, 5)]);
                line(&[(1, -2), (4, -2)]);
                line(&[(1, 1), (3, 1)]);
            }
            Self::Settings => {
                for (a, b) in [(-3, -4), (3, 4)] {
                    line(&[(-6, b), (6, b)]);
                    s.dot(x + a, y + b, 2., c);
                    s.dot(x + a, y + b, 1., s.t.paper);
                }
            }
            Self::Tiles => {
                rect(-6, -5, 5, 4);
                rect(1, -5, 5, 4);
                rect(-6, 1, 5, 5);
                rect(1, 1, 5, 5);
            }
            Self::Layout => {
                for a in [-6, 1] {
                    for b in [-6, 1] {
                        rect(a, b, 5, 5);
                    }
                }
                line(&[(-1, -4), (1, -4)]);
                line(&[(3, -1), (3, 1)]);
            }
            Self::Search => {
                s.ring(x - 2, y - 2, 5., 1.4, c);
                line(&[(2, 2), (6, 6)]);
            }
            Self::Share => {
                line(&[(-6, 0), (-6, 6), (6, 6), (6, 0)]);
                line(&[(0, 3), (0, -7)]);
                line(&[(-4, -3), (0, -7), (4, -3)]);
            }
            Self::Calendar => {
                rect(-6, -5, 12, 11);
                line(&[(-6, -2), (6, -2)]);
                for a in [-3, 3] {
                    line(&[(a, -7), (a, -4)]);
                }
            }
            Self::Trash => {
                line(&[(-5, -4), (-4, 5), (4, 5), (5, -4)]);
                line(&[(-7, -4), (7, -4)]);
                line(&[(-2, -5), (-2, -7), (2, -7), (2, -5)]);
            }
            Self::Ticket => {
                rect(-6, -4, 12, 8);
                for a in [-6, 6] {
                    s.dot(x + a, y, 2., s.t.paper);
                }
                line(&[(-1, -4), (-1, 4)]);
            }
            Self::Person => {
                s.ring(x, y - 3, 3., 1.3, c);
                line(&[(-5, 6), (-4, 2), (0, 0), (4, 2), (5, 6)]);
            }
            Self::Swap => {
                for a in [-1, 1] {
                    line(&[(-6 * a, 2 * a), (6 * a, 2 * a), (3 * a, 5 * a)]);
                }
            }
            Self::Office => {
                rect(-5, -6, 6, 12);
                rect(1, -2, 4, 8);
                for b in [-3, 0, 3] {
                    s.dot(x - 2, y + b, 0.8, c);
                }
            }
            Self::Undo | Self::Redo => {
                let d = if self == Self::Undo { 1 } else { -1 };
                line(&[(-2 * d, -6), (-6 * d, -2), (-2 * d, 2)]);
                line(&[
                    (-6 * d, -2),
                    (2 * d, -2),
                    (5 * d, 0),
                    (6 * d, 3),
                    (6 * d, 5),
                ]);
            }
            Self::Menu => {
                for row in [-5, 0, 5] {
                    line(&[(-6, row), (6, row)]);
                }
            }
            Self::Layers => {
                s.fill(&[(x - 13, y - 7), (x, y - 13), (x + 13, y - 7), (x, y)], c);
                for level in [7, 14] {
                    s.path(
                        &[
                            (x - 12, y - 8 + level),
                            (x, y - 2 + level),
                            (x + 12, y - 8 + level),
                        ],
                        3.5,
                        c,
                    );
                }
            }
        }
    }
}
