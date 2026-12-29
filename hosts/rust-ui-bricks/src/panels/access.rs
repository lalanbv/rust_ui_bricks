//! 將輔助樹與模態輸入綁在同一個視口。滑鼠有遮罩命中測試，輔助操作則直接指定節點。
use egui::{
    Event, FullOutput, Plugin, RawInput, Ui, ViewportId,
    accesskit::{NodeId, Role, TreeUpdate},
};
use std::collections::{HashMap, HashSet};

/// <summary>模態內容開始時宣告可互動的根。子對話框在父層之後進入，最後一個根接管本輪。</summary>
pub(crate) fn enter(ui: &Ui, title: &str, alert: bool) {
    let ctx = ui.ctx();
    let layer = ui.layer_id();
    // 背景文字欄位可能已在同一幀送出游標位置。先撤回舊位置，再讓前景編輯器發布自己的位置。
    ctx.output_mut(|output| output.ime = None);
    // 區域的拖動回覆與其內容是兩個識別。標記實際包含按鈕及欄位的內容容器。
    if ctx
        .accesskit_node_builder(layer.id, |node| {
            node.set_role(if alert {
                Role::AlertDialog
            } else {
                Role::Dialog
            });
            node.set_label(title);
            node.set_modal();
        })
        .is_none()
    {
        return;
    }
    let viewport = ctx.viewport_id();
    ctx.plugin_or_default::<ModalAccess>()
        .lock()
        .scopes
        .entry(viewport)
        .or_default()
        .current = Some(layer);
}

/// <summary>繪製中的根和上輪發布的識別分開，避免同一個上下文巢狀繪製另一個視口時互相覆蓋。</summary>
#[derive(Default)]
struct Scope {
    current: Option<egui::LayerId>,
    restricted: bool,
    allowed: HashSet<NodeId>,
}

/// <summary>只記錄已發布的節點識別。每次輸出重用查找空間，不保留視窗、文字或對話框資料。</summary>
#[derive(Default)]
struct ModalAccess {
    viewport: ViewportId,
    scopes: HashMap<ViewportId, Scope>,
    pending: Vec<NodeId>,
    index: HashMap<NodeId, usize>,
}

impl ModalAccess {
    /// <summary>節點在輸出中的次序不保證父先於子。依子節點關係走訪，並防止重複走訪或循環。</summary>
    fn project(&mut self, tree: &mut TreeUpdate) {
        let scope = self.scopes.entry(self.viewport).or_default();
        scope.restricted = true;
        let allowed = &mut scope.allowed;
        allowed.clear();
        self.index.clear();
        self.index
            .extend(tree.nodes.iter().enumerate().map(|(i, (id, _))| (*id, i)));
        let fallback = self.pending[0];
        while let Some(id) = self.pending.pop() {
            if let Some(&i) = self.index.get(&id)
                && allowed.insert(id)
            {
                self.pending.extend_from_slice(tree.nodes[i].1.children());
            }
        }
        // 保留視窗根和原始父子關係，讓平台可以在關閉後重新看見背景。
        if let Some(window) = &tree.tree {
            for (id, node) in &mut tree.nodes {
                if *id != window.root && !allowed.contains(id) {
                    node.set_hidden();
                }
            }
            if !allowed.contains(&tree.focus) {
                tree.focus = if allowed.contains(&fallback) {
                    fallback
                } else {
                    window.root
                };
            }
        }
    }
}

impl Plugin for ModalAccess {
    /// <summary>供宿主效能工具識別。</summary>
    fn debug_name(&self) -> &'static str {
        "rust-ui-bricks/modal-access"
    }
    /// <summary>在框架處理焦點、點擊與編輯之前，按上一輪實際公開的集合拒絕被遮擋的來源。</summary>
    fn input_hook(&mut self, input: &mut RawInput) {
        self.scopes.retain(|id, scope| {
            scope.current.is_some() || *id == input.viewport_id || input.viewports.contains_key(id)
        });
        if let Some(scope) = self.scopes.get(&input.viewport_id)
            && scope.restricted
        {
            input.events.retain(|event| match event {
                Event::AccessKitActionRequest(request) => scope.allowed.contains(&request.target),
                _ => true,
            });
        }
    }
    /// <summary>視口身分須在本次繪製結束前取得。只納入該模態上方的彈出選單等獨立圖層。</summary>
    fn on_end_pass(&mut self, ctx: &egui::Context) {
        self.viewport = ctx.viewport_id();
        self.pending.clear();
        if let Some(root) = self
            .scopes
            .get_mut(&self.viewport)
            .and_then(|scope| scope.current.take())
        {
            self.pending.push(root.id.value().into());
            ctx.memory(|memory| {
                let mut layers = memory.layer_ids();
                if layers.any(|layer| layer == root) {
                    self.pending.extend(
                        layers
                            .filter(|layer| layer.order == egui::Order::Foreground)
                            .map(|layer| NodeId::from(layer.id.value())),
                    );
                }
            });
        }
    }
    /// <summary>本輪沒有模態或輔助樹時立即釋放該視口的限制，下輪可正常回到原來的按鈕。</summary>
    fn output_hook(&mut self, output: &mut FullOutput) {
        if !self.pending.is_empty()
            && let Some(tree) = &mut output.platform_output.accesskit_update
        {
            self.project(tree);
        } else if let Some(scope) = self.scopes.get_mut(&self.viewport)
            && scope.restricted
        {
            scope.allowed.clear();
            scope.restricted = false;
        }
    }
}
