//! 希沃白板5 Rust 重写版（非官方，从零复刻核心功能）
//! Cross-platform classroom whiteboard: pen / highlighter / eraser / shapes /
//! text / multi-page / undo-redo / backgrounds / zoom-pan / JSON project / PNG export.

use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use serde::{Deserialize, Serialize};

// ---------- data model ----------
pub type Rgba = [u8; 4];

#[derive(Clone, Serialize, Deserialize, Debug)]
pub enum Obj {
    Pen { pts: Vec<[f32; 2]>, widths: Vec<f32>, color: Rgba, alpha: u8 },
    Line { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Rect { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Ellipse { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Arrow { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Text { pos: [f32; 2], text: String, size: f32, color: Rgba },
}

impl Obj {
    fn bbox(&self) -> Rect {
        match self {
            Obj::Pen { pts, .. } => pts.iter().fold(Rect::NOTHING, |r, p| r.union(Rect::from_center_size(Pos2::new(p[0], p[1]), Vec2::splat(4.0)))),
            Obj::Line { a, b, .. } | Obj::Rect { a, b, .. } | Obj::Ellipse { a, b, .. } | Obj::Arrow { a, b, .. } => {
                Rect::from_two_pos(Pos2::new(a[0], a[1]), Pos2::new(b[0], b[1]))
            }
            Obj::Text { pos, text, size, .. } => Rect::from_min_size(
                Pos2::new(pos[0], pos[1]),
                Vec2::new(text.chars().count() as f32 * size * 0.95, size * 1.3),
            ),
        }
    }
    fn translate(&mut self, d: Vec2) {
        let mv = |p: &mut [f32; 2]| { p[0] += d.x; p[1] += d.y; };
        match self {
            Obj::Pen { pts, .. } => pts.iter_mut().for_each(mv),
            Obj::Line { a, b, .. } | Obj::Rect { a, b, .. } | Obj::Ellipse { a, b, .. } | Obj::Arrow { a, b, .. } => { mv(a); mv(b); }
            Obj::Text { pos, .. } => mv(pos),
        }
    }
    fn hit(&self, p: Pos2, tol: f32) -> bool {
        match self {
            Obj::Pen { pts, .. } => pts.windows(2).any(|w| dist_seg(p, Pos2::new(w[0][0], w[0][1]), Pos2::new(w[1][0], w[1][1])) < tol + 6.0),
            Obj::Line { a, b, .. } | Obj::Arrow { a, b, .. } => dist_seg(p, Pos2::new(a[0], a[1]), Pos2::new(b[0], b[1])) < tol + 6.0,
            _ => self.bbox().expand(tol).contains(p),
        }
    }
}

fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() == 0.0 { 0.0 } else { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
    (p - (a + ab * t)).length()
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Bg { White, Blackboard, Grid, Lines }
impl Bg {
    fn base(&self) -> Color32 {
        match self {
            Bg::White | Bg::Grid | Bg::Lines => Color32::from_rgb(250, 250, 247),
            Bg::Blackboard => Color32::from_rgb(38, 74, 58),
        }
    }
    fn name(&self) -> &'static str {
        match self { Bg::White => "白板", Bg::Blackboard => "黑板", Bg::Grid => "网格", Bg::Lines => "横线" }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Page { pub objects: Vec<Obj>, pub bg: Bg }
impl Default for Page { fn default() -> Self { Self { objects: vec![], bg: Bg::White } } }

#[derive(Clone, Serialize, Deserialize)]
pub struct Board { pub pages: Vec<Page> }
impl Default for Board { fn default() -> Self { Self { pages: vec![Page::default()] } } }

#[derive(Clone, Copy, PartialEq)]
enum Tool { Pen, Highlighter, Eraser, Line, Rect, Ellipse, Arrow, Text, Select, Pan }

const PALETTE: &[(&str, Rgba)] = &[
    ("黑", [30, 30, 30, 255]), ("红", [220, 40, 40, 255]), ("蓝", [30, 100, 220, 255]),
    ("绿", [20, 160, 80, 255]), ("橙", [240, 140, 20, 255]), ("紫", [140, 60, 200, 255]),
    ("粉", [240, 110, 170, 255]), ("黄", [245, 200, 30, 255]), ("白", [255, 255, 255, 255]),
    ("灰", [130, 130, 130, 255]),
];

pub struct App {
    board: Board,
    page: usize,
    tool: Tool,
    color: Rgba,
    width: f32,
    zoom: f32,
    pan: Vec2,
    drawing: Option<Obj>,
    drag_start: Option<Pos2>,
    selected: Option<usize>,
    move_last: Option<Pos2>,
    undo: Vec<(usize, Vec<Obj>)>,
    redo: Vec<(usize, Vec<Obj>)>,
    text_edit: Option<(Pos2, String)>,
    file_path: String,
    status: String,
    show_pages: bool,
    frames: u32,
    shot_path: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let demo = std::env::var("SEEWO_DEMO").is_ok();
        let mut app = Self {
            board: Board::default(), page: 0, tool: Tool::Pen,
            color: PALETTE[0].1, width: 4.0, zoom: 1.0, pan: Vec2::ZERO,
            drawing: None, drag_start: None, selected: None, move_last: None,
            undo: vec![], redo: vec![], text_edit: None,
            file_path: "board.json".into(), status: "就绪".into(),
            show_pages: true, frames: 0,
            shot_path: std::env::var("SEEWO_SHOT").ok(),
        };
        if demo { app.seed_demo(); }
        app
    }
}

impl App {
    fn seed_demo(&mut self) {
        // a handwritten-like curve + shapes + text, for screenshot verification
        let mut pts = vec![]; let mut widths = vec![];
        for i in 0..80 {
            let t = i as f32 / 79.0;
            pts.push([120.0 + t * 420.0, 200.0 + (t * 12.0).sin() * 42.0]);
            widths.push(3.0 + (t * 6.28).sin().abs() * 4.0);
        }
        let objs = &mut self.board.pages[0].objects;
        objs.push(Obj::Text { pos: [110.0, 70.0], text: "希沃白板5 · Rust 重写版".into(), size: 34.0, color: [30, 30, 30, 255] });
        objs.push(Obj::Pen { pts, widths, color: [220, 40, 40, 255], alpha: 255 });
        objs.push(Obj::Rect { a: [620.0, 140.0], b: [860.0, 280.0], color: [30, 100, 220, 255], width: 4.0 });
        objs.push(Obj::Ellipse { a: [650.0, 320.0], b: [830.0, 450.0], color: [20, 160, 80, 255], width: 4.0 });
        objs.push(Obj::Arrow { a: [180.0, 380.0], b: [520.0, 380.0], color: [240, 140, 20, 255], width: 5.0 });
        objs.push(Obj::Text { pos: [180.0, 410.0], text: "钢笔 / 图形 / 文本 / 多页".into(), size: 24.0, color: [60, 60, 60, 255] });
        self.board.pages.push(Page { objects: vec![], bg: Bg::Blackboard });
    }
    fn push_undo(&mut self) {
        self.undo.push((self.page, self.board.pages[self.page].objects.clone()));
        if self.undo.len() > 100 { self.undo.remove(0); }
        self.redo.clear();
    }
    fn do_undo(&mut self) {
        if let Some((p, objs)) = self.undo.pop() {
            self.redo.push((p, self.board.pages[p].objects.clone()));
            self.board.pages[p].objects = objs; self.page = p; self.selected = None;
        }
    }
    fn do_redo(&mut self) {
        if let Some((p, objs)) = self.redo.pop() {
            self.undo.push((p, self.board.pages[p].objects.clone()));
            self.board.pages[p].objects = objs; self.page = p; self.selected = None;
        }
    }
    fn save(&mut self) {
        match serde_json::to_string(&self.board) {
            Ok(s) => match std::fs::write(&self.file_path, s) {
                Ok(_) => self.status = format!("已保存 {}", self.file_path),
                Err(e) => self.status = format!("保存失败: {e}"),
            },
            Err(e) => self.status = format!("序列化失败: {e}"),
        }
    }
    fn open(&mut self) {
        match std::fs::read_to_string(&self.file_path) {
            Ok(s) => match serde_json::from_str::<Board>(&s) {
                Ok(b) if !b.pages.is_empty() => { self.board = b; self.page = 0; self.status = format!("已打开 {}", self.file_path); }
                _ => self.status = "打开失败: 文件格式不对".into(),
            },
            Err(e) => self.status = format!("打开失败: {e}"),
        }
    }
    fn export_png(&mut self) {
        let path = "board.png";
        match render_png(&self.board.pages[self.page], 1600, 1000) {
            Ok(img) => match img.save(path) {
                Ok(_) => self.status = format!("已导出 {path}"),
                Err(e) => self.status = format!("导出失败: {e}"),
            },
            Err(e) => self.status = format!("导出失败: {e}"),
        }
    }
}

fn col(c: Rgba) -> Color32 { Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]) }

fn draw_obj(p: &egui::Painter, o: &Obj, origin: Pos2, zoom: f32) {
    let t = |x: f32, y: f32| origin + Vec2::new(x, y) * zoom;
    match o {
        Obj::Pen { pts, widths, color, alpha } => {
            let c = Color32::from_rgba_unmultiplied(color[0], color[1], color[2], *alpha);
            for i in 0..pts.len().saturating_sub(1) {
                let w = widths.get(i).copied().unwrap_or(3.0) * zoom;
                p.line_segment([t(pts[i][0], pts[i][1]), t(pts[i + 1][0], pts[i + 1][1])], Stroke::new(w, c));
                p.circle_filled(t(pts[i][0], pts[i][1]), w / 2.0, c);
            }
        }
        Obj::Line { a, b, color, width } => { p.line_segment([t(a[0], a[1]), t(b[0], b[1])], Stroke::new(width * zoom, col(*color))); }
        Obj::Rect { a, b, color, width } => {
            p.rect_stroke(Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1])), 2.0, Stroke::new(width * zoom, col(*color)));
        }
        Obj::Ellipse { a, b, color, width } => {
            let r = Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1]));
            let pts: Vec<Pos2> = (0..=64).map(|i| {
                let th = i as f32 / 64.0 * std::f32::consts::TAU;
                r.center() + Vec2::new(th.cos() * r.width() / 2.0, th.sin() * r.height() / 2.0)
            }).collect();
            p.add(egui::Shape::line(pts, Stroke::new(width * zoom, col(*color))));
        }
        Obj::Arrow { a, b, color, width } => {
            let (pa, pb) = (t(a[0], a[1]), t(b[0], b[1]));
            p.line_segment([pa, pb], Stroke::new(width * zoom, col(*color)));
            let dir = (pb - pa).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            let head = 16.0 * zoom;
            p.line_segment([pb, pb - dir * head + side * head * 0.45], Stroke::new(width * zoom, col(*color)));
            p.line_segment([pb, pb - dir * head - side * head * 0.45], Stroke::new(width * zoom, col(*color)));
        }
        Obj::Text { pos, text, size, color } => {
            p.text(t(pos[0], pos[1]), egui::Align2::LEFT_TOP, text,
                egui::FontId::proportional(size * zoom), col(*color));
        }
    }
}

// ---------- PNG export (small software rasterizer) ----------
fn render_png(page: &Page, w: u32, h: u32) -> Result<image::RgbaImage, String> {
    let bg = page.bg.base();
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([bg.r(), bg.g(), bg.b(), 255]));
    let mut put = |img: &mut image::RgbaImage, x: i32, y: i32, c: Rgba, r: i32| {
        for dy in -r..=r { for dx in -r..=r {
            if dx * dx + dy * dy > r * r { continue; }
            let (px, py) = (x + dx, y + dy);
            if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                let old = *img.get_pixel(px as u32, py as u32);
                let a = c[3] as f32 / 255.0;
                let mix = |n: u8, o: u8| (n as f32 * a + o as f32 * (1.0 - a)) as u8;
                img.put_pixel(px as u32, py as u32, image::Rgba([mix(c[0], old[0]), mix(c[1], old[1]), mix(c[2], old[2]), 255]));
            }
        }}
    };
    let seg = |img: &mut image::RgbaImage, a: [f32; 2], b: [f32; 2], c: Rgba, width: f32, put: &mut dyn FnMut(&mut image::RgbaImage, i32, i32, Rgba, i32)| {
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) * 2.0).max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            put(img, (a[0] + (b[0] - a[0]) * t) as i32, (a[1] + (b[1] - a[1]) * t) as i32, c, (width / 2.0).max(1.0) as i32);
        }
    };
    for o in &page.objects {
        match o {
            Obj::Pen { pts, widths, color, alpha } => {
                let mut c = *color; c[3] = *alpha;
                for i in 0..pts.len().saturating_sub(1) {
                    seg(&mut img, pts[i], pts[i + 1], c, widths.get(i).copied().unwrap_or(3.0), &mut put);
                }
            }
            Obj::Line { a, b, color, width } | Obj::Arrow { a, b, color, width } => seg(&mut img, *a, *b, *color, *width, &mut put),
            Obj::Rect { a, b, color, width } => {
                seg(&mut img, *a, [b[0], a[1]], *color, *width, &mut put);
                seg(&mut img, [b[0], a[1]], *b, *color, *width, &mut put);
                seg(&mut img, *b, [a[0], b[1]], *color, *width, &mut put);
                seg(&mut img, [a[0], b[1]], *a, *color, *width, &mut put);
            }
            Obj::Ellipse { a, b, color, width } => {
                let (cx, cy) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
                let (rx, ry) = ((b[0] - a[0]).abs() / 2.0, (b[1] - a[1]).abs() / 2.0);
                let mut prev = [cx + rx, cy];
                for i in 1..=96 {
                    let th = i as f32 / 96.0 * std::f32::consts::TAU;
                    let cur = [cx + th.cos() * rx, cy + th.sin() * ry];
                    seg(&mut img, prev, cur, *color, *width, &mut put);
                    prev = cur;
                }
            }
            Obj::Text { pos, text, size, color } => {
                // placeholder blocks per glyph (no font rasterizer bundled)
                for (i, _) in text.chars().enumerate() {
                    let x = pos[0] + i as f32 * size * 0.95;
                    seg(&mut img, [x, pos[1] + size], [x + size * 0.8, pos[1] + size], *color, 2.0, &mut put);
                }
            }
        }
    }
    Ok(img)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        if let Some(path) = self.shot_path.clone() { ctx.request_repaint();
            if self.frames == 12 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let shot = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            }));
            if let Some(img) = shot {
                let (w, h) = (img.width() as u32, img.height() as u32);
                let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
                    let _ = buf.save(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // keyboard shortcuts
        let (undo, redo, del) = ctx.input(|i| (
            i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
            i.modifiers.command && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
        ));
        if undo { self.do_undo(); }
        if redo { self.do_redo(); }
        if del && self.text_edit.is_none() {
            if let Some(sel) = self.selected.take() {
                self.push_undo();
                if sel < self.board.pages[self.page].objects.len() {
                    self.board.pages[self.page].objects.remove(sel);
                }
            }
        }

        // ---- top bar ----
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("希沃白板5");
                ui.label("Rust 重写版 · 非官方");
                ui.separator();
                if ui.button("↩ 撤销").clicked() { self.do_undo(); }
                if ui.button("↪ 重做").clicked() { self.do_redo(); }
                if ui.button("清空本页").clicked() {
                    self.push_undo();
                    self.board.pages[self.page].objects.clear();
                    self.selected = None;
                }
                ui.separator();
                ui.label("背景");
                for bg in [Bg::White, Bg::Blackboard, Bg::Grid, Bg::Lines] {
                    if ui.selectable_label(self.board.pages[self.page].bg == bg, bg.name()).clicked() {
                        self.board.pages[self.page].bg = bg;
                    }
                }
                ui.separator();
                if ui.button("－").clicked() { self.zoom = (self.zoom / 1.2).max(0.2); }
                ui.label(format!("{:.0}%", self.zoom * 100.0));
                if ui.button("＋").clicked() { self.zoom = (self.zoom * 1.2).min(5.0); }
                if ui.button("复位").clicked() { self.zoom = 1.0; self.pan = Vec2::ZERO; }
                ui.separator();
                ui.checkbox(&mut self.show_pages, "页面");
                ui.text_edit_singleline(&mut self.file_path);
                if ui.button("保存").clicked() { self.save(); }
                if ui.button("打开").clicked() { self.open(); }
                if ui.button("导出PNG").clicked() { self.export_png(); }
                ui.label(&self.status);
            });
        });

        // ---- page thumbnails ----
        if self.show_pages {
            egui::SidePanel::left("pages").exact_width(118.0).show(ctx, |ui| {
                ui.label(format!("共 {} 页", self.board.pages.len()));
                let mut goto = None;
                let mut del_page = None;
                for (i, pg) in self.board.pages.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(96.0, 64.0), egui::Sense::click());
                    let p = ui.painter();
                    p.rect_filled(rect, 4.0, pg.bg.base());
                    p.rect_stroke(rect, 4.0, Stroke::new(if i == self.page { 2.5 } else { 1.0 },
                        if i == self.page { Color32::from_rgb(30, 140, 90) } else { Color32::GRAY }));
                    for o in &pg.objects {
                        draw_obj(p, o, rect.min, 96.0 / 1200.0);
                    }
                    p.text(rect.left_bottom() + Vec2::new(4.0, -2.0), egui::Align2::LEFT_BOTTOM,
                        format!("{}", i + 1), egui::FontId::proportional(12.0), Color32::DARK_GRAY);
                    if resp.clicked() { goto = Some(i); }
                    ui.horizontal(|ui| {
                        ui.label(format!("第{}页", i + 1));
                        if self.board.pages.len() > 1 && ui.small_button("删").clicked() { del_page = Some(i); }
                    });
                }
                if let Some(i) = goto { self.page = i; self.selected = None; }
                if let Some(i) = del_page {
                    self.board.pages.remove(i);
                    if self.page >= self.board.pages.len() { self.page = self.board.pages.len() - 1; }
                }
                if ui.button("＋ 新增页").clicked() {
                    self.board.pages.push(Page::default());
                    self.page = self.board.pages.len() - 1;
                }
            });
        }

        // ---- bottom toolbar (Seewo-style floating pen box) ----
        egui::TopBottomPanel::bottom("tools").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let tools = [
                    (Tool::Pen, "✏ 钢笔"), (Tool::Highlighter, "▰ 荧光笔"), (Tool::Eraser, "⌫ 橡皮"),
                    (Tool::Line, "／ 直线"), (Tool::Rect, "▭ 矩形"), (Tool::Ellipse, "◯ 圆"),
                    (Tool::Arrow, "➜ 箭头"), (Tool::Text, "T 文本"), (Tool::Select, "↖ 选择"), (Tool::Pan, "✋ 平移"),
                ];
                for (t, name) in tools {
                    if ui.selectable_label(self.tool == t, name).clicked() { self.tool = t; }
                }
                ui.separator();
                for (name, c) in PALETTE {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
                    ui.painter().circle_filled(rect.center(), 9.0, col(*c));
                    if self.color == *c {
                        ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(2.0, Color32::from_rgb(30, 140, 90)));
                    }
                    if resp.clicked() { self.color = *c; }
                    let _ = name;
                }
                ui.separator();
                ui.label("粗细");
                ui.add(egui::Slider::new(&mut self.width, 1.0..=24.0).show_value(false));
                ui.label(format!("{:.0}", self.width));
                if self.selected.is_some() && ui.button("删除选中").clicked() {
                    if let Some(sel) = self.selected.take() {
                        self.push_undo();
                        if sel < self.board.pages[self.page].objects.len() {
                            self.board.pages[self.page].objects.remove(sel);
                        }
                    }
                }
            });
        });

        // ---- canvas ----
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            let page = &self.board.pages[self.page];
            painter.rect_filled(rect, 0.0, page.bg.base());
            // background patterns (in world space)
            let origin = rect.min + self.pan;
            let step = 48.0 * self.zoom;
            let line_c = Color32::from_rgba_unmultiplied(120, 140, 160, 70);
            match page.bg {
                Bg::Grid => {
                    let mut x = origin.x % step;
                    while x < rect.max.x { painter.line_segment([Pos2::new(rect.min.x + x, rect.min.y), Pos2::new(rect.min.x + x, rect.max.y)], Stroke::new(1.0, line_c)); x += step; }
                    let mut y = origin.y % step;
                    while y < rect.max.y { painter.line_segment([Pos2::new(rect.min.x, rect.min.y + y), Pos2::new(rect.max.x, rect.min.y + y)], Stroke::new(1.0, line_c)); y += step; }
                }
                Bg::Lines => {
                    let mut y = origin.y % step;
                    while y < rect.max.y { painter.line_segment([Pos2::new(rect.min.x, rect.min.y + y), Pos2::new(rect.max.x, rect.min.y + y)], Stroke::new(1.0, line_c)); y += step; }
                }
                _ => {}
            }
            for o in &page.objects { draw_obj(&painter, o, origin, self.zoom); }
            if let Some(o) = &self.drawing { draw_obj(&painter, o, origin, self.zoom); }
            if let Some(sel) = self.selected {
                if let Some(o) = self.board.pages[self.page].objects.get(sel) {
                    let b = o.bbox();
                    let sr = Rect::from_two_pos(origin + b.min.to_vec2() * self.zoom, origin + b.max.to_vec2() * self.zoom);
                    painter.rect_stroke(sr.expand(6.0), 4.0, Stroke::new(1.5, Color32::from_rgb(30, 140, 90)));
                }
            }

            // zoom with ctrl+wheel / pinch
            let (scroll, zoom_delta) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            if resp.hovered() && scroll != 0.0 && ctx.input(|i| i.modifiers.command || i.modifiers.ctrl) {
                self.zoom = (self.zoom * (1.0 + scroll * 0.001)).clamp(0.2, 5.0);
            }
            if zoom_delta != 1.0 { self.zoom = (self.zoom * zoom_delta).clamp(0.2, 5.0); }

            let to_world = |p: Pos2| Pos2::new(0.0,0.0) + (p - origin) / self.zoom;
            if let Some(pos) = resp.interact_pointer_pos() {
                let w = to_world(pos);
                if resp.drag_started() {
                    self.drag_start = Some(w);
                    match self.tool {
                        Tool::Pen | Tool::Highlighter => {
                            self.push_undo();
                            let alpha = if self.tool == Tool::Highlighter { 90 } else { 255 };
                            let w0 = if self.tool == Tool::Highlighter { self.width * 3.0 } else { self.width };
                            self.drawing = Some(Obj::Pen { pts: vec![[w.x, w.y]], widths: vec![w0], color: self.color, alpha });
                        }
                        Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Arrow => {
                            self.push_undo();
                            let mk = |a: [f32; 2], b: [f32; 2]| match self.tool {
                                Tool::Line => Obj::Line { a, b, color: self.color, width: self.width },
                                Tool::Rect => Obj::Rect { a, b, color: self.color, width: self.width },
                                Tool::Ellipse => Obj::Ellipse { a, b, color: self.color, width: self.width },
                                _ => Obj::Arrow { a, b, color: self.color, width: self.width },
                            };
                            self.drawing = Some(mk([w.x, w.y], [w.x, w.y]));
                        }
                        Tool::Eraser => { self.push_undo(); self.erase_at(w); }
                        Tool::Select => {
                            self.selected = self.board.pages[self.page].objects.iter().rposition(|o| o.hit(w, 8.0 / self.zoom));
                            self.move_last = Some(w);
                            if self.selected.is_some() { self.push_undo(); }
                        }
                        Tool::Text => {}
                        Tool::Pan => { self.move_last = Some(pos); }
                    }
                }
                if resp.dragged() {
                    match self.tool {
                        Tool::Pen | Tool::Highlighter => {
                            if let Some(Obj::Pen { pts, widths, .. }) = &mut self.drawing {
                                let last = *pts.last().unwrap();
                                let d = ((w.x - last[0]).powi(2) + (w.y - last[1]).powi(2)).sqrt();
                                if d > 1.5 / self.zoom {
                                    // pressure simulation: slow = thick, fast = thin; smooth midpoint
                                    let base = if self.tool == Tool::Highlighter { self.width * 3.0 } else { self.width };
                                    let target = base * (1.15 - (d / 60.0).min(0.65));
                                    let prev_w = *widths.last().unwrap();
                                    let mid = [(last[0] + w.x) / 2.0, (last[1] + w.y) / 2.0];
                                    pts.push(mid); widths.push((prev_w + target) / 2.0);
                                    pts.push([w.x, w.y]); widths.push(target);
                                }
                            }
                        }
                        Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Arrow => {
                            if let Some(o) = &mut self.drawing {
                                match o {
                                    Obj::Line { b, .. } | Obj::Rect { b, .. } | Obj::Ellipse { b, .. } | Obj::Arrow { b, .. } => *b = [w.x, w.y],
                                    _ => {}
                                }
                            }
                        }
                        Tool::Eraser => self.erase_at(w),
                        Tool::Select => {
                            if let (Some(sel), Some(last)) = (self.selected, self.move_last) {
                                if let Some(o) = self.board.pages[self.page].objects.get_mut(sel) {
                                    o.translate(w - last);
                                }
                                self.move_last = Some(w);
                            }
                        }
                        Tool::Pan => {
                            if let Some(last) = self.move_last {
                                self.pan += pos - last;
                                self.move_last = Some(pos);
                            }
                        }
                        Tool::Text => {}
                    }
                }
                if resp.drag_stopped() {
                    if let Some(o) = self.drawing.take() {
                        let keep = match &o {
                            Obj::Pen { pts, .. } => pts.len() > 1,
                            _ => true,
                        };
                        if keep { self.board.pages[self.page].objects.push(o); }
                    }
                    self.drag_start = None;
                    self.move_last = None;
                }
                if resp.clicked() && self.tool == Tool::Text {
                    self.text_edit = Some((w, String::new()));
                }
            }

            // text editing overlay
            if let Some((pos, text)) = &mut self.text_edit {
                let screen = origin + pos.to_vec2() * self.zoom;
                let mut commit = false;
                egui::Area::new(egui::Id::new("text_edit")).fixed_pos(screen).show(ctx, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(text).desired_width(260.0).hint_text("输入文字，回车确认"));
                    r.request_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                    if ui.button("确定").clicked() { commit = true; }
                });
                if commit {
                    let (pos, text) = self.text_edit.take().unwrap();
                    if !text.trim().is_empty() {
                        self.push_undo();
                        self.board.pages[self.page].objects.push(Obj::Text {
                            pos: [pos.x, pos.y], text, size: 22.0 + self.width * 2.0, color: self.color,
                        });
                    }
                }
            }
        });
    }
}

impl App {
    fn erase_at(&mut self, w: Pos2) {
        let tol = 14.0 / self.zoom;
        self.board.pages[self.page].objects.retain(|o| !o.hit(w, tol));
    }
}

/// Load a system CJK font if present so Chinese UI/text renders everywhere.
pub fn setup_fonts(ctx: &egui::Context) {
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyh.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/system/fonts/NotoSansCJK-Regular.ttc",
        "/system/fonts/NotoSansSC-Regular.otf",
        "/system/fonts/DroidSansFallback.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("cjk".to_owned(), egui::FontData::from_owned(bytes));
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "cjk".to_owned());
            fonts.families.entry(egui::FontFamily::Monospace).or_default().push("cjk".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run_app(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native("希沃白板5 Rust重写版", options, Box::new(|cc| {
        setup_fonts(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    let mut options = eframe::NativeOptions::default();
    options.event_loop_builder = Some(Box::new(move |builder| {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        builder.with_android_app(app);
    }));
    let _ = run_app(options);
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn web_start() {
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().unwrap().document().unwrap();
        let canvas = document.get_element_by_id("seewo-canvas").unwrap()
            .dyn_into::<web_sys::HtmlCanvasElement>().unwrap();
        let runner = eframe::WebRunner::new();
        let _ = runner.start(canvas, eframe::WebOptions::default(), Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        })).await;
    });
}
