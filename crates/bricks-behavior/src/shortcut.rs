//! 0GC 全域與分區鍵盤快捷鍵路由引擎（支援 IME 保護、編輯輸入框抑制與模態屏障）。
//!
//! 典型用途：`Cmd/Ctrl+K` 開啟命令面板、`Cmd/Ctrl+Z` 復原、`Escape` 關閉彈層、分區專屬快捷動作。

use bricks_tokens::{ActionId, BricksError, OverlayId, ScopeId};

/// <summary>修飾鍵位元遮罩（0GC）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct KeyModifiers(u8);

impl KeyModifiers {
    pub const NONE: Self = Self(0);
    pub const CTRL: Self = Self(1 << 0);
    pub const ALT: Self = Self(1 << 1);
    pub const SHIFT: Self = Self(1 << 2);
    pub const META: Self = Self(1 << 3);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 0x0F)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// <summary>跨宿主統一按鍵識別。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutKey {
    Char(char),
    Escape,
    Enter,
    Tab,
    Backspace,
    Delete,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Function(u8),
}

impl ShortcutKey {
    const fn normalized(self) -> Self {
        match self {
            Self::Char(c) => Self::Char(c.to_ascii_lowercase()),
            other => other,
        }
    }
}

/// <summary>快捷鍵作用範圍。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutScope {
    Global,
    Scope(ScopeId),
    Overlay(OverlayId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutBinding {
    pub action: ActionId,
    pub modifiers: KeyModifiers,
    pub key: ShortcutKey,
    pub scope: ShortcutScope,
    /// 在文字輸入框聚焦時是否仍允許觸發（例如 `Cmd+K` / `Escape` 為 `true`，單鍵 `J`/`K` 為 `false`）。
    pub allow_in_input: bool,
    /// 同條件優先權（較大者優先）。
    pub priority: u8,
    alive: bool,
}

impl ShortcutBinding {
    const EMPTY: Self = Self {
        action: ActionId::INVALID,
        modifiers: KeyModifiers::NONE,
        key: ShortcutKey::Escape,
        scope: ShortcutScope::Global,
        allow_in_input: false,
        priority: 0,
        alive: false,
    };
}

/// <summary>派發當下的互動上下文（用於 IME／輸入框／模態屏障抑制判定）。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ShortcutContext {
    pub active_scope: Option<ScopeId>,
    pub active_overlay: Option<OverlayId>,
    pub modal_barrier: bool,
    pub in_editable_input: bool,
    pub composing: bool,
}

/// <summary>固定容量零配置鍵盤快捷鍵仲裁路由器（0GC）。</summary>
#[derive(Clone, Debug)]
pub struct ShortcutRouter<const MAX_BINDINGS: usize> {
    bindings: [ShortcutBinding; MAX_BINDINGS],
    len: usize,
}

impl<const MAX_BINDINGS: usize> Default for ShortcutRouter<MAX_BINDINGS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_BINDINGS: usize> ShortcutRouter<MAX_BINDINGS> {
    pub const fn new() -> Self {
        Self {
            bindings: [ShortcutBinding::EMPTY; MAX_BINDINGS],
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn register(
        &mut self,
        action: ActionId,
        modifiers: KeyModifiers,
        key: ShortcutKey,
        scope: ShortcutScope,
        allow_in_input: bool,
        priority: u8,
    ) -> Result<(), BricksError> {
        if !action.is_valid() {
            return Err(BricksError::invalid("shortcut.invalid_action"));
        }
        if self.len >= MAX_BINDINGS {
            return Err(BricksError::quota("shortcut.capacity_exceeded"));
        }
        self.bindings[self.len] = ShortcutBinding {
            action,
            modifiers,
            key: key.normalized(),
            scope,
            allow_in_input,
            priority,
            alive: true,
        };
        self.len += 1;
        Ok(())
    }

    pub fn unregister(&mut self, action: ActionId) -> usize {
        let mut removed = 0usize;
        let mut i = 0;
        while i < self.len {
            if self.bindings[i].alive && self.bindings[i].action == action {
                for j in i..self.len.saturating_sub(1) {
                    self.bindings[j] = self.bindings[j + 1];
                }
                self.len = self.len.saturating_sub(1);
                self.bindings[self.len] = ShortcutBinding::EMPTY;
                removed += 1;
            } else {
                i += 1;
            }
        }
        removed
    }

    /// 仲裁單次按鍵輸入，回傳最高優先權的命中動作（0GC）。
    /// - IME 組字期間一律靜默讓出，回傳 `None`。
    /// - 模態屏障生效時，僅放行歸屬目前 `active_overlay` 的快捷鍵。
    /// - 在文字輸入框聚焦時，僅放行 `allow_in_input == true` 的綁定。
    pub fn resolve(
        &self,
        modifiers: KeyModifiers,
        key: ShortcutKey,
        ctx: ShortcutContext,
    ) -> Option<ActionId> {
        if ctx.composing {
            return None;
        }
        let norm_key = key.normalized();
        let mut best: Option<(u8, u8, ActionId)> = None; // (scope_tier, priority, action)

        for b in &self.bindings[..self.len] {
            if !b.alive || b.modifiers != modifiers || b.key != norm_key {
                continue;
            }
            if ctx.in_editable_input && !b.allow_in_input {
                continue;
            }
            let scope_tier = match b.scope {
                ShortcutScope::Overlay(ov) => {
                    if ctx.active_overlay == Some(ov) {
                        2u8
                    } else {
                        continue;
                    }
                }
                ShortcutScope::Scope(sc) => {
                    if ctx.modal_barrier || ctx.active_scope != Some(sc) {
                        continue;
                    }
                    1u8
                }
                ShortcutScope::Global => {
                    if ctx.modal_barrier {
                        continue;
                    }
                    0u8
                }
            };
            let cand = (scope_tier, b.priority, b.action);
            let better = match best {
                None => true,
                Some((bt, bp, _)) => scope_tier > bt || (scope_tier == bt && b.priority > bp),
            };
            if better {
                best = Some(cand);
            }
        }

        best.map(|(_, _, action)| action)
    }
}
