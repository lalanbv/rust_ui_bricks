//! ARCH-24。單寫入者按相同指令重播意圖、回呼再入列、換代、完成與取消。
//! 參考實作以完整歷史計算未結案數，受測實作則使用有界視窗與完成槽。
use bricks_behavior::{
    CompletionPool, CompletionTicket, ComponentIntent, Runtime, RuntimeBudget, Terminal,
};
use bricks_testkit::shrink_replay;
use bricks_tokens::{BricksError, MountId, RequestId, WindowId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Send,
    Stale,
    Remount,
    Drain,
    Reenter,
    Reserve,
    Finish(usize),
    Cancel(usize),
    Exit(usize),
    Reopen,
    Shutdown,
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Observation {
    accepted: bool,
    delivered: Option<i64>,
    pending: usize,
    abandoned: usize,
    occupied: usize,
    cancelled: usize,
    closed: bool,
}

#[derive(Default)]
struct Reference {
    pending: Vec<i64>,
    abandoned: usize,
    jobs: Vec<(bool, bool)>,
}

impl Reference {
    /// <summary>歷史保留已回收位置，以便比對過期、換代及重複訊息。每一對布林值為已有終態和已退出。</summary>
    fn used(&self) -> usize {
        self.jobs
            .iter()
            .filter(|&&(done, exited)| !done || !exited)
            .count()
    }

    /// <summary>參考模型只依指令的邏輯結果更新資料，不讀候選的識別、佇列或槽位。</summary>
    fn apply(&mut self, op: Command, seq: i64) -> Observation {
        use Command::*;
        let mut out = Observation::default();
        match op {
            Send if self.pending.len() < 3 => {
                self.pending.push(seq);
                out.accepted = true;
            }
            Send | Stale => {}
            Remount => out.accepted = true,
            Drain | Reenter => {
                if !self.pending.is_empty() {
                    out.delivered = Some(self.pending.remove(0));
                    if op == Reenter {
                        self.pending.push(seq);
                    }
                    out.accepted = true;
                }
            }
            Reserve => {
                if self.used() < 3 {
                    self.jobs.push((false, false));
                    out.accepted = true;
                }
            }
            Finish(back) | Cancel(back) | Exit(back) => {
                if let Some((done, exited)) = self.jobs.iter_mut().rev().nth(back) {
                    let flag = if matches!(op, Exit(_)) { exited } else { done };
                    out.accepted = !*flag;
                    *flag = true;
                }
            }
            Reopen | Shutdown => {
                self.abandoned += self.pending.len();
                self.pending.clear();
                for (done, exited) in &mut self.jobs {
                    if !*done {
                        out.cancelled += 1;
                    }
                    (*done, *exited) = (true, true);
                }
                out.accepted = true;
                out.closed = op == Shutdown;
            }
        }
        out.occupied = self.used();
        out.pending = self.pending.len();
        out.abandoned = self.abandoned;
        out
    }
}

struct Candidate {
    rt: Runtime,
    window: WindowId,
    mount: MountId,
    stale: MountId,
    pool: CompletionPool<3>,
    tickets: Vec<CompletionTicket>,
}

impl Candidate {
    /// <summary>只允許一個活躍視窗位置，強制測到已關閉位置的重用。</summary>
    fn new() -> Result<Self, BricksError> {
        let mut rt = Runtime::new(RuntimeBudget {
            max_windows: 1,
            max_mounts_per_window: 1,
            max_intents_per_window: 3,
            max_diagnostics: 2,
        })?;
        let window = rt.create_window()?;
        let mount = rt.mount(window, None)?;
        Ok(Self {
            rt,
            window,
            mount,
            stale: MountId::INVALID,
            pool: CompletionPool::new()?,
            tickets: Vec::new(),
        })
    }

    /// <summary>回呼重新取得可變會話時，原先交付的借用已結束。新訊息只能在後續輪次取出。</summary>
    fn send(&mut self, mount: MountId, seq: i64) -> Result<bool, BricksError> {
        let intent = ComponentIntent::ValueProposed {
            window: self.window,
            mount,
            value_raw: seq,
        };
        Ok(self
            .rt
            .window_mut(self.window)
            .ok_or(BricksError::stale("replay.send"))?
            .enqueue_intent(intent)
            .is_ok())
    }

    /// <summary>以實際的完成票處理延遲回覆。重建完成池後仍保留舊票供後續重播。</summary>
    fn apply(&mut self, op: Command, seq: i64) -> Result<Observation, BricksError> {
        use Command::*;
        let mut out = Observation::default();
        match op {
            Send => out.accepted = self.send(self.mount, seq)?,
            Stale => out.accepted = self.send(self.stale, seq)?,
            Remount => {
                self.stale = self.mount;
                out.accepted = self
                    .rt
                    .window_mut(self.window)
                    .ok_or(BricksError::stale("replay.unmount"))?
                    .unmount(self.mount);
                self.mount = self.rt.mount(self.window, None)?;
            }
            Drain | Reenter => {
                let next = self
                    .rt
                    .window_mut(self.window)
                    .ok_or(BricksError::stale("replay.drain"))?
                    .take_intent();
                if let Some(ComponentIntent::ValueProposed { value_raw, .. }) = next {
                    out.delivered = Some(value_raw);
                    out.accepted = op == Drain || self.send(self.mount, seq)?;
                }
            }
            Reserve => {
                if let Ok(ticket) = self.pool.reserve(RequestId::try_from(seq as u64)?) {
                    self.tickets.push(ticket);
                    out.accepted = true;
                }
            }
            Finish(back) | Cancel(back) | Exit(back) => {
                if let Some(&ticket) = self.tickets.iter().rev().nth(back) {
                    out.accepted = match op {
                        Finish(_) => self.pool.settle(ticket, Terminal::Completed),
                        Cancel(_) => self.pool.settle(ticket, Terminal::Cancelled),
                        _ => self.pool.worker_exited(ticket),
                    };
                }
            }
            Reopen | Shutdown => {
                out.cancelled = self.pool.begin_close();
                for &t in self.tickets.iter().rev() {
                    self.pool.worker_exited(t);
                }
                out.accepted = self.pool.is_closed();
                if op == Reopen {
                    self.rt
                        .window_mut(self.window)
                        .ok_or(BricksError::stale("replay.close"))?
                        .finish_close();
                    self.stale = self.mount;
                    self.window = self.rt.create_window()?;
                    self.mount = self.rt.mount(self.window, None)?;
                    self.pool = CompletionPool::new()?;
                } else {
                    self.rt.finish_shutdown(None);
                    out.closed = self.rt.state() == bricks_behavior::RuntimeState::Closed;
                }
            }
        }
        let session = self
            .rt
            .window(self.window)
            .ok_or(BricksError::stale("replay.window"))?;
        out.occupied = self.pool.occupied();
        out.pending = session.pending_intent_count();
        out.abandoned = self.rt.abandoned_intents_total();
        Ok(out)
    }
}

/// <summary>回傳第一個分歧的步驟與欄位。負對照只改動觀察值，模擬舊實作換代時遺失未交付總數。</summary>
fn replay(steps: &[Command], negative: bool) -> Result<Option<(usize, &'static str)>, BricksError> {
    let mut expected = Reference::default();
    let mut actual = Candidate::new()?;
    for (i, &op) in steps.iter().enumerate() {
        let seq = i as i64 + 1;
        let want = expected.apply(op, seq);
        let mut got = actual.apply(op, seq)?;
        if negative && op == Command::Reopen {
            got.abandoned = 0;
        }
        let differences = [
            ("accepted", got.accepted != want.accepted),
            ("delivered", got.delivered != want.delivered),
            ("pending", got.pending != want.pending),
            ("abandoned", got.abandoned != want.abandoned),
            ("occupied", got.occupied != want.occupied),
            ("cancelled", got.cancelled != want.cancelled),
            ("closed", got.closed != want.closed),
        ];
        if let Some((name, _)) = differences.into_iter().find(|(_, diff)| *diff) {
            return Ok(Some((i, name)));
        }
    }
    Ok(None)
}

/// <summary>LC-14。每個種子固定兩百步，最後再關閉一次。分歧時只接受同欄位的縮減樣本。</summary>
#[test]
fn reentrant_session_and_completion_history() -> Result<(), BricksError> {
    use Command::*;
    for seed in 1..=100u64 {
        let mut state = seed;
        let mut steps = Vec::new();
        for _ in 0..200 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let back = ((state >> 40) % 4) as usize;
            steps.push(match (state >> 32) % 20 {
                0 => Reopen,
                1 => Stale,
                2 => Remount,
                3 | 4 => Drain,
                5 | 6 => Reenter,
                7..=10 => Reserve,
                11 | 12 => Finish(back),
                13 | 14 => Cancel(back),
                15 | 16 => Exit(back),
                _ => Send,
            });
        }
        steps.push(Shutdown);
        if let Some((at, field)) = replay(&steps, false)? {
            let reduced = shrink_replay(
                &steps[..=at],
                |s| matches!(replay(s,false),Ok(Some((_,name))) if name==field),
            );
            panic!("seed={seed} step={at} field={field} replay={reduced:?}");
        }
    }
    Ok(())
}

/// <summary>確定縮減器找到最早的帳目分歧，移除任一剩餘步驟就不再出錯。</summary>
#[test]
fn reduce_missing_accounting_to_two_commands() -> Result<(), BricksError> {
    use Command::*;
    let steps = [
        Reserve,
        Remount,
        Finish(0),
        Exit(0),
        Send,
        Reenter,
        Stale,
        Send,
        Reopen,
        Drain,
    ];
    assert_eq!(replay(&steps, true)?, Some((8, "abandoned")));
    let reduced = shrink_replay(&steps, |s| {
        matches!(replay(s, true), Ok(Some((_, "abandoned"))))
    })
    .ok_or(BricksError::invalid("replay.missing"))?;
    assert_eq!(reduced, [Send, Reopen]);
    assert_eq!(replay(&reduced, false)?, None);
    assert_eq!(shrink_replay(&steps, |_| false), None);
    assert_eq!(shrink_replay(&steps, |_| true), Some(Vec::new()));
    Ok(())
}
