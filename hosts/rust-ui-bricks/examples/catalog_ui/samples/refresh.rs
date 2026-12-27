use rust_ui_bricks::prelude::*;
/// <summary>向下拖過門檻並放開，或按一下更新示範票價。</summary>
pub(crate) fn demo() -> impl FnMut(&mut View<'_>) {
    let mut model = PullRefreshEngine::new(45, 160);
    let mut batch = 1;
    let mut pending = None;
    move |ui| {
        let now = ui.native().input(|i| i.time);
        if let Some((id, until)) = pending {
            if now >= until {
                if model.complete(id) {
                    batch += 1;
                }
                pending = None;
            } else {
                ui.native()
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        if let Some(id) = RequestId::from_raw(batch)
            && ui.pull_refresh("reload", &mut model, true, id)
        {
            pending = Some((id, now + 0.5));
            ui.native().ctx().request_repaint();
        }
        ui.metric(&format!(
            "¥{}",
            [1924, 1850, 1875][(batch as usize - 1) % 3]
        ));
    }
}
