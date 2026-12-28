//! 一次安裝凍結編輯區和操作區兩個目標。頁面序列、請求和目標處置各自獨立。
use super::*;
use bricks_resolve::{SnapshotBuildOptions, encode_binary_snapshot};
use bricks_tokens::RequestId;
use std::fmt::Write;

/// <summary>協議的摘要和頁面權杖一律使用小寫十六進位字串。</summary>
pub(super) fn encoded(bytes: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// <summary>只解碼固定長度、小寫且無前綴的權杖。</summary>
pub(super) fn decode(text: &str) -> Result<[u8; 32], BricksError> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(BricksError::invalid("bridge.token"));
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)
            .map_err(|_| BricksError::invalid("bridge.token"))?;
    }
    Ok(bytes)
}

/// <summary>使用正規十進位字串維持完整識別精度，零、符號及前導零一律拒絕。</summary>
pub(super) fn number(text: &str) -> Result<u64, BricksError> {
    if text.len() > 20 || text.starts_with('0') || !text.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BricksError::invalid("bridge.number"));
    }
    text.parse()
        .map_err(|_| BricksError::invalid("bridge.number"))
}

/// <summary>以排序固定的資料序列計算摘要，不包含可變的名稱或回饋訊息。</summary>
fn digest(value: &Value) -> Result<String, BricksError> {
    let bytes = serde_json::to_vec(value).map_err(|_| BricksError::format("bridge.manifest"))?;
    Ok(encoded(&Sha256::digest(&bytes)))
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub(super) mount: String,
    pub(super) request: String,
    publication: String,
    environment: String,
    serial: String,
    baseline: bool,
    manifest: String,
    targets: String,
}

impl Receipt {
    /// <summary>在複製及計算命令摘要前拒絕超長輸入。內容是否相同仍以已凍結的完整票比對。</summary>
    pub(super) fn oversized(&self) -> bool {
        [
            &self.mount,
            &self.request,
            &self.publication,
            &self.environment,
            &self.serial,
        ]
        .iter()
        .any(|v| v.len() > 20)
            || self.manifest.len() > 64
            || self.targets.len() > 64
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum State {
    Pending,
    Applied,
    Released,
}

pub(super) struct Batch {
    tickets: [Receipt; 2],
    states: [State; 2],
}

impl Batch {
    /// <summary>凍結目標、序列及樣式內容。編輯區和當前操作區同步更新，故沿用同一輪序號。</summary>
    pub(super) fn new(
        data: &Value,
        spec: &bricks_resolve::ThemeSpec,
        request: RequestId,
        baseline: bool,
        pane: MountId,
    ) -> Result<Self, BricksError> {
        let (_, ids) =
            encode_binary_snapshot(spec, SnapshotBuildOptions::default_for("desktop.workbench"))?;
        let serial = request.raw().to_string();
        let groups = pane.raw().to_string();
        let publication = data["publication"]
            .as_str()
            .ok_or_else(|| BricksError::invalid("bridge.publication"))?;
        let environment = data["environment"]
            .as_str()
            .ok_or_else(|| BricksError::invalid("bridge.environment"))?;
        let manifest = digest(&json!({
            "borderWidth": data["borderWidth"], "colors": data["colors"],
            "pad": data["pad"], "radius": data["radius"]
        }))?;
        let targets = digest(&json!([
            publication,
            environment,
            encoded(&ids.resolved_id),
            encoded(&ids.snapshot_id),
            manifest,
            [["1", serial], [groups, serial]]
        ]))?;
        let tickets = ["1", groups.as_str()].map(|mount| Receipt {
            mount: mount.into(),
            request: request.raw().to_string(),
            serial: serial.clone(),
            publication: publication.into(),
            environment: environment.into(),
            baseline,
            manifest: manifest.clone(),
            targets: targets.clone(),
        });
        Ok(Self {
            tickets,
            states: [State::Pending; 2],
        })
    }

    /// <summary>已凍結集合不受後續釋放影響。</summary>
    pub(super) fn tickets(&self) -> &[Receipt; 2] {
        &self.tickets
    }

    /// <summary>同一目標重複確認不得替另一個目標投票。</summary>
    pub(super) fn applied(&mut self, ticket: &Receipt) -> Result<bool, BricksError> {
        let i = self
            .tickets
            .iter()
            .position(|t| t == ticket)
            .ok_or_else(|| BricksError::stale("bridge.receipt"))?;
        if self.states[i] != State::Pending {
            return Err(BricksError::stale("bridge.target"));
        }
        self.states[i] = State::Applied;
        Ok(!self.states.contains(&State::Pending))
    }

    /// <summary>由 Rust 在整頁撤銷或已核對原票和卸載許可後呼叫，前端沒有豁免確認的命令。</summary>
    pub(super) fn release(&mut self, mount: MountId) -> Result<bool, BricksError> {
        let i = self
            .tickets
            .iter()
            .position(|t| t.mount == mount.raw().to_string())
            .ok_or_else(|| BricksError::stale("bridge.mount"))?;
        self.states[i] = State::Released;
        Ok(!self.states.contains(&State::Pending))
    }

    /// <summary>重載檢查點用於驗證只有一個區塊確認時仍保留前次穩定版。</summary>
    pub(super) fn half_applied(&self) -> bool {
        self.states == [State::Applied, State::Pending]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>LC-21、INV-17。確認只有原始集合的有效票可以交付，銷毀不會製造虛假套用。</summary>
    #[test]
    fn released_targets_and_wrong_metadata() -> Result<(), BricksError> {
        let mut session = Session::new(
            Workbench::at(Screen::Records, std::path::PathBuf::new())?,
            false,
        )?;
        session.bridge.begin_handshake(
            HandshakeRequest {
                protocol_major: 1,
                protocol_minor: 0,
                frontend_catalog: CatalogVersion { major: 1, minor: 0 },
                client_challenge: [1; 32],
                frontend_has_uncovered_entries: false,
            },
            [2; 32],
        )?;
        session.projection()?;
        let mut batch = session
            .batch
            .take()
            .ok_or_else(|| BricksError::invalid("test.batch"))?;
        let original = batch.tickets.clone();
        // 凍結後禁止再簽發另一組目標。先確認一個、關閉另一個不能改動原始票。
        let mut pair = Batch {
            tickets: original.clone(),
            states: [State::Pending; 2],
        };
        assert!(!pair.applied(&original[0])?);
        assert!(session.projection().is_err());
        assert!(pair.release(MountId::try_from(2)?)?);
        assert!(pair.applied(&original[1]).is_err());
        assert_eq!(pair.tickets, original);
        for key in [
            "targets",
            "manifest",
            "request",
            "publication",
            "environment",
            "serial",
        ] {
            let mut invalid = json!(original[0]);
            invalid[key] = json!("wrong");
            let ticket =
                serde_json::from_value(invalid).map_err(|_| BricksError::format("test.ticket"))?;
            assert!(batch.applied(&ticket).is_err());
        }
        let mut wrong = original[0].clone();
        wrong.baseline = !wrong.baseline;
        assert!(batch.applied(&wrong).is_err());
        assert!(!batch.release(MountId::try_from(2)?)?);
        assert!(batch.applied(&original[1]).is_err());
        assert!(batch.applied(&original[0])?);
        assert_eq!(batch.tickets, original);
        assert!(batch.release(MountId::try_from(1)?)?);
        assert_eq!(batch.states, [State::Released; 2]);
        Ok(())
    }
}
