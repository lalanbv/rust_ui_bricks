//! 設定寫入只有一個交付點。一般桌面命令在同一回合執行，跨執行緒驗收共用相同寫入和回覆路徑。
use super::{Action, Workbench, storage};
use bricks_components::apps::{SaveTicket, WorkspaceSettings};
use bricks_tokens::BricksError;
use std::path::Path;

/// <summary>只移交已凍結的值與原始票。工作者不持有工作台或任何視窗控制項。</summary>
#[derive(Debug)]
#[must_use]
struct Write {
    ticket: SaveTicket,
    next: WorkspaceSettings,
}

/// <summary>檔案結果和畫面是否仍可接收分開裁決。回覆不攜帶名稱或檔案路徑。</summary>
#[derive(Debug)]
#[must_use]
struct Receipt {
    ticket: SaveTicket,
    result: Result<(), BricksError>,
}

impl Write {
    /// <summary>消耗一次寫入權，基準與目錄由同一回合的呼叫端借出，避免同步儲存額外複製。</summary>
    fn execute(self, directory: &Path, baseline: Option<&WorkspaceSettings>) -> Receipt {
        Receipt {
            ticket: self.ticket,
            result: storage::save(directory, baseline, &self.next),
        }
    }
}

impl Workbench {
    /// <summary>共用操作守門與表單快照。沒有警告確認的同步入口必須釋放等待確認的候選。</summary>
    fn prepare_write(&mut self) -> Result<Write, BricksError> {
        if !self.enabled(Action::Save) {
            return Err(BricksError::stale("settings.save_disabled"));
        }
        let id = self.ids.next_id()?;
        let ticket = self.settings.freeze_save(id)?;
        let next = self.settings.deliver_save(ticket, false).inspect_err(|_| {
            self.settings.cancel_save(id);
        })?;
        Ok(Write { ticket, next })
    }

    /// <summary>已關閉或已重掛便失去畫面發布權。成功後只推進凍結時的基準，保留其後的新草稿。</summary>
    fn apply_receipt(&mut self, receipt: Receipt) -> Result<(), BricksError> {
        if !self.window_open() {
            self.settings.retire_interactions();
            return Err(BricksError::stale("desktop.closing"));
        }
        let clean = self
            .settings
            .settle_save(receipt.ticket, receipt.result.is_ok())?;
        receipt.result?;
        self.saved_settings = true;
        self.notice = if clean {
            "設定已儲存"
        } else {
            "已儲存，另有新變更"
        }
        .into();
        Ok(())
    }

    /// <summary>只在明確的儲存命令中同步寫檔。檔案衝突或失敗時不自動重送。</summary>
    pub(super) fn save_settings(&mut self) -> Result<(), BricksError> {
        let write = self.prepare_write()?;
        let receipt = write.execute(
            &self.directory,
            self.saved_settings.then_some(&self.settings.baseline),
        );
        self.apply_receipt(receipt)
    }
}

#[cfg(test)]
mod tests;
