//! 只從鏽磚公開套件取用型別。應用的固定收件位置交給工作者之前不得覆寫。
use rust_ui_bricks::{
    behavior::{ComponentIntent, IntentSink, Runtime, RuntimeBudget, RuntimeState},
    tokens::{ActionId, BricksError},
};

#[derive(Default)]
struct Inbox(Option<ComponentIntent>);

impl IntentSink for Inbox {
    /// <summary>就緒檢查已確認空位，交付只寫入資料，不執行耗時工作。</summary>
    fn dispatch(&mut self, event: ComponentIntent) {
        assert!(self.0.replace(event).is_none());
    }
}

impl Inbox {
    /// <summary>唯一寫入者在同一回合檢查及取得位置，沒有跨執行緒競爭。</summary>
    fn ready(&mut self) -> Result<bool, BricksError> {
        Ok(self.0.is_none())
    }
}

/// <summary>下游應用可以在關窗時先歸還原生節點，保留未送的操作到下一個有空位的回合。</summary>
#[test]
fn one_slot_intent_delivery() -> Result<(), BricksError> {
    let (mut runtime, owner) = Runtime::with_host(RuntimeBudget::default(), 0)?;
    let window = runtime.create_window()?;
    let session = runtime
        .window_mut(window)
        .ok_or(BricksError::stale("app.window"))?;
    let node = session
        .host_ticket()
        .ok_or(BricksError::stale("app.node"))?;
    let event = |action| ComponentIntent::ShortcutTriggered { window, action };
    let first = event(ActionId::try_from(1)?);
    let second = event(ActionId::try_from(2)?);
    session.enqueue_intent(first)?;
    session.enqueue_intent(second)?;
    let mut inbox = Inbox::default();
    assert_eq!(
        runtime.dispatch_ready(window, &mut inbox, 32, Inbox::ready)?,
        1
    );
    runtime.begin_shutdown();
    assert!(runtime.acknowledge_cleanup(node));
    assert_eq!(
        runtime.dispatch_ready(window, &mut inbox, 32, Inbox::ready)?,
        0
    );
    runtime.finish_shutdown(None);
    assert!(owner.monitor().report().is_none());
    assert_eq!(inbox.0.take(), Some(first));
    assert_eq!(
        runtime.dispatch_ready(window, &mut inbox, 32, Inbox::ready)?,
        1
    );
    assert_eq!(inbox.0.take(), Some(second));
    runtime.finish_shutdown(None);
    assert_eq!(runtime.state(), RuntimeState::Closed);
    Ok(())
}
