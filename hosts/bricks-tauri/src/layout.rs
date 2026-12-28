//! 編輯器常駐，操作區在雙欄與單欄間換位。只保留一份待接手的識別，舊節點拆除前不得發布新節點。
use super::*;
use bricks_tokens::RequestId;

struct Replacement {
    mount: MountId,
    compact: bool,
    request: RequestId,
}

pub(super) struct Layout {
    pub(super) id: u64,
    pub(super) compact: bool,
    pending: Option<Replacement>,
}

impl Default for Layout {
    /// <summary>掛載識別只在同一頁有效。編輯器固定為一，首版操作區為二。</summary>
    fn default() -> Self {
        Self {
            id: 2,
            compact: false,
            pending: None,
        }
    }
}

impl Layout {
    /// <summary>已准許卸載時拒收任何新安裝確認，避免同一節點既套用又釋放。</summary>
    pub(super) fn retiring(&self) -> bool {
        self.pending.is_some()
    }
}

impl Session {
    /// <summary>編輯區已確認、操作區仍待安裝，且票上所有欄位都屬於本輪才可申請重排。</summary>
    fn check_pane(&self, ticket: &Receipt) -> Result<(), BricksError> {
        if !self
            .batch
            .as_ref()
            .is_some_and(|batch| batch.half_applied() && &batch.tickets()[1] == ticket)
            || number(&ticket.mount)? != self.layout.id
        {
            return Err(BricksError::stale("bridge.layout_ticket"));
        }
        Ok(())
    }

    /// <summary>先保留新請求與掛載位置，再允許頁面拆除原節點。不能修改已凍結的目標集合。</summary>
    pub(super) fn reserve_pane(
        &mut self,
        ticket: &Receipt,
        compact: bool,
    ) -> Result<Value, BricksError> {
        self.check_pane(ticket)?;
        if self.layout.retiring() || compact == self.layout.compact {
            return Err(BricksError::stale("bridge.layout_pending"));
        }
        let id = self
            .layout
            .id
            .checked_add(1)
            .ok_or_else(|| BricksError::quota("bridge.layout_full"))?;
        let next = Replacement {
            mount: MountId::try_from(id)?,
            compact,
            request: self.ids.next_id()?,
        };
        self.layout.pending = Some(next);
        Ok(json!({"successor":id.to_string(),"request":ticket.request,"stable":false}))
    }

    /// <summary>原節點已離開文件才會交回許可。先結算舊輪，再以同版主題和新序列發出完整基準。</summary>
    pub(super) fn replace_pane(
        &mut self,
        page: PageId,
        token: [u8; 32],
        ticket: &Receipt,
        successor: &str,
    ) -> Result<Value, BricksError> {
        self.check_pane(ticket)?;
        let id = number(successor)?;
        let next = self
            .layout
            .pending
            .take_if(|next| next.mount.raw() == id)
            .ok_or_else(|| BricksError::stale("bridge.layout_permit"))?;
        let result = self.install_successor(page, token, next);
        if result.is_err() {
            // 舊節點已離開，失敗只能重新協調或關窗，不能猜測畫面仍在。
            self.bridge.fail_page(page);
        }
        result
    }

    /// <summary>釋放只可作用於原票的操作區，不得將尚未核對的編輯器視為已套用。</summary>
    fn install_successor(
        &mut self,
        page: PageId,
        token: [u8; 32],
        next: Replacement,
    ) -> Result<Value, BricksError> {
        let batch = self
            .batch
            .as_mut()
            .ok_or_else(|| BricksError::stale("bridge.no_batch"))?;
        if !batch.release(MountId::try_from(self.layout.id)?)? {
            return Err(BricksError::protocol("bridge.layout_quorum"));
        }
        self.publish_installed(page, token)?;
        self.layout.id = next.mount.raw();
        self.layout.compact = next.compact;
        let data = self.project_layout(Some(next.request))?;
        Ok(json!({"released":true,"stable":false,"data":data}))
    }

    /// <summary>僅在所有存活目標都確認後交付候選，重新排版時沿用同一發布，不再執行語義命令。</summary>
    pub(super) fn publish_installed(
        &mut self,
        page: PageId,
        token: [u8; 32],
    ) -> Result<(), BricksError> {
        if let Some(update) = self.visual.take() {
            self.model.commit_visual(update)?;
        }
        let theme = self.model.theme();
        self.bridge.accept_applied_ack(
            page,
            token,
            theme.publication_id,
            theme.environment_revision,
        )?;
        self.batch = None;
        Ok(())
    }
}

impl Layout {
    /// <summary>限隔離測試記錄真實縮放時的舊區釋放、新區基準與發布編號。</summary>
    pub(super) fn check_resize_probe(
        &self,
        editor: bool,
        result: &Value,
        changing: bool,
    ) -> Option<f64> {
        if editor && changing && self.id == 2 && result["stable"] == false {
            println!("操作區 2 編輯器已確認，要求窄窗");
            return Some(600.0);
        }
        if let Some(id) = result["successor"].as_str() {
            println!("操作區 {} 保留下一輪 {id}", self.id);
        }
        if result["released"] == true {
            let data = &result["data"];
            println!(
                "操作區 {} 新基準 請求 {} 發布 {}",
                self.id,
                data["tickets"][1]["request"].as_str().unwrap_or_default(),
                data["publication"].as_str().unwrap_or_default()
            );
        }
        if result["stable"] == true && self.id > 2 {
            println!(
                "操作區 {} 已安裝 窄窗 {} 發布 {}",
                self.id,
                self.compact,
                result["data"]["publication"].as_str().unwrap_or_default()
            );
            if self.id == 3 {
                return Some(760.0);
            }
        }
        None
    }
}
