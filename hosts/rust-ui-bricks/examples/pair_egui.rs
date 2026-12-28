//! 使用應用的原生視窗驗證每一份操作前後的紋理。
#[path = "pair_egui/readback.rs"]
mod readback;
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Step, Suite, WIDTH},
    eframe,
    egui::{self, Event},
};
struct App {
    suite: Suite,
    texture: Option<egui::TextureHandle>,
    next: Option<Event>,
    display: Option<readback::Display>,
}
impl eframe::App for App {
    /// <summary>隔離測試視窗中的真實指標，逐幀送入操作軌跡。</summary>
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        // 保留這個視窗自己的繪製回覆，仍由驗收劇本獨占輸入。
        input
            .events
            .retain(|e| self.display.is_some() && matches!(e, Event::Screenshot { .. }));
        input.events.extend(self.next.take());
    }
    /// <summary>從原生輸入回合讀回事件，繪製後才允許下一筆動作。</summary>
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Err(error) = self.step(ctx, frame) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        if let Some(tex) = &self.texture {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.image(tex);
                });
        }
        ctx.request_repaint();
    }
}
impl App {
    /// <summary>啟用讀回時保留紋理至回覆通過，等候期間不消耗事件或前進案例。</summary>
    fn step(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Result<(), String> {
        if let Some(display) = &mut self.display {
            if frame.gl().is_none() {
                return Err("需要原生 OpenGL 視窗".into());
            }
            if !display.ready(ctx, &mut self.suite)? {
                return Ok(());
            }
        }
        let input = ctx.input(|i| {
            i.raw.events.iter().find_map(|event| match event {
                Event::PointerMoved(p) => Some(Input::Move(*p)),
                Event::PointerButton { pos, pressed, .. } => Some(Input::Button(*pos, *pressed)),
                Event::MouseWheel { delta, .. } => Some(Input::Wheel(delta.y)),
                Event::Text(t) => Some(Input::Text(t.clone())),
                _ => None,
            })
        });
        match self.suite.advance(input)? {
            Step::Send(e) => self.next = Some(e.event()),
            Step::Draw(bytes) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([WIDTH, HEIGHT], &bytes);
                self.texture = Some(ctx.load_texture("bricks", image, Default::default()));
                if let Some(display) = &mut self.display {
                    display.request(ctx, &self.suite)?;
                }
            }
            Step::Done => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
        Ok(())
    }
}
/// <summary>視窗尺寸與驗收的邏輯畫布一致。</summary>
fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([WIDTH as f32, HEIGHT as f32]),
        ..Default::default()
    };
    eframe::run_native(
        "鏽磚 · egui",
        opts,
        Box::new(|_| {
            let suite = Suite::new("Egui")?;
            let display = suite.capturing().then(readback::Display::new);
            Ok(Box::new(App {
                suite,
                texture: None,
                next: None,
                display,
            }))
        }),
    )
}
