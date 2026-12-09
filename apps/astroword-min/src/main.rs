//! Astroword: the smallest window that shows the matn and lets it be written.
//!
//! It stands on egui alone, with no part of the desktop shell, so it builds where the full
//! application's framework crates cannot.

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 820.0]).with_title("Astroword"),
        ..Default::default()
    };
    eframe::run_native(
        "Astroword",
        options,
        Box::new(|cc| {
            install_arabic(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}

/// egui's own faces carry no Arabic letters: the page needs one that does.
fn install_arabic(ctx: &egui::Context) {
    const CANDIDATES: [&str; 3] = [
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/home/sandbox/.fonts/Amiri-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in CANDIDATES {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("arabic".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().insert(0, "arabic".to_owned());
        }
        ctx.set_fonts(fonts);
        return;
    }
}

struct App {
    text: String,
    note_style: &'static str,
}

impl App {
    fn new() -> Self {
        Self {
            text: "قال المصنف رحمه الله: التوحيد إفراد الله بالعبادة، وهو أول واجب على المكلف.".to_owned(), note_style: "numbered"
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Astroword");
                ui.separator();
                if ui.button("آية").clicked() {
                    self.text.push_str(" ﴿ ﴾ ");
                }
                if ui.button("حاشية").clicked() {
                    self.text.push_str(" [حاشية] ");
                }
                ui.separator();
                if ui.button(format!("نوع الحواشي: {}", if self.note_style == "numbered" { "أرقام" } else { "شريط الهامش" })).clicked()
                {
                    self.note_style = if self.note_style == "numbered" { "margin" } else { "numbered" };
                }
                ui.separator();
                // What the buffer actually holds, so typing can be checked and not assumed.
                let head: String = self.text.chars().take(10).map(|c| format!("{:04X} ", c as u32)).collect();
                ui.label(egui::RichText::new(head).monospace().size(11.0));
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    let height = ui.available_height().max(600.0);
                    ui.add_sized(
                        [ui.available_width(), height],
                        egui::TextEdit::multiline(&mut self.text).desired_width(f32::INFINITY).hint_text("اكتب هنا…"),
                    );
                });
            });
        });
    }
}
