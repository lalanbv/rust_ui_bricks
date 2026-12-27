//! 路徑、步驟條、樹狀導覽與逐層選擇。所有選取結果都由應用持有。
use crate::{
    OptionTile, View,
    behavior::{StepStatus, StepperEngine, TreeCheckState, TreeEngine, TreeLoadState, TreeNavKey},
    components::BreadcrumbSpec,
    skin::*,
};
use egui::{
    Key, Modifiers, RichText, Sense, Stroke, StrokeKind,
    accesskit::{Role, Toggled},
    vec2,
};
use std::hash::Hash;

/// <summary>樹狀事件使用穩定節點鍵。延遲分支交給應用提供請求識別與資料。</summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeEvent {
    Checked(u64, TreeCheckState),
    Expanded(u64, bool),
    Load(u64),
    Selected(u64),
}
impl View<'_> {
    /// <summary>最後一層是目前位置，只有之前的層級可以返回。</summary>
    pub fn breadcrumb(&mut self, spec: BreadcrumbSpec<'_>) -> Option<usize> {
        let mut clicked = None;
        let t = self.t;
        self.ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(7., 5.);
            for (i, label) in spec.items.iter().enumerate() {
                if i > 0 {
                    ui.label(RichText::new("/").size(13.).color(t.dim));
                }
                if i + 1 == spec.items.len() {
                    ui.label(
                        RichText::new(*label)
                            .font(sized(ui, 14., true))
                            .color(t.text),
                    );
                } else if ui
                    .add(egui::Link::new(
                        RichText::new(*label).color(t.marked).size(14.),
                    ))
                    .clicked()
                {
                    clicked = Some(i);
                }
            }
        });
        clicked
    }
    /// <summary>線性與自由跳轉共用核心前置條件。只在真正切換時回傳索引。</summary>
    pub fn steps(
        &mut self,
        key: impl Hash,
        labels: &[&str],
        engine: &mut StepperEngine,
    ) -> Option<u8> {
        if labels.len() != usize::from(engine.step_count()) {
            self.note("步驟數量與標題不一致");
            return None;
        }
        let names: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let status = match engine.status_of(i as u8) {
                    StepStatus::Completed => "完成".to_owned(),
                    StepStatus::Error => "待修正".to_owned(),
                    StepStatus::Disabled => "略過".to_owned(),
                    _ => format!("{:02}", i + 1),
                };
                format!("{status}  {label}")
            })
            .collect();
        let before = engine.active_step();
        let tiles: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                // 以狀態副本試算資格，使灰色停用項與真正可跳轉的步驟一致。
                let mut probe = *engine;
                OptionTile::new(i, name, i == usize::from(before))
                    .disabled(probe.goto(i as u8).is_err())
            })
            .collect();
        let index = self.option_grid(key, &tiles, labels.len())? as u8;
        if index == before {
            return None;
        }
        engine.goto(index).ok()
    }
    /// <summary>以可見資料鍵命中節點。點左側箭頭展開，點文字或按空白鍵選取，方向鍵漫遊。</summary>
    pub fn tree<'a, const N: usize>(
        &mut self,
        key: impl Hash,
        engine: &mut TreeEngine<N>,
        checkable: bool,
        label: impl Fn(u64) -> &'a str,
    ) -> Option<TreeEvent> {
        let t = self.t;
        let group = self.ui.make_persistent_id(("tree", key));
        let ctx = self.ui.ctx().clone();
        let mut event = None;
        let mut focus = None;
        if self.ui.is_enabled()
            && let Some(current) = ctx.memory(|m| m.focused())
        {
            for i in 0..engine.len() {
                let node = *engine.node(i)?;
                if group.with(node.id) != current || engine.focus_node(node.id).is_none() {
                    continue;
                }
                ctx.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        current,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    )
                });
                for (key, nav) in [
                    (Key::ArrowDown, TreeNavKey::Down),
                    (Key::ArrowUp, TreeNavKey::Up),
                    (Key::ArrowRight, TreeNavKey::Right),
                    (Key::ArrowLeft, TreeNavKey::Left),
                    (Key::Home, TreeNavKey::Home),
                    (Key::End, TreeNavKey::End),
                ] {
                    if !ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                        continue;
                    }
                    if node.load_state == TreeLoadState::Unloaded
                        && (nav == TreeNavKey::Right) != engine.is_rtl()
                        && matches!(nav, TreeNavKey::Right | TreeNavKey::Left)
                    {
                        event = Some(TreeEvent::Load(node.id));
                    } else {
                        focus = engine.handle_key(nav);
                        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                        let expanded = engine.node(i)?.expanded;
                        if expanded != node.expanded {
                            event = Some(TreeEvent::Expanded(node.id, expanded));
                        }
                    }
                    break;
                }
                break;
            }
        }
        self.ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            for i in 0..engine.len() {
                let Some(node) = engine.node(i).copied() else {
                    continue;
                };
                if !engine.is_visible(i) {
                    continue;
                }
                let id = group.with(node.id);
                let name = label(node.id);
                let active = engine.active_index() == Some(i);
                let available = ui.available_width().max(1.);
                let (_, rect) = ui.allocate_space(vec2(available, 37.));
                let indent = (f32::from(node.depth) * 19.).min((available - 120.).max(0.));
                let center = rect.left_center() + vec2(indent + 16., 0.);
                let branch = egui::Rect::from_center_size(center, vec2(29., 34.));
                let r = ui.interact(
                    rect,
                    id,
                    if node.disabled {
                        Sense::hover()
                    } else {
                        Sense::click()
                    },
                );
                if focus == Some(i) {
                    r.request_focus();
                    r.scroll_to_me(None);
                }
                let paint = ui.painter();
                let ink = if node.disabled {
                    t.edge
                } else if active {
                    t.marked
                } else {
                    t.text
                };
                paint.rect(
                    rect,
                    t.cards.control_radius(10),
                    if active {
                        t.chosen
                    } else if r.hovered() {
                        t.faint
                    } else {
                        t.paper
                    },
                    if r.has_focus() {
                        Stroke::new(1.5_f32, t.blue)
                    } else {
                        Stroke::NONE
                    },
                    StrokeKind::Inside,
                );
                if node.has_children {
                    let arrow = if node.expanded {
                        [(-4., -2.), (0., 2.), (4., -2.)]
                    } else if engine.is_rtl() {
                        [(2., -4.), (-2., 0.), (2., 4.)]
                    } else {
                        [(-2., -4.), (2., 0.), (-2., 4.)]
                    };
                    paint.add(egui::Shape::line(
                        arrow.map(|(x, y)| center + vec2(x, y)).to_vec(),
                        Stroke::new(1.6_f32, ink),
                    ));
                }
                let mut start = center + vec2(14., 0.);
                if checkable {
                    let selected = node.checked != TreeCheckState::Unchecked;
                    let at = start + vec2(8., 0.);
                    paint.rect(
                        egui::Rect::from_center_size(at, vec2(17., 17.)),
                        4,
                        if selected { t.blue } else { t.paper },
                        Stroke::new(1_f32, if selected { t.blue } else { t.border }),
                        StrokeKind::Inside,
                    );
                    if selected {
                        let path = if node.checked == TreeCheckState::Checked {
                            [(-4., 0.), (-1., 3.), (4., -3.)]
                        } else {
                            [(-4., 0.), (0., 0.), (4., 0.)]
                        };
                        paint.add(egui::Shape::line(
                            path.map(|(x, y)| at + vec2(x, y)).to_vec(),
                            Stroke::new(1.8_f32, t.on),
                        ));
                    }
                    start.x += 26.;
                }
                let mut job = egui::text::LayoutJob::simple_singleline(
                    name.into(),
                    sized(ui, 13.5, active),
                    ink,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(
                    (rect.right() - start.x - 8.).max(1.),
                );
                let galley = paint.layout_job(job);
                paint.galley(start - vec2(0., galley.size().y * 0.5), galley, ink);
                ctx.accesskit_node_builder(id, |n| {
                    n.set_role(Role::TreeItem);
                    n.set_bounds(egui::accesskit::Rect {
                        x0: rect.left().into(),
                        x1: rect.right().into(),
                        y0: rect.top().into(),
                        y1: rect.bottom().into(),
                    });
                    n.set_label(name);
                    n.set_level(usize::from(node.depth) + 1);
                    n.set_selected(active);
                    if node.disabled {
                        n.set_disabled();
                    }
                    if node.has_children {
                        n.set_expanded(node.expanded);
                    }
                    if matches!(node.load_state, TreeLoadState::Loading(_)) {
                        n.set_busy();
                    }
                    if checkable {
                        n.set_toggled(match node.checked {
                            TreeCheckState::Checked => Toggled::True,
                            TreeCheckState::Indeterminate => Toggled::Mixed,
                            TreeCheckState::Unchecked => Toggled::False,
                        });
                    }
                });
                if !node.disabled && r.clicked() && engine.focus_node(node.id).is_some() {
                    r.request_focus();
                    if node.has_children
                        && (!checkable
                            || r.interact_pointer_pos()
                                .is_some_and(|pos| branch.contains(pos)))
                    {
                        event = match node.load_state {
                            TreeLoadState::Unloaded => Some(TreeEvent::Load(node.id)),
                            TreeLoadState::Loading(_) => None,
                            TreeLoadState::Loaded => engine
                                .set_expanded(i, !node.expanded, None)
                                .ok()
                                .map(|_| TreeEvent::Expanded(node.id, !node.expanded)),
                        };
                    } else if checkable {
                        event = engine
                            .toggle_check(i)
                            .ok()
                            .map(|state| TreeEvent::Checked(node.id, state));
                    } else {
                        event = Some(TreeEvent::Selected(node.id));
                    }
                    ctx.request_repaint();
                }
            }
        });
        event
    }

    /// <summary>按層選取。重新載入資料後只保留仍符合父子關係的可用前綴，返回值只包含當次確認的葉節點。</summary>
    pub fn cascader<'a, const N: usize>(
        &mut self,
        key: impl Hash,
        tree: &TreeEngine<N>,
        path: &mut Vec<u64>,
        label: impl Fn(u64) -> &'a str,
    ) -> Option<u64> {
        let group = self.ui.make_persistent_id(("cascade", key));
        let mut parent = None;
        let mut level = 0;
        loop {
            let candidates: Vec<_> = (0..tree.len())
                .filter_map(|i| {
                    let node = tree.node(i)?;
                    (node.parent == parent).then_some((i, node))
                })
                .collect();
            if candidates.is_empty() {
                path.truncate(level);
                break;
            }
            let selected = path.get(level).copied();
            let options: Vec<_> = candidates
                .iter()
                .map(|(_, node)| {
                    OptionTile::new(
                        node.id,
                        label(node.id),
                        !node.disabled && selected == Some(node.id),
                    )
                    .disabled(node.disabled)
                })
                .collect();
            let chosen = self.option_grid(group.with(parent), &options, 3);
            if let Some(index) = chosen {
                path.truncate(level);
                path.push(candidates[index].1.id);
            }
            let Some(&(index, item)) = candidates
                .iter()
                .find(|(_, node)| !node.disabled && Some(&node.id) == path.get(level))
            else {
                path.truncate(level);
                break;
            };
            level += 1;
            if !item.has_children {
                path.truncate(level);
                return chosen.map(|_| item.id);
            }
            if item.load_state != TreeLoadState::Loaded {
                self.note("等待載入下一層");
                path.truncate(level);
                break;
            }
            parent = Some(index);
        }
        None
    }
}
