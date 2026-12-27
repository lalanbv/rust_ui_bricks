//! 使用應用的原生視窗驗證每一份操作前後的紋理。
use rust_ui_bricks::{
    acceptance::{HEIGHT, Input, Step, Suite, WIDTH},
    eframe,
    egui::{self, Event},
};
struct App {
    suite: Suite,
    texture: Option<egui::TextureHandle>,
    next: Option<Event>,
}
impl eframe::App for App {
    /// <summary>隔離測試視窗中的真實指標，逐幀送入操作軌跡。</summary>
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events = self.next.take().into_iter().collect();
    }
    /// <summary>從原生輸入回合讀回事件，繪製後才允許下一筆動作。</summary>
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let input = ctx.input(|i| {
            i.raw.events.iter().find_map(|event| match event {
                Event::PointerMoved(p) => Some(Input::Move(*p)),
                Event::PointerButton { pos, pressed, .. } => Some(Input::Button(*pos, *pressed)),
                Event::MouseWheel { delta, .. } => Some(Input::Wheel(delta.y)),
                Event::Text(t) => Some(Input::Text(t.clone())),
                _ => None,
            })
        });
        match self.suite.advance(input) {
            Ok(Step::Send(e)) => self.next = Some(e.event()),
            Ok(Step::Draw(bytes)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([WIDTH, HEIGHT], &bytes);
                self.texture = Some(ctx.load_texture("bricks", image, Default::default()));
            }
            Ok(Step::Done) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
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
            Ok(Box::new(App {
                suite: Suite::new("Egui")?,
                texture: None,
                next: None,
            }))
        }),
    )
}
