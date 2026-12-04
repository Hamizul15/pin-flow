use eframe::egui;

fn main() -> eframe::Result<()> {
    let title = std::env::args().nth(1).unwrap_or_else(|| "PinFlow test window".into());
    eframe::run_native(
        &title,
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([520.0,360.0]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(TestWindow))),
    )
}
struct TestWindow;
impl eframe::App for TestWindow {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx,|ui| {
            ui.heading("PinFlow test window");
            ui.label("Use this window to check pinning and layout restoration.");
        });
    }
}
