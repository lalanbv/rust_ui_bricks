//! GTK 將每個樣式名稱永久留在原生字串表。名稱只表示同時在用的插槽，不能編入發布號或作用域。
use bricks_tokens::{BricksError, PublicationId, ScopeId};
use std::{cell::RefCell, ops::Deref, rc::Rc};

const PREFIX: &str = "rust-ui-bricks-sheet-";
type Identity = (PublicationId, Option<ScopeId>);

#[derive(Clone, Copy)]
enum State {
    Active(Identity),
    Free(Option<usize>),
}

struct Slot {
    name: Rc<str>,
    state: State,
}

struct Pool {
    slots: Vec<Slot>,
    free: Option<usize>,
}

// GTK 主執行緒持有全部提供器。用空槽本身記錄下一個位置，退場不配置，也不需要掃描所有視窗。
thread_local! {
    static POOL: RefCell<Pool> = const { RefCell::new(Pool { slots: Vec::new(), free: None }) };
}

/// <summary>每份準備中或已安裝的樣式獨佔一個插槽。不可複製，也不能送到其他執行緒。</summary>
pub(super) struct Tag {
    index: usize,
    name: Rc<str>,
}

impl Tag {
    /// <summary>只在同時存活數超過歷史峰值時建立名稱。借用期間不呼叫任何原生程式。</summary>
    pub(super) fn acquire(id: PublicationId, scope: Option<ScopeId>) -> Result<Self, BricksError> {
        POOL.with_borrow_mut(|pool| {
            let state = State::Active((id, scope));
            if let Some(index) = pool.free {
                let slot = &mut pool.slots[index];
                let State::Free(next) = slot.state else {
                    return Err(BricksError::host_failure("gtk4.busy_tag"));
                };
                pool.free = next;
                slot.state = state;
                return Ok(Self {
                    index,
                    name: slot.name.clone(),
                });
            }
            pool.slots
                .try_reserve(1)
                .map_err(|_| BricksError::quota("gtk4.tag"))?;
            let index = pool.slots.len();
            let name: Rc<str> = format!("{PREFIX}{index}").into();
            pool.slots.push(Slot {
                name: name.clone(),
                state,
            });
            Ok(Self { index, name })
        })
    }

    /// <summary>診斷只接受原本的完整名稱和現在仍生效的租用。禁止將插槽當成跨發布票據。</summary>
    pub(super) fn identify(name: &str) -> Option<Identity> {
        let index: usize = name.strip_prefix(PREFIX)?.parse().ok()?;
        POOL.with_borrow(|pool| {
            let slot = pool.slots.get(index)?;
            match slot.state {
                State::Active(identity) if &*slot.name == name => Some(identity),
                _ => None,
            }
        })
    }
}

impl Deref for Tag {
    type Target = str;

    /// <summary>樣式規則與原生類別共用同一個名稱。</summary>
    fn deref(&self) -> &str {
        &self.name
    }
}

impl Drop for Tag {
    /// <summary>外層已移除全部標記和顯示裝置提供器。執行緒退場時不重建已銷毀的池。</summary>
    fn drop(&mut self) {
        let _ = POOL.try_with(|pool| {
            let mut pool = pool.borrow_mut();
            pool.slots[self.index].state = State::Free(pool.free);
            pool.free = Some(self.index);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>交錯退場後只重用已歸還的名稱，更新版次和作用域；數字別名永不匹配。</summary>
    #[test]
    fn reuse_refreshes_identity_without_aliasing() -> Result<(), BricksError> {
        let id = PublicationId::try_from(1)?;
        let changed = PublicationId::try_from(2)?;
        let scope = Some(ScopeId::try_from(4)?);
        let retained = Tag::acquire(id, None)?;
        let first = Tag::acquire(id, scope)?;
        let name = first.name.clone();
        let other = Tag::acquire(id, scope)?;
        assert_ne!(&*retained, &*first);
        assert_ne!(&*first, &*other);
        assert_eq!(Tag::identify(&format!("{PREFIX}0{}", first.index)), None);
        drop(first);
        assert_eq!(Tag::identify(&name), None);
        let second = Tag::acquire(changed, None)?;
        assert!(Rc::ptr_eq(&name, &second.name));
        assert_eq!(Tag::identify(&second), Some((changed, None)));
        assert_eq!(Tag::identify(&retained), Some((id, None)));
        assert_eq!(Tag::identify(&other), Some((id, scope)));
        Ok(())
    }
}
