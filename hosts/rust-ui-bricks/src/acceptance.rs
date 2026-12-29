//! 逐項驅動圖鑑中的公開範例。只觀察繪製、可及性樹和輸出命令，驗收端不持有範例資料。
pub mod readback;
use crate::{
    Theme, View, catalog,
    components::COMPONENT_REGISTRY,
    egui::{self, Context, Event, FullOutput, Pos2, Rect, Shape, vec2},
    show, skin,
};

/// <summary>按實際繪製的順序記錄文字和可操作節點。</summary>
#[derive(Default)]
pub struct Observation {
    pub labels: Vec<(String, Pos2)>,
    pub text: Vec<(String, Pos2)>,
}
impl Observation {
    /// <summary>以文字中心作為複合控制項的備援命中位置。</summary>
    fn collect(&mut self, shape: &Shape, clip: Rect) {
        match shape {
            Shape::Text(label) => {
                let center = label.pos + label.galley.size() * 0.5;
                if clip.contains(center) {
                    self.text.push((label.galley.text().to_string(), center));
                }
            }
            Shape::Vec(parts) => {
                for part in parts {
                    self.collect(part, clip);
                }
            }
            _ => {}
        }
    }
    /// <summary>無效或已裁剪的輔助節點不能代替可見的控制項。</summary>
    pub fn read(output: &FullOutput) -> Self {
        let mut state = Self::default();
        for part in &output.shapes {
            state.collect(&part.shape, part.clip_rect);
        }
        if let Some(tree) = &output.platform_output.accesskit_update {
            for (_, node) in &tree.nodes {
                if let (Some(name), Some(b)) = (node.label(), node.bounds())
                    && !node.is_disabled()
                {
                    state.labels.push((
                        name.to_string(),
                        egui::pos2((b.x0 + b.x1) as f32 * 0.5, (b.y0 + b.y1) as f32 * 0.5),
                    ));
                }
            }
        }
        state
    }
}

pub const WIDTH: usize = 560;
pub const HEIGHT: usize = 620;
type Draw = Box<dyn FnMut(&mut View<'_>)>;
/// <summary>每次掛載有自己的模型、時鐘和輸入，元件間僅共用字型和紋理。</summary>
pub struct Scene {
    pub ctx: Context,
    pub canvas: crate::Canvas,
    pub id: &'static str,
    draw: Draw,
    title: &'static str,
    time: f64,
    pub theme: Theme,
}
impl Scene {
    /// <summary>建立獨立上下文並啟用可及性觀察。</summary>
    pub fn new() -> Self {
        let ctx = Context::default();
        skin::fonts(&ctx);
        ctx.enable_accesskit();
        Self {
            ctx,
            canvas: Default::default(),
            id: "",
            title: "",
            draw: Box::new(|_| {}),
            time: 0.,
            theme: Theme::Frost,
        }
    }
    /// <summary>只接受已提供真實範例的登錄鍵。清除上一個範例的焦點及彈層。</summary>
    pub fn mount(&mut self, id: &str) -> Result<(), String> {
        let entry = COMPONENT_REGISTRY
            .iter()
            .find(|item| item.id == id)
            .ok_or("找不到登錄鍵")?;
        // 舊劇本會驗證相依控制項的連動，例如改變乘客人數後讀取總價。
        // 這些操作對應圖鑑的公開組合範例，單件與組合另由圖鑑逐項驗證。
        let scene = catalog::entries()
            .iter()
            .find(|e| e.example.kinds.len() > 1 && e.example.kinds.contains(&entry.kind));
        // 航班篩選也會使用文字欄位、空結果和標籤。旅客姓名、清除搜尋與近車站標籤各有自己的單件劇本。
        let example_id = match entry.id {
            "bricks.text_field" | "bricks.empty_state" | "bricks.tag" => entry.id,
            _ => scene.map_or(entry.id, |e| e.id),
        };
        self.draw = Box::new(catalog::preview(example_id).ok_or("找不到元件")?);
        self.id = entry.id;
        self.title = entry.display_name;
        self.ctx.memory_mut(|m| m.data.clear());
        Ok(())
    }
    /// <summary>使用對外提供的根頁、卡片和元件，所有互動必須來自輸入回合。</summary>
    pub fn frame(&mut self, events: Vec<Event>, dt: f64) -> FullOutput {
        self.time += dt;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(WIDTH as f32, HEIGHT as f32),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let out = self.ctx.run(input, |ctx| {
            show(ctx, &mut self.theme, |ui| {
                ui.card(self.id, |card| {
                    card.section(crate::Icon::Tiles, self.title);
                    (self.draw)(card);
                });
            })
        });
        self.canvas.update(&out.textures_delta);
        out
    }
}
impl Default for Scene {
    /// <summary>預設使用明亮的冰川主題。</summary>
    fn default() -> Self {
        Self::new()
    }
}

/// <summary>每個案例對應一個穩定元件鍵。點擊使用當幀座標，拖曳使用固定起訖點。</summary>
#[derive(Clone, Copy)]
pub struct Case {
    pub id: &'static str,
    pub script: &'static str,
    pub expected: &'static str,
}
/// <summary>依登錄順序嚴格核對，不可用重複項或缺少操作的資料列補足總數。</summary>
pub fn cases() -> Result<Vec<Case>, String> {
    let rows: Vec<_> = include_str!("cases.tsv").lines().collect();
    if rows.len() != COMPONENT_REGISTRY.len() {
        return Err("配對情境數量不符".into());
    }
    COMPONENT_REGISTRY
        .iter()
        .zip(rows)
        .map(|(entry, row)| {
            let mut fields = row.split('\t');
            let key = fields.next();
            let script = fields.next().ok_or("缺少操作")?;
            let expected = fields.next().ok_or("缺少條件")?;
            if key != entry.id.strip_prefix("bricks.")
                || script.is_empty()
                || expected.is_empty()
                || fields.next().is_some()
            {
                return Err(format!("驗收資料與元件不符 {}", entry.id));
            }
            Ok(Case {
                id: entry.id,
                script,
                expected,
            })
        })
        .collect()
}
impl Observation {
    /// <summary>優先使用可操作的輔助節點，繪製文字可供分段元件的個別選項定位。</summary>
    fn locate(&self, target: &str) -> Result<Pos2, String> {
        self.labels
            .iter()
            .chain(&self.text)
            .find(|(label, _)| label == target)
            .map(|(_, pos)| *pos)
            .ok_or_else(|| format!("缺少目標 {target}"))
    }
    /// <summary>比較操作前後的文字或幾何次序。初始畫面就符合的條件不能當作成功操作。</summary>
    fn matches(&self, expr: &str, original: &Self) -> bool {
        let contains = |word: &str| self.text.iter().any(|(label, _)| label.contains(word));
        if let Some(word) = expr.strip_prefix('!') {
            return !contains(word);
        }
        if let Some(word) = expr.strip_prefix("##") {
            return self.text.iter().filter(|(t, _)| t == word).count() > 1;
        }
        if let Some(word) = expr.strip_prefix('>') {
            return matches!((self.locate(word),original.locate(word)),(Ok(a),Ok(b)) if a.x>b.x+30.);
        }
        if let Some(pair) = expr.strip_prefix('^')
            && let Some((a, b)) = pair.split_once('<')
        {
            let index = |key: &str| self.text.iter().position(|(t, _)| t == key);
            return matches!((index(a),index(b)),(Some(x),Some(y)) if x<y);
        }
        contains(expr)
    }
}

pub use crate::Input;
/// <summary>解析劇本中的邏輯點，不接受超出驗收畫布的操作。</summary>
fn point(key: &str) -> Result<Pos2, String> {
    let (x, y) = key.split_once(',').ok_or("缺少座標")?;
    let p = egui::pos2(
        x.parse().map_err(|_| "無效橫座標")?,
        y.parse().map_err(|_| "無效縱座標")?,
    );
    if !(0.0..WIDTH as f32).contains(&p.x) || !(0.0..HEIGHT as f32).contains(&p.y) {
        return Err("操作超出畫布".into());
    }
    Ok(p)
}
/// <summary>一次只交付一筆輸入，包含真實指標的按住、移動和放開次序。</summary>
fn expand(token: &str, obs: &Observation) -> Result<Vec<Input>, String> {
    use Input::*;
    if let Some(text) = token.strip_prefix('=') {
        return Ok(vec![Text(text.to_string())]);
    }
    if token == "%" {
        return Ok(vec![Move(egui::pos2(105., 135.)), Wheel(-420.)]);
    }
    if let Some(label) = token.strip_prefix('~') {
        return if label.is_empty() {
            Ok(vec![])
        } else {
            Ok(vec![Move(obs.locate(label)?)])
        };
    }
    let (start, end) = if let Some(raw) = token.strip_prefix('@') {
        if let Some((a, b)) = raw.split_once('>') {
            (point(a)?, point(b)?)
        } else {
            (point(raw)?, point(raw)?)
        }
    } else {
        let p = obs.locate(token)?;
        (p, p)
    };
    let mut events = vec![Move(start), Button(start, true)];
    if start != end {
        events.extend([Move(start.lerp(end, 0.3)), Move(end)]);
    }
    events.push(Button(end, false));
    Ok(events)
}

/// <summary>資料和輸入分兩個方向流動。宿主必須先交還上一筆事件或繪製確認才能繼續。</summary>
#[derive(Debug)]
pub enum Step {
    Send(Input),
    Draw(Vec<u8>),
    Done,
}
/// <summary>一次驗收只建立一個視窗，由框架的事件迴圈驅動。</summary>
pub struct Suite {
    directory: Option<std::path::PathBuf>,
    readback: Option<readback::Request>,
    scene: Scene,
    cases: std::collections::VecDeque<Case>,
    tokens: std::collections::VecDeque<&'static str>,
    events: std::collections::VecDeque<Input>,
    frame: Option<FullOutput>,
    observed: Observation,
    baseline: Observation,
    pending: Option<Input>,
    painting: bool,
    first: Option<u64>,
    events_sent: usize,
    last_hash: Option<u64>,
    host: &'static str,
}
/// <summary>對畫布的全部通道做可重現的回歸指紋，用於比對同一部機器上的五個宿主。</summary>
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, &v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    })
}
impl Suite {
    /// <summary>建立單次執行，選用環境變數切換到同一組深色重播。</summary>
    pub fn new(host: &'static str) -> Result<Self, String> {
        let mut scene = Scene::new();
        if std::env::var_os("BRICKS_DARK").is_some() {
            scene.theme = Theme::Midnight;
        }
        Ok(Self {
            scene,
            directory: readback::output(host)?,
            readback: None,
            cases: cases()?.into(),
            tokens: Default::default(),
            events: Default::default(),
            frame: None,
            observed: Default::default(),
            baseline: Default::default(),
            pending: None,
            painting: false,
            first: None,
            events_sent: 0,
            last_hash: None,
            host,
        })
    }
    /// <summary>讀取本次預期圖像。初始和操作後畫面都會送交框架。</summary>
    fn draw(&mut self, frame: FullOutput) -> Result<(u64, Vec<u8>), String> {
        let bytes = self
            .scene
            .canvas
            .paint(&self.scene.ctx, frame, [WIDTH, HEIGHT])?;
        if bytes
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel == &bytes[..4])
        {
            return Err("畫布無內容".into());
        }
        let hash = fingerprint(&bytes);
        let phase = if self.first.is_none() {
            "before"
        } else {
            "after"
        };
        self.retain_source(phase, hash, &bytes);
        if let Some(root) = std::env::var_os("BRICKS_SNAPSHOTS") {
            let name = format!("{}-{phase}.png", self.scene.id);
            crate::write_png(
                std::path::Path::new(&root).join(name),
                WIDTH,
                HEIGHT,
                &bytes,
            )
            .map_err(|e| e.to_string())?;
        }
        self.painting = true;
        Ok((hash, bytes))
    }
    /// <summary>讓宿主將繪製回覆綁定至當前情境。未送出畫布或已確認時不能取用舊資料。</summary>
    pub fn pending_frame(&self) -> Option<(&'static str, &'static str, u64)> {
        if !self.painting {
            return None;
        }
        let (phase, hash) = match self.last_hash {
            Some(hash) => ("after", hash),
            None => ("before", self.first?),
        };
        Some((self.scene.id, phase, hash))
    }
    /// <summary>等待宿主確認已經處理本幀。只有完整交付前後兩次畫面才會輸出通過記錄。</summary>
    pub fn advance(&mut self, received: Option<Input>) -> Result<Step, String> {
        if self.readback.is_some() {
            return Err("上一張畫面尚未完成核對".into());
        }
        if received != self.pending.take() {
            return Err(format!("{} 宿主事件不符 {received:?}", self.scene.id));
        }
        if let Some(input) = received {
            self.events_sent += 1;
            self.frame = Some(self.scene.frame(vec![input.event()], 0.025));
            if self.events.is_empty() {
                self.settle(0.2);
            }
        } else if self.painting {
            self.painting = false;
            if let Some(after) = self.last_hash.take() {
                let item = self.cases.pop_front().ok_or("案例順序錯誤")?;
                let before = self.first.take().ok_or("缺少初始畫面")?;
                println!(
                    "BRICKS\t{}\t{}\t{}\t{before:016x}\t{:016x}\t{}\t{}",
                    self.host, item.id, self.events_sent, after, item.script, item.expected
                );
            }
        }
        let Some(&current) = self.cases.front() else {
            return Ok(Step::Done);
        };
        if self.first.is_none() {
            self.scene.mount(current.id)?;
            self.scene.frame(vec![Event::PointerGone], 0.05);
            for _ in 0..2 {
                self.scene.frame(vec![], 0.05);
            }
            let first = self.scene.frame(vec![], 0.05);
            // 文字樹可以正常而畫面只有缺字框，必須向本幀字型查詢實際字形。
            if !self
                .scene
                .ctx
                .fonts_mut(|fonts| fonts.has_glyph(&egui::FontId::proportional(14.), '磚'))
            {
                return Err("請安裝支援繁體中文的字型後重跑".into());
            }
            self.observed = Observation::read(&first);
            self.baseline = Observation::read(&first);
            self.tokens = current.script.split('|').collect();
            self.events_sent = 0;
            let (hash, pixels) = self.draw(first)?;
            self.first = Some(hash);
            return Ok(Step::Draw(pixels));
        }
        while self.events.is_empty() {
            let Some(token) = self.tokens.pop_front() else {
                if std::env::var_os("BRICKS_DIAGNOSTICS").is_some() {
                    eprintln!(
                        "{}\t{}",
                        current.id,
                        self.observed
                            .text
                            .iter()
                            .map(|(text, _)| text.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ")
                    );
                }
                for exp in current.expected.split('&') {
                    if self.baseline.matches(exp, &self.baseline)
                        || !self.observed.matches(exp, &self.baseline)
                    {
                        return Err(format!(
                            "{} 未符合 {exp}，實際 {:?}",
                            current.id, self.observed.text
                        ));
                    }
                }
                let output = self.frame.take().ok_or("未交付事件")?;
                let (hash, pixels) = self.draw(output)?;
                if Some(hash) == self.first || self.events_sent == 0 {
                    return Err(format!("{} 缺少操作結果", current.id));
                }
                self.last_hash = Some(hash);
                return Ok(Step::Draw(pixels));
            };
            if let Some(check) = token.strip_prefix('?') {
                if !self.observed.matches(check, &self.baseline) {
                    return Err(format!("中間狀態未出現 {check}"));
                }
                self.baseline = std::mem::take(&mut self.observed);
                self.observed = Observation::read(self.frame.as_ref().ok_or("缺少中間畫面")?);
            } else if token == "~" {
                self.settle(0.8);
            } else {
                self.events = expand(token, &self.observed)?.into();
                if token.starts_with('~') {
                    self.tokens.push_front("~");
                }
            }
        }
        self.pending = self.events.pop_front();
        Ok(Step::Send(self.pending.clone().ok_or("缺少輸入")?))
    }
    /// <summary>跨過浮層的等待時間，時鐘由回合控制，和機器繪圖速度無關。</summary>
    fn settle(&mut self, delay: f64) {
        for _ in 0..4 {
            let frame = self.scene.frame(vec![], delay / 4.);
            self.observed = Observation::read(&frame);
            self.frame = Some(frame);
        }
    }
    /// <summary>同步事件宿主可在每次繪製回呼內完整消費下一段輸入。</summary>
    pub fn paint_next(
        &mut self,
        mut deliver: impl FnMut(Input) -> Result<Input, String>,
    ) -> Result<Option<Vec<u8>>, String> {
        let mut response = None;
        loop {
            match self.advance(response.take())? {
                Step::Done => return Ok(None),
                Step::Draw(pixels) => return Ok(Some(pixels)),
                Step::Send(input) => response = Some(deliver(input)?),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// <summary>宿主漏回事件、重複回覆或改寫內容，一律終止本次驗收。</summary>
    #[test]
    fn rejects_mismatched_host_input() -> Result<(), String> {
        let mut suite = Suite::new("試驗")?;
        assert!(suite.advance(Some(Input::Wheel(10.))).is_err());
        suite.pending = Some(Input::Text("鏽".into()));
        assert!(suite.advance(None).is_err());
        suite.pending = Some(Input::Text("鏽".into()));
        assert!(suite.advance(Some(Input::Text("磚".into()))).is_err());
        Ok(())
    }

    /// <summary>畫布外座標與非數字位置不能誤觸其他元件。</summary>
    #[test]
    fn invalid_targets_do_not_dispatch() {
        for token in ["@-1,128", "@120,680", "@NaN,200", "@12,17>800,2", "未顯示"] {
            assert!(expand(token, &Observation::default()).is_err(), "{token}");
        }
    }
}
