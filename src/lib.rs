//! 希沃白板5 Rust 重写版（非官方，从零复刻，图标自绘，不用希沃素材/logo）
//! 备课模式（标题栏+Ribbon+页面栏+课件画布+右侧属性面板+状态栏）
//! + 授课模式（全屏画布+底部悬浮工具条）。跨平台 egui。

pub mod enbx;

use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];
pub const PAGE_W: f32 = 1280.0;
pub const PAGE_H: f32 = 720.0;
const GREEN: Color32 = Color32::from_rgb(0, 176, 96);
const DARK: Color32 = Color32::from_rgb(38, 42, 48);
const INK: Color32 = Color32::from_rgb(45, 50, 58);
const MUTED: Color32 = Color32::from_rgb(120, 128, 138);

// ---------- data model ----------
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Run { pub text: String, pub size: f32, pub color: Rgba, pub bold: bool }

#[derive(Clone, Serialize, Deserialize, Debug)]
pub enum Obj {
    Pen { pts: Vec<[f32; 2]>, widths: Vec<f32>, color: Rgba, alpha: u8 },
    Line { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Rect { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Ellipse { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Arrow { a: [f32; 2], b: [f32; 2], color: Rgba, width: f32 },
    Poly { pts: Vec<[f32; 2]>, color: Rgba, width: f32, closed: bool },
    Text { pos: [f32; 2], text: String, size: f32, color: Rgba },
    RichText { pos: [f32; 2], size: [f32; 2], runs: Vec<Run> },
    Image { a: [f32; 2], b: [f32; 2], png_b64: String },
    Shape { kind: String, a: [f32; 2], b: [f32; 2], stroke: Rgba, width: f32, fill: Option<Rgba> },
    Media { a: [f32; 2], b: [f32; 2], label: String },
}

impl Obj {
    fn bbox(&self) -> Rect {
        match self {
            Obj::Pen { pts, .. } | Obj::Poly { pts, .. } => pts.iter().fold(Rect::NOTHING, |r, p| {
                r.union(Rect::from_center_size(Pos2::new(p[0], p[1]), Vec2::splat(4.0)))
            }),
            Obj::Line { a, b, .. } | Obj::Rect { a, b, .. } | Obj::Ellipse { a, b, .. } | Obj::Arrow { a, b, .. }
            | Obj::Image { a, b, .. } | Obj::Shape { a, b, .. } | Obj::Media { a, b, .. } => {
                Rect::from_two_pos(Pos2::new(a[0], a[1]), Pos2::new(b[0], b[1]))
            }
            Obj::RichText { pos, size, .. } => Rect::from_min_size(Pos2::new(pos[0], pos[1]), Vec2::new(size[0], size[1])),
            Obj::Text { pos, text, size, .. } => Rect::from_min_size(
                Pos2::new(pos[0], pos[1]),
                Vec2::new(text.chars().count() as f32 * size * 0.95, size * 1.3),
            ),
        }
    }
    fn translate(&mut self, d: Vec2) {
        let mv = |p: &mut [f32; 2]| { p[0] += d.x; p[1] += d.y; };
        match self {
            Obj::Pen { pts, .. } | Obj::Poly { pts, .. } => pts.iter_mut().for_each(mv),
            Obj::Line { a, b, .. } | Obj::Rect { a, b, .. } | Obj::Ellipse { a, b, .. } | Obj::Arrow { a, b, .. }
            | Obj::Image { a, b, .. } | Obj::Shape { a, b, .. } | Obj::Media { a, b, .. } => { mv(a); mv(b); }
            Obj::Text { pos, .. } | Obj::RichText { pos, .. } => mv(pos),
        }
    }
    fn hit(&self, p: Pos2, tol: f32) -> bool {
        match self {
            Obj::Pen { pts, .. } | Obj::Poly { pts, .. } => pts.windows(2)
                .any(|w| dist_seg(p, Pos2::new(w[0][0], w[0][1]), Pos2::new(w[1][0], w[1][1])) < tol + 6.0),
            Obj::Line { a, b, .. } | Obj::Arrow { a, b, .. } =>
                dist_seg(p, Pos2::new(a[0], a[1]), Pos2::new(b[0], b[1])) < tol + 6.0,
            _ => self.bbox().expand(tol).contains(p),
        }
    }
    fn kind_name(&self) -> &'static str {
        match self {
            Obj::Pen { .. } => "笔迹", Obj::Line { .. } => "直线", Obj::Rect { .. } => "矩形",
            Obj::Ellipse { .. } => "椭圆", Obj::Arrow { .. } => "箭头", Obj::Poly { .. } => "图形",
            Obj::Text { .. } | Obj::RichText { .. } => "文本",
            Obj::Image { .. } => "图片", Obj::Shape { .. } => "形状", Obj::Media { .. } => "媒体",
        }
    }
}

fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() == 0.0 { 0.0 } else { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
    (p - (a + ab * t)).length()
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Bg { White, Blackboard, Grid, Lines, Custom(Rgba) }
impl Bg {
    fn base(&self) -> Color32 {
        match self {
            Bg::White | Bg::Grid | Bg::Lines => Color32::WHITE,
            Bg::Blackboard => Color32::from_rgb(38, 74, 58),
            Bg::Custom(c) => col(*c),
        }
    }
    fn name(&self) -> &'static str {
        match self { Bg::White => "白板", Bg::Blackboard => "黑板", Bg::Grid => "网格", Bg::Lines => "横线", Bg::Custom(_) => "课件背景" }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Page {
    pub objects: Vec<Obj>, pub bg: Bg,
    /// .enbx 答案层（带 Animations、点击后出现的元素）
    #[serde(default)]
    pub answer_objects: Vec<Obj>,
}
impl Default for Page { fn default() -> Self { Self { objects: vec![], bg: Bg::White, answer_objects: vec![] } } }

#[derive(Clone, Serialize, Deserialize)]
pub struct Board { pub pages: Vec<Page> }
impl Default for Board { fn default() -> Self { Self { pages: vec![Page::default()] } } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum ShapeKind { Line, Rect, Ellipse, Triangle, Diamond, Pentagon, Hexagon, Arrow, Cube, Cylinder, Cone, Sphere }
impl ShapeKind {
    fn name(&self) -> &'static str {
        match self {
            ShapeKind::Line => "直线", ShapeKind::Rect => "矩形", ShapeKind::Ellipse => "圆",
            ShapeKind::Triangle => "三角形", ShapeKind::Diamond => "菱形", ShapeKind::Pentagon => "五边形",
            ShapeKind::Hexagon => "六边形", ShapeKind::Arrow => "箭头", ShapeKind::Cube => "立方体",
            ShapeKind::Cylinder => "圆柱", ShapeKind::Cone => "圆锥", ShapeKind::Sphere => "球体",
        }
    }
    fn make(&self, a: [f32; 2], b: [f32; 2], color: Rgba, width: f32) -> Obj {
        let (x0, y0, x1, y1) = (a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
        let (cx, cy, w, h) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0);
        let poly = |pts: Vec<[f32; 2]>| Obj::Poly { pts, color, width, closed: true };
        let ngon = |n: usize, rot: f32| -> Vec<[f32; 2]> {
            (0..n).map(|i| {
                let t = rot + i as f32 / n as f32 * std::f32::consts::TAU;
                [cx + t.cos() * w / 2.0, cy + t.sin() * h / 2.0]
            }).collect()
        };
        match self {
            ShapeKind::Line => Obj::Line { a, b, color, width },
            ShapeKind::Rect => Obj::Rect { a, b, color, width },
            ShapeKind::Ellipse => Obj::Ellipse { a, b, color, width },
            ShapeKind::Arrow => Obj::Arrow { a, b, color, width },
            ShapeKind::Triangle => poly(vec![[cx, y0], [x1, y1], [x0, y1]]),
            ShapeKind::Diamond => poly(vec![[cx, y0], [x1, cy], [cx, y1], [x0, cy]]),
            ShapeKind::Pentagon => poly(ngon(5, -std::f32::consts::FRAC_PI_2)),
            ShapeKind::Hexagon => poly(ngon(6, 0.0)),
            ShapeKind::Cube => {
                let (dx, dy) = (w * 0.32, -h * 0.32);
                let f = [[x0, y0 - dy], [x1 - dx, y0 - dy], [x1 - dx, y1], [x0, y1]];
                let mut pts = vec![f[0], f[1], f[2], f[3], f[0]];
                for p in f { pts.push([p[0] + dx, p[1] + dy]); pts.push(p); }
                pts.push([f[1][0] + dx, f[1][1] + dy]);
                pts.push([f[2][0] + dx, f[2][1] + dy]);
                pts.push([f[3][0] + dx, f[3][1] + dy]);
                Obj::Poly { pts, color, width, closed: false }
            }
            ShapeKind::Cylinder => {
                let mut pts: Vec<[f32; 2]> = (0..=32).map(|i| {
                    let t = i as f32 / 32.0 * std::f32::consts::TAU;
                    [cx + t.cos() * w / 2.0, y0 + h * 0.14 + t.sin() * h * 0.14]
                }).collect();
                pts.push([x1, y1 - h * 0.14]);
                for i in 0..=16 {
                    let t = i as f32 / 16.0 * std::f32::consts::PI;
                    pts.push([cx + t.cos() * w / 2.0, y1 - h * 0.14 + t.sin() * h * 0.14]);
                }
                pts.push([x0, y0 + h * 0.14]);
                Obj::Poly { pts, color, width, closed: false }
            }
            ShapeKind::Cone => {
                let mut pts = vec![[cx, y0], [x1, y1 - h * 0.12]];
                for i in 0..=32 {
                    let t = i as f32 / 32.0 * std::f32::consts::TAU;
                    pts.push([cx + t.cos() * w / 2.0, y1 - h * 0.12 + t.sin() * h * 0.12]);
                }
                pts.push([cx, y0]);
                Obj::Poly { pts, color, width, closed: false }
            }
            ShapeKind::Sphere => {
                let mut pts: Vec<[f32; 2]> = (0..=48).map(|i| {
                    let t = i as f32 / 48.0 * std::f32::consts::TAU;
                    [cx + t.cos() * w / 2.0, cy + t.sin() * h / 2.0]
                }).collect();
                for i in 0..=32 {
                    let t = i as f32 / 32.0 * std::f32::consts::TAU;
                    pts.push([cx + t.cos() * w / 2.0, cy + t.sin() * h * 0.18]);
                }
                Obj::Poly { pts, color, width, closed: false }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool { Select, Pen, Highlighter, Eraser, Shape(ShapeKind), Text, Pan }

#[derive(Clone, Copy, PartialEq)]
enum Mode { Prep, Teach }

#[derive(Clone, Copy, PartialEq)]
enum Panel { None, File, Share, Shapes, Geometry, Media, Table, Activity, Mindmap, Chart, Formula, Function, Subject }

#[derive(Clone, Copy, PartialEq)]
enum RightTab { Props, Anim, Layout }

const PALETTE: &[(&str, Rgba)] = &[
    ("黑", [30, 30, 30, 255]), ("红", [220, 40, 40, 255]), ("蓝", [30, 100, 220, 255]),
    ("绿", [20, 160, 80, 255]), ("橙", [240, 140, 20, 255]), ("紫", [140, 60, 200, 255]),
    ("粉", [240, 110, 170, 255]), ("黄", [245, 200, 30, 255]), ("白", [255, 255, 255, 255]),
    ("灰", [130, 130, 130, 255]),
];

pub struct App {
    board: Board,
    page: usize,
    mode: Mode,
    panel: Panel,
    right_tab: RightTab,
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
    course_name: String,
    file_path: String,
    status: String,
    dirty: bool,
    names: String,
    picked: String,
    timer_secs: f32,
    timer_end: Option<f64>,
    themed: bool,
    frames: u32,
    shot_path: Option<String>,
    show_answers: bool,
    pages_open: bool,
    right_open: bool,
    layout_init: bool,
    textures: HashMap<u64, egui::TextureHandle>,
}

impl Default for App {
    fn default() -> Self {
        let demo = std::env::var("SEEWO_DEMO").is_ok();
        let mut app = Self {
            board: Board::default(), page: 0,
            mode: if std::env::var("SEEWO_MODE").as_deref() == Ok("teach") { Mode::Teach } else { Mode::Prep },
            panel: match std::env::var("SEEWO_PANEL").as_deref() {
                Ok("shapes") => Panel::Shapes, Ok("geometry") => Panel::Geometry, _ => Panel::None,
            },
            right_tab: RightTab::Layout,
            tool: Tool::Pen, color: PALETTE[0].1, width: 4.0, zoom: 1.0, pan: Vec2::ZERO,
            drawing: None, drag_start: None, selected: None, move_last: None,
            undo: vec![], redo: vec![], text_edit: None,
            course_name: "未命名课件".into(), file_path: "board.json".into(),
            status: "就绪".into(), dirty: false,
            names: "小明\n小红\n小刚\n小丽".into(), picked: String::new(),
            timer_secs: 60.0, timer_end: None, themed: false, frames: 0,
            shot_path: std::env::var("SEEWO_SHOT").ok(),
            show_answers: std::env::var("SEEWO_HIDE_ANSWERS").is_err(),
            pages_open: true, right_open: false, layout_init: false,
            textures: HashMap::new(),
        };
        if demo { app.seed_demo(); }
        if let Ok(path) = std::env::var("SEEWO_OPEN") {
            app.file_path = path;
            app.open();
        }
        app
    }
}

impl App {
    fn seed_demo(&mut self) {
        let mut pts = vec![]; let mut widths = vec![];
        for i in 0..80 {
            let t = i as f32 / 79.0;
            pts.push([150.0 + t * 430.0, 330.0 + (t * 12.0).sin() * 40.0]);
            widths.push(3.0 + (t * 6.28).sin().abs() * 4.0);
        }
        let objs = &mut self.board.pages[0].objects;
        objs.push(Obj::Text { pos: [120.0, 90.0], text: "认识三角形".into(), size: 54.0, color: [35, 40, 48, 255] });
        objs.push(Obj::Text { pos: [124.0, 168.0], text: "三角形的内角和是 180°".into(), size: 28.0, color: [110, 118, 128, 255] });
        objs.push(Obj::Pen { pts, widths, color: [220, 40, 40, 255], alpha: 255 });
        objs.push(ShapeKind::Triangle.make([760.0, 180.0], [1080.0, 470.0], [30, 100, 220, 255], 5.0));
        objs.push(Obj::Ellipse { a: [180.0, 460.0], b: [420.0, 620.0], color: [20, 160, 80, 255], width: 4.0 });
        objs.push(Obj::Arrow { a: [470.0, 540.0], b: [760.0, 540.0], color: [240, 140, 20, 255], width: 5.0 });
        self.board.pages.push(Page {
            objects: vec![Obj::Text { pos: [120.0, 100.0], text: "课堂练习".into(), size: 44.0, color: [255, 255, 255, 255] }],
            bg: Bg::Blackboard, answer_objects: vec![],
        });
        self.board.pages.push(Page { objects: vec![], bg: Bg::Grid, answer_objects: vec![] });
    }
    fn push_undo(&mut self) {
        self.undo.push((self.page, self.board.pages[self.page].objects.clone()));
        if self.undo.len() > 100 { self.undo.remove(0); }
        self.redo.clear();
        self.dirty = true;
    }
    fn do_undo(&mut self) {
        if let Some((p, objs)) = self.undo.pop() {
            self.redo.push((p, self.board.pages[p].objects.clone()));
            self.board.pages[p].objects = objs; self.page = p; self.selected = None; self.dirty = true;
        }
    }
    fn do_redo(&mut self) {
        if let Some((p, objs)) = self.redo.pop() {
            self.undo.push((p, self.board.pages[p].objects.clone()));
            self.board.pages[p].objects = objs; self.page = p; self.selected = None; self.dirty = true;
        }
    }
    fn save(&mut self) {
        match serde_json::to_string(&self.board) {
            Ok(s) => match std::fs::write(&self.file_path, s) {
                Ok(_) => { self.status = format!("已保存 {}", self.file_path); self.dirty = false; }
                Err(e) => self.status = format!("保存失败: {e}"),
            },
            Err(e) => self.status = format!("序列化失败: {e}"),
        }
    }
    fn open(&mut self) {
        let lower = self.file_path.to_ascii_lowercase();
        if lower.ends_with(".enbx") || lower.ends_with(".enxb") {
            match std::fs::read(&self.file_path) {
                Ok(bytes) => self.import_enbx(&bytes, &self.file_path.clone()),
                Err(e) => self.status = format!("打开失败: {e}（检查路径，Android 请填 /sdcard/Download/课件.enbx 这类完整路径）"),
            }
            return;
        }
        match std::fs::read_to_string(&self.file_path) {
            Ok(s) => match serde_json::from_str::<Board>(&s) {
                Ok(b) if !b.pages.is_empty() => {
                    self.board = b; self.page = 0; self.selected = None; self.dirty = false;
                    self.status = format!("已打开 {}", self.file_path);
                }
                _ => self.status = "打开失败: 文件格式不对（课件请用 .enbx/.enxb）".into(),
            },
            Err(e) => self.status = format!("打开失败: {e}"),
        }
    }
    fn import_enbx(&mut self, bytes: &[u8], name: &str) {
        match enbx::parse_enbx(bytes) {
            Ok(imp) => {
                let pages = imp.board.pages.len();
                let answers: usize = imp.board.pages.iter().map(|p| p.answer_objects.len()).sum();
                self.board = imp.board;
                self.page = 0;
                self.selected = None;
                self.undo.clear(); self.redo.clear();
                self.zoom = 1.0; self.pan = Vec2::ZERO;
                self.dirty = false;
                if let Some(t) = &imp.title { self.course_name = t.clone(); }
                self.file_path = "board.json".into();
                self.status = format!("已导入希沃课件 {name}：{pages} 页，答案层 {answers} 个（可书写/保存 JSON/导出 PNG）{}",
                    if imp.warnings.is_empty() { String::new() } else { format!("；{}", imp.warnings.join("；")) });
            }
            Err(e) => self.status = format!("导入失败: {e}"),
        }
    }
    fn ensure_textures(&mut self, ctx: &egui::Context) {
        let mut wanted: Vec<String> = vec![];
        for pg in &self.board.pages {
            for o in pg.objects.iter().chain(pg.answer_objects.iter()) {
                if let Obj::Image { png_b64, .. } = o {
                    if !self.textures.contains_key(&image_key(png_b64)) {
                        wanted.push(png_b64.clone());
                    }
                }
            }
        }
        for b64 in wanted {
            if let Some(bytes) = b64_decode(&b64) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let rgba = img.to_rgba8();
                    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
                    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
                    let tex = ctx.load_texture(format!("enbx-{}", image_key(&b64)), color,
                        egui::TextureOptions::LINEAR);
                    self.textures.insert(image_key(&b64), tex);
                }
            }
        }
    }
    fn export_png(&mut self) {
        let path = "board.png";
        match render_png(&self.board.pages[self.page], PAGE_W as u32, PAGE_H as u32, self.show_answers) {
            Ok(img) => match img.save(path) {
                Ok(_) => self.status = format!("已导出 {path}"),
                Err(e) => self.status = format!("导出失败: {e}"),
            },
            Err(e) => self.status = format!("导出失败: {e}"),
        }
    }
    fn insert(&mut self, objs: Vec<Obj>) {
        self.push_undo();
        self.board.pages[self.page].objects.extend(objs);
        self.panel = Panel::None;
        self.tool = Tool::Select;
    }
    fn erase_at(&mut self, w: Pos2, scale: f32) {
        let tol = 14.0 / scale.max(0.01);
        self.board.pages[self.page].objects.retain(|o| !o.hit(w, tol));
    }
}

fn col(c: Rgba) -> Color32 { Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]) }



// ---------- pen stroke compression ----------
// 笔迹存储：Obj::Pen { pts, widths } 随课件 JSON 保存。乱涂会产生上万点，
// 三道压缩：①采样最小间距过滤（书写时）②落笔 RDP 抽稀保形 ③坐标/宽度保留 1 位小数。
pub fn round1(v: f32) -> f32 { (v * 10.0).round() / 10.0 }

/// Ramer-Douglas-Peucker 抽稀，返回保留点下标（首尾必留）。
pub fn rdp_keep(pts: &[[f32; 2]], eps: f32) -> Vec<usize> {
    if pts.len() <= 2 { return (0..pts.len()).collect(); }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 { continue; }
        let (pa, pb) = (Pos2::new(pts[a][0], pts[a][1]), Pos2::new(pts[b][0], pts[b][1]));
        let (mut best, mut best_d) = (a, 0.0f32);
        for i in (a + 1)..b {
            let d = dist_seg(Pos2::new(pts[i][0], pts[i][1]), pa, pb);
            if d > best_d { best_d = d; best = i; }
        }
        if best_d > eps {
            keep[best] = true;
            stack.push((a, best));
            stack.push((best, b));
        }
    }
    keep.iter().enumerate().filter(|(_, k)| **k).map(|(i, _)| i).collect()
}

/// 落笔压缩：RDP(eps=1.2 页坐标) + 坐标/宽度 1 位小数。
pub fn compress_pen(pts: &[[f32; 2]], widths: &[f32]) -> (Vec<[f32; 2]>, Vec<f32>) {
    let keep = rdp_keep(pts, 1.2);
    let pts2 = keep.iter().map(|&i| [round1(pts[i][0]), round1(pts[i][1])]).collect();
    let widths2 = keep.iter().map(|&i| round1(widths.get(i).copied().unwrap_or(3.0))).collect();
    (pts2, widths2)
}

// ---------- base64 + image helpers (for .enbx pictures) ----------
const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = vec![];
    for c in s.bytes() {
        if c == b'=' { break; }
        vals.push(B64.iter().position(|&x| x == c)? as u32);
    }
    let mut out = vec![];
    for chunk in vals.chunks(4) {
        let mut n = 0u32;
        for (i, v) in chunk.iter().enumerate() { n |= v << (18 - 6 * i); }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 { out.push((n >> 8) as u8); }
        if chunk.len() > 3 { out.push(n as u8); }
    }
    Some(out)
}
/// Decode png/jpg/etc and re-encode as PNG base64 for storage in the board JSON.
pub fn image_to_png_b64(data: &[u8]) -> Option<String> {
    let img = image::load_from_memory(data).ok()?;
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(b64_encode(&buf.into_inner()))
}
pub fn image_key(png_b64: &str) -> u64 {
    // FNV-1a over the payload; texture cache key
    let mut h: u64 = 0xcbf29ce484222325;
    for b in png_b64.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

fn char_w(c: char, size: f32) -> f32 {
    if (c as u32) > 0x2e7f { size } else if c == ' ' { size * 0.32 } else { size * 0.55 }
}

/// Lay out rich-text runs with wrapping inside box width; returns
/// (x, y, text, size, color, bold) segments in page coordinates.
fn layout_runs(pos: [f32; 2], box_w: f32, runs: &[Run]) -> Vec<(f32, f32, String, f32, Rgba, bool)> {
    let mut segs = vec![];
    let (mut x, mut y) = (pos[0], pos[1]);
    let mut line_h = runs.iter().map(|r| r.size).fold(0.0f32, f32::max) * 1.3;
    if line_h == 0.0 { line_h = 36.0; }
    for run in runs {
        let mut cur = String::new();
        let mut cur_x = x;
        let flush = |segs: &mut Vec<(f32, f32, String, f32, Rgba, bool)>, cur: &mut String, cx: f32, y: f32| {
            if !cur.is_empty() {
                segs.push((cx, y, std::mem::take(cur), run.size, run.color, run.bold));
            }
        };
        for c in run.text.chars() {
            if c == '\n' {
                flush(&mut segs, &mut cur, cur_x, y);
                x = pos[0]; cur_x = x; y += line_h;
                continue;
            }
            let w = char_w(c, run.size);
            if x + w > pos[0] + box_w.max(40.0) && x > pos[0] {
                flush(&mut segs, &mut cur, cur_x, y);
                x = pos[0]; cur_x = x; y += line_h;
            }
            if cur.is_empty() { cur_x = x; }
            cur.push(c);
            x += w;
        }
        flush(&mut segs, &mut cur, cur_x, y);
    }
    segs
}

fn shape_points(kind: &str, a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 2]> {
    let (x0, y0, x1, y1) = (a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1]));
    let (cx, cy, w, h) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0);
    match kind {
        "triangle" => vec![[cx, y0], [x1, y1], [x0, y1]],
        "diamond" => vec![[cx, y0], [x1, cy], [cx, y1], [x0, cy]],
        "pentagon" | "hexagon" => {
            let n = if kind == "pentagon" { 5 } else { 6 };
            (0..n).map(|i| {
                let t = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
                [cx + t.cos() * w / 2.0, cy + t.sin() * h / 2.0]
            }).collect()
        }
        "ellipse" => (0..=64).map(|i| {
            let t = i as f32 / 64.0 * std::f32::consts::TAU;
            [cx + t.cos() * w / 2.0, cy + t.sin() * h / 2.0]
        }).collect(),
        _ => vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
    }
}

fn draw_obj(p: &egui::Painter, o: &Obj, origin: Pos2, zoom: f32, textures: Option<&HashMap<u64, egui::TextureHandle>>) {
    let t = |x: f32, y: f32| origin + Vec2::new(x, y) * zoom;
    match o {
        Obj::Pen { pts, widths, color, alpha } => {
            let c = Color32::from_rgba_unmultiplied(color[0], color[1], color[2], *alpha);
            for i in 0..pts.len().saturating_sub(1) {
                let w = widths.get(i).copied().unwrap_or(3.0) * zoom;
                p.line_segment([t(pts[i][0], pts[i][1]), t(pts[i + 1][0], pts[i + 1][1])], Stroke::new(w.max(0.6), c));
                p.circle_filled(t(pts[i][0], pts[i][1]), w / 2.0, c);
            }
        }
        Obj::Line { a, b, color, width } => {
            p.line_segment([t(a[0], a[1]), t(b[0], b[1])], Stroke::new((width * zoom).max(0.6), col(*color)));
        }
        Obj::Rect { a, b, color, width } => {
            p.rect_stroke(Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1])), 2.0,
                Stroke::new((width * zoom).max(0.6), col(*color)));
        }
        Obj::Ellipse { a, b, color, width } => {
            let r = Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1]));
            let pts: Vec<Pos2> = (0..=64).map(|i| {
                let th = i as f32 / 64.0 * std::f32::consts::TAU;
                r.center() + Vec2::new(th.cos() * r.width() / 2.0, th.sin() * r.height() / 2.0)
            }).collect();
            p.add(egui::Shape::line(pts, Stroke::new((width * zoom).max(0.6), col(*color))));
        }
        Obj::Arrow { a, b, color, width } => {
            let (pa, pb) = (t(a[0], a[1]), t(b[0], b[1]));
            let st = Stroke::new((width * zoom).max(0.6), col(*color));
            p.line_segment([pa, pb], st);
            let dir = (pb - pa).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            let head = 16.0 * zoom;
            p.line_segment([pb, pb - dir * head + side * head * 0.45], st);
            p.line_segment([pb, pb - dir * head - side * head * 0.45], st);
        }
        Obj::Poly { pts, color, width, closed } => {
            let mut sp: Vec<Pos2> = pts.iter().map(|q| t(q[0], q[1])).collect();
            if *closed { if let Some(f) = sp.first().copied() { sp.push(f); } }
            p.add(egui::Shape::line(sp, Stroke::new((width * zoom).max(0.6), col(*color))));
        }
        Obj::Text { pos, text, size, color } => {
            p.text(t(pos[0], pos[1]), egui::Align2::LEFT_TOP, text,
                egui::FontId::proportional((size * zoom).max(4.0)), col(*color));
        }
        Obj::RichText { pos, size, runs } => {
            for (x, y, text, sz, color, bold) in layout_runs(*pos, size[0], runs) {
                let font = egui::FontId::proportional((sz * zoom).max(4.0));
                p.text(t(x, y), egui::Align2::LEFT_TOP, &text, font.clone(), col(color));
                if bold {
                    // 无粗体字族时偏移重绘模拟加粗
                    p.text(t(x, y) + Vec2::new(0.7 * zoom, 0.0), egui::Align2::LEFT_TOP, &text, font, col(color));
                }
            }
        }
        Obj::Image { a, b, png_b64 } => {
            let rect = Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1]));
            match textures.and_then(|m| m.get(&image_key(png_b64))) {
                Some(tex) => {
                    p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    p.rect_filled(rect, 2.0, Color32::from_rgb(226, 232, 238));
                    p.text(rect.center(), egui::Align2::CENTER_CENTER, "图片",
                        egui::FontId::proportional((20.0 * zoom).max(6.0)), MUTED);
                }
            }
        }
        Obj::Shape { kind, a, b, stroke, width, fill } => {
            let st = Stroke::new((width * zoom).max(0.6), col(*stroke));
            if kind == "line" || kind == "arrow" {
                p.line_segment([t(a[0], a[1]), t(b[0], b[1])], st);
                if kind == "arrow" {
                    let (pa, pb) = (t(a[0], a[1]), t(b[0], b[1]));
                    let dir = (pb - pa).normalized();
                    let side = Vec2::new(-dir.y, dir.x);
                    let head = 16.0 * zoom;
                    p.line_segment([pb, pb - dir * head + side * head * 0.45], st);
                    p.line_segment([pb, pb - dir * head - side * head * 0.45], st);
                }
            } else {
                let pts: Vec<Pos2> = shape_points(kind, *a, *b).iter().map(|q| t(q[0], q[1])).collect();
                if let Some(f) = fill {
                    if f[3] > 0 {
                        p.add(egui::Shape::convex_polygon(pts.clone(), col(*f), Stroke::NONE));
                    }
                }
                let mut closed = pts;
                if let Some(first) = closed.first().copied() { closed.push(first); }
                p.add(egui::Shape::line(closed, st));
            }
        }
        Obj::Media { a, b, label } => {
            let rect = Rect::from_two_pos(t(a[0], a[1]), t(b[0], b[1]));
            p.rect_filled(rect, 6.0, Color32::from_rgb(38, 42, 48));
            p.circle_stroke(rect.center() + Vec2::new(0.0, -14.0 * zoom), 20.0 * zoom,
                Stroke::new(2.0, Color32::WHITE));
            p.text(rect.center() + Vec2::new(0.0, -14.0 * zoom), egui::Align2::CENTER_CENTER, "▶",
                egui::FontId::proportional((20.0 * zoom).max(6.0)), Color32::WHITE);
            p.text(rect.center() + Vec2::new(0.0, 22.0 * zoom), egui::Align2::CENTER_CENTER,
                format!("{label}（占位，不播放）"),
                egui::FontId::proportional((17.0 * zoom).max(6.0)), Color32::from_rgb(200, 206, 214));
        }
    }
}

// ---------- PNG export (small software rasterizer) ----------
fn render_png(page: &Page, w: u32, h: u32, show_answers: bool) -> Result<image::RgbaImage, String> {
    let bg = page.bg.base();
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([bg.r(), bg.g(), bg.b(), 255]));
    fn put(img: &mut image::RgbaImage, x: i32, y: i32, c: Rgba, r: i32) {
        let (w, h) = (img.width(), img.height());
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
    }
    fn seg(img: &mut image::RgbaImage, a: [f32; 2], b: [f32; 2], c: Rgba, width: f32) {
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) * 2.0).max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            put(img, (a[0] + (b[0] - a[0]) * t) as i32, (a[1] + (b[1] - a[1]) * t) as i32, c, (width / 2.0).max(1.0) as i32);
        }
    }
    let all: Vec<&Obj> = page.objects.iter()
        .chain(if show_answers { page.answer_objects.iter() } else { [].iter() }).collect();
    for o in all {
        match o {
            Obj::Pen { pts, widths, color, alpha } => {
                let mut c = *color; c[3] = *alpha;
                for i in 0..pts.len().saturating_sub(1) {
                    seg(&mut img, pts[i], pts[i + 1], c, widths.get(i).copied().unwrap_or(3.0));
                }
            }
            Obj::Line { a, b, color, width } | Obj::Arrow { a, b, color, width } => seg(&mut img, *a, *b, *color, *width),
            Obj::Rect { a, b, color, width } => {
                seg(&mut img, *a, [b[0], a[1]], *color, *width);
                seg(&mut img, [b[0], a[1]], *b, *color, *width);
                seg(&mut img, *b, [a[0], b[1]], *color, *width);
                seg(&mut img, [a[0], b[1]], *a, *color, *width);
            }
            Obj::Ellipse { a, b, color, width } => {
                let (cx, cy) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
                let (rx, ry) = ((b[0] - a[0]).abs() / 2.0, (b[1] - a[1]).abs() / 2.0);
                let mut prev = [cx + rx, cy];
                for i in 1..=96 {
                    let th = i as f32 / 96.0 * std::f32::consts::TAU;
                    let cur = [cx + th.cos() * rx, cy + th.sin() * ry];
                    seg(&mut img, prev, cur, *color, *width);
                    prev = cur;
                }
            }
            Obj::Poly { pts, color, width, closed } => {
                for i in 0..pts.len().saturating_sub(1) { seg(&mut img, pts[i], pts[i + 1], *color, *width); }
                if *closed && pts.len() > 2 { seg(&mut img, *pts.last().unwrap(), pts[0], *color, *width); }
            }
            Obj::Text { pos, text, size, color } => {
                for (i, _) in text.chars().enumerate() {
                    let x = pos[0] + i as f32 * size * 0.95;
                    seg(&mut img, [x, pos[1] + size], [x + size * 0.8, pos[1] + size], *color, 2.0);
                }
            }
            Obj::RichText { pos, size, runs } => {
                for (x, y, text, sz, color, _) in layout_runs(*pos, size[0], runs) {
                    let wdt: f32 = text.chars().map(|c| char_w(c, sz)).sum();
                    seg(&mut img, [x, y + sz], [x + wdt, y + sz], color, 2.5);
                }
            }
            Obj::Image { a, b, png_b64 } => {
                if let Some(bytes) = b64_decode(png_b64) {
                    if let Ok(src) = image::load_from_memory(&bytes) {
                        let src = src.to_rgba8();
                        let (x0, y0) = (a[0].min(b[0]) as i32, a[1].min(b[1]) as i32);
                        let (dw, dh) = ((b[0] - a[0]).abs() as i32, (b[1] - a[1]).abs() as i32);
                        for dy in 0..dh.max(0) {
                            for dx in 0..dw.max(0) {
                                let sx = (dx as f32 / dw.max(1) as f32 * src.width() as f32) as u32;
                                let sy = (dy as f32 / dh.max(1) as f32 * src.height() as f32) as u32;
                                let (px, py) = (x0 + dx, y0 + dy);
                                if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                                    let p = *src.get_pixel(sx.min(src.width() - 1), sy.min(src.height() - 1));
                                    img.put_pixel(px as u32, py as u32, p);
                                }
                            }
                        }
                    }
                }
            }
            Obj::Shape { kind, a, b, stroke, width, fill } => {
                if kind == "line" || kind == "arrow" {
                    seg(&mut img, *a, *b, *stroke, *width);
                } else {
                    let pts = shape_points(kind, *a, *b);
                    if let Some(f) = fill {
                        if f[3] > 0 {
                            // scanline fill for convex shapes
                            let (y0, y1) = (a[1].min(b[1]) as i32, a[1].max(b[1]) as i32);
                            for y in y0..=y1 {
                                let mut xs: Vec<f32> = vec![];
                                for i in 0..pts.len() {
                                    let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                                    if (p[1] <= y as f32) != (q[1] <= y as f32) {
                                        xs.push(p[0] + (y as f32 - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
                                    }
                                }
                                xs.sort_by(|u, v| u.partial_cmp(v).unwrap());
                                for pair in xs.chunks(2) {
                                    if pair.len() == 2 {
                                        seg(&mut img, [pair[0], y as f32], [pair[1], y as f32], *f, 1.5);
                                    }
                                }
                            }
                        }
                    }
                    for i in 0..pts.len() {
                        seg(&mut img, pts[i], pts[(i + 1) % pts.len()], *stroke, *width);
                    }
                }
            }
            Obj::Media { a, b, .. } => {
                let c = [38, 42, 48, 255];
                for y in (a[1] as i32)..=(b[1] as i32) {
                    seg(&mut img, [a[0], y as f32], [b[0], y as f32], c, 1.5);
                }
            }
        }
    }
    Ok(img)
}

// ---------- self-drawn ribbon icons ----------
fn draw_icon(p: &egui::Painter, kind: &str, c: Pos2, color: Color32) {
    let st = Stroke::new(1.8, color);
    let r = 11.0;
    match kind {
        "文本" => { p.text(c, egui::Align2::CENTER_CENTER, "T", egui::FontId::proportional(22.0), color); }
        "形状" => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-4.0, 3.0), Vec2::splat(15.0)), 1.0, st);
            p.circle_stroke(c + Vec2::new(5.0, -5.0), 7.0, st);
        }
        "多媒体" => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(24.0, 18.0)), 2.0, st);
            p.circle_filled(c + Vec2::new(-6.0, -4.0), 2.5, color);
            p.add(egui::Shape::line(vec![c + Vec2::new(-11.0, 8.0), c + Vec2::new(-2.0, -1.0),
                c + Vec2::new(4.0, 4.0), c + Vec2::new(11.0, -3.0)], st));
        }
        "表格" => {
            let rect = Rect::from_center_size(c, Vec2::new(24.0, 18.0));
            p.rect_stroke(rect, 1.0, st);
            for i in 1..3 {
                let x = rect.min.x + rect.width() * i as f32 / 3.0;
                p.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], st);
                let y = rect.min.y + rect.height() * i as f32 / 3.0;
                p.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], st);
            }
        }
        "课堂活动" => {
            p.circle_stroke(c, r, st);
            p.line_segment([c, c + Vec2::new(0.0, -8.0)], st);
            p.line_segment([c, c + Vec2::new(6.0, 3.0)], st);
        }
        "思维导图" => {
            p.circle_stroke(c, 4.5, st);
            for d in [Vec2::new(-11.0, -8.0), Vec2::new(11.0, -8.0), Vec2::new(-11.0, 8.0), Vec2::new(11.0, 8.0)] {
                p.line_segment([c, c + d], st);
                p.circle_filled(c + d, 3.0, color);
            }
        }
        "统计图表" => {
            p.line_segment([c + Vec2::new(-12.0, 10.0), c + Vec2::new(12.0, 10.0)], st);
            for (i, hgt) in [8.0, 15.0, 11.0, 19.0].iter().enumerate() {
                let x = c.x - 10.0 + i as f32 * 6.5;
                p.rect_filled(Rect::from_min_max(Pos2::new(x, c.y + 10.0 - hgt), Pos2::new(x + 4.5, c.y + 10.0)), 0.0, color);
            }
        }
        "几何" => {
            p.add(egui::Shape::closed_line(vec![c + Vec2::new(0.0, -11.0),
                c + Vec2::new(11.0, 9.0), c + Vec2::new(-11.0, 9.0)], st));
        }
        "公式" => { p.text(c, egui::Align2::CENTER_CENTER, "√x", egui::FontId::proportional(19.0), color); }
        "函数" => {
            let pts: Vec<Pos2> = (0..=24).map(|i| {
                let t = i as f32 / 24.0;
                c + Vec2::new(-12.0 + t * 24.0, 8.0 - (t * t) * 18.0)
            }).collect();
            p.add(egui::Shape::line(pts, st));
            p.line_segment([c + Vec2::new(-12.0, 10.0), c + Vec2::new(12.0, 10.0)], st);
        }
        "学科工具" => {
            p.add(egui::Shape::closed_line(vec![c + Vec2::new(-12.0, 9.0),
                c + Vec2::new(12.0, 9.0), c + Vec2::new(-12.0, -9.0)], st));
            for i in 0..4 {
                let x = c.x - 8.0 + i as f32 * 6.0;
                p.line_segment([Pos2::new(x, c.y + 9.0), Pos2::new(x, c.y + 4.0)], st);
            }
        }
        _ => { p.circle_stroke(c, r, st); }
    }
}

fn draw_tool_icon(p: &egui::Painter, label: &str, c: Pos2) {
    let st = Stroke::new(1.9_f32, Color32::WHITE);
    match label {
        "选择" => {
            p.add(egui::Shape::closed_line(vec![c + Vec2::new(-6.0, -10.0),
                c + Vec2::new(8.0, 2.0), c + Vec2::new(1.0, 3.0), c + Vec2::new(5.0, 11.0),
                c + Vec2::new(1.0, 12.0), c + Vec2::new(-3.0, 5.0), c + Vec2::new(-6.0, 9.0)], st));
        }
        "笔" => {
            p.line_segment([c + Vec2::new(-8.0, 9.0), c + Vec2::new(7.0, -9.0)], Stroke::new(3.0_f32, Color32::WHITE));
            p.line_segment([c + Vec2::new(-8.0, 9.0), c + Vec2::new(-11.0, 12.0)], st);
        }
        "荧光笔" => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(20.0, 11.0)), 2.0, st);
            p.line_segment([c + Vec2::new(-10.0, 9.0), c + Vec2::new(10.0, 9.0)],
                Stroke::new(3.5_f32, Color32::from_rgb(245, 200, 30)));
        }
        "橡皮" => {
            p.add(egui::Shape::closed_line(vec![c + Vec2::new(-11.0, 5.0),
                c + Vec2::new(2.0, -9.0), c + Vec2::new(11.0, 0.0), c + Vec2::new(3.0, 9.0),
                c + Vec2::new(-6.0, 9.0)], st));
        }
        "形状" => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-3.0, 3.0), Vec2::splat(14.0)), 1.0, st);
            p.circle_stroke(c + Vec2::new(5.0, -5.0), 6.5, st);
        }
        _ => { p.text(c, egui::Align2::CENTER_CENTER, "T", egui::FontId::proportional(20.0), Color32::WHITE); }
    }
}

impl App {
    // ---------- canvas (shared by prep / teach) ----------
    fn canvas(&mut self, ui: &mut egui::Ui, rect: Rect, teach: bool) {
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, if teach { Color32::from_rgb(24, 26, 30) } else { Color32::from_rgb(232, 234, 237) });

        // page rect: 16:9, fit with margin（手机横屏小高度时边距收紧，画布占满）
        let compact = rect.height() <= 520.0 || rect.width() <= 900.0;
        let margin = if compact { if teach { 4.0 } else { 8.0 } } else if teach { 14.0 } else { 26.0 };
        let avail = rect.shrink(margin);
        let scale_fit = (avail.width() / PAGE_W).min(avail.height() / PAGE_H);
        let page_size = Vec2::new(PAGE_W, PAGE_H) * scale_fit;
        let page_rect = Rect::from_center_size(avail.center(), page_size);
        let scale = scale_fit * self.zoom;
        let origin = page_rect.min + self.pan;

        // shadow + page
        painter.rect_filled(page_rect.translate(Vec2::new(0.0, 5.0)), 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, 45));
        let clip = painter.with_clip_rect(page_rect);
        let page = &self.board.pages[self.page];
        clip.rect_filled(page_rect, 2.0, page.bg.base());
        let step = 48.0 * scale;
        let line_c = Color32::from_rgba_unmultiplied(120, 140, 160, 70);
        if step > 4.0 {
            match page.bg {
                Bg::Grid | Bg::Lines => {
                    let mut y = page_rect.min.y + (origin.y - page_rect.min.y).rem_euclid(step);
                    while y < page_rect.max.y {
                        clip.line_segment([Pos2::new(page_rect.min.x, y), Pos2::new(page_rect.max.x, y)], Stroke::new(1.0, line_c));
                        y += step;
                    }
                    if page.bg == Bg::Grid {
                        let mut x = page_rect.min.x + (origin.x - page_rect.min.x).rem_euclid(step);
                        while x < page_rect.max.x {
                            clip.line_segment([Pos2::new(x, page_rect.min.y), Pos2::new(x, page_rect.max.y)], Stroke::new(1.0, line_c));
                            x += step;
                        }
                    }
                }
                _ => {}
            }
        }
        for o in &page.objects { draw_obj(&clip, o, origin, scale, Some(&self.textures)); }
        if self.show_answers {
            for o in &page.answer_objects { draw_obj(&clip, o, origin, scale, Some(&self.textures)); }
        }
        if let Some(o) = &self.drawing { draw_obj(&clip, o, origin, scale, Some(&self.textures)); }
        if let Some(sel) = self.selected {
            if let Some(o) = self.board.pages[self.page].objects.get(sel) {
                let b = o.bbox();
                let sr = Rect::from_two_pos(origin + b.min.to_vec2() * scale, origin + b.max.to_vec2() * scale);
                clip.rect_stroke(sr.expand(6.0), 4.0, Stroke::new(1.5, GREEN));
                for corner in [sr.min, Pos2::new(sr.max.x, sr.min.y), sr.max, Pos2::new(sr.min.x, sr.max.y)] {
                    clip.circle_filled(corner, 4.0, Color32::WHITE);
                    clip.circle_stroke(corner, 4.0, Stroke::new(1.5, GREEN));
                }
            }
        }
        painter.rect_stroke(page_rect, 2.0, Stroke::new(1.0, Color32::from_rgb(200, 204, 210)));

        let (scroll, zoom_delta) = ui.ctx().input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        if resp.hovered() && scroll != 0.0 && ui.ctx().input(|i| i.modifiers.command || i.modifiers.ctrl) {
            self.zoom = (self.zoom * (1.0 + scroll * 0.001)).clamp(0.3, 5.0);
        }
        if zoom_delta != 1.0 { self.zoom = (self.zoom * zoom_delta).clamp(0.3, 5.0); }

        if let Some(pos) = resp.interact_pointer_pos() {
            let w = Pos2::new(0.0, 0.0) + (pos - origin) / scale;
            let inside = page_rect.contains(pos) || self.drawing.is_some();
            if resp.drag_started() && inside {
                self.drag_start = Some(w);
                match self.tool {
                    Tool::Pen | Tool::Highlighter => {
                        self.push_undo();
                        let alpha = if self.tool == Tool::Highlighter { 90 } else { 255 };
                        let w0 = if self.tool == Tool::Highlighter { self.width * 3.0 } else { self.width };
                        self.drawing = Some(Obj::Pen { pts: vec![[round1(w.x), round1(w.y)]], widths: vec![round1(w0)], color: self.color, alpha });
                    }
                    Tool::Shape(kind) => {
                        self.push_undo();
                        self.drawing = Some(kind.make([w.x, w.y], [w.x, w.y], self.color, self.width));
                    }
                    Tool::Eraser => { self.push_undo(); self.erase_at(w, scale); }
                    Tool::Select => {
                        self.selected = self.board.pages[self.page].objects.iter().rposition(|o| o.hit(w, 8.0 / scale));
                        self.right_tab = RightTab::Props;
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
                            // 采样最小间距过滤：页坐标至少 2.0（放大时按屏幕 1.5px）
                            if d > (1.5 / scale).max(2.0) {
                                let base = if self.tool == Tool::Highlighter { self.width * 3.0 } else { self.width };
                                let target = base * (1.15 - (d / 60.0).min(0.65));
                                let prev_w = *widths.last().unwrap();
                                let mid = [round1((last[0] + w.x) / 2.0), round1((last[1] + w.y) / 2.0)];
                                pts.push(mid); widths.push(round1((prev_w + target) / 2.0));
                                pts.push([round1(w.x), round1(w.y)]); widths.push(round1(target));
                            }
                        }
                    }
                    Tool::Shape(kind) => {
                        if let Some(start) = self.drag_start {
                            self.drawing = Some(kind.make([start.x, start.y], [w.x, w.y], self.color, self.width));
                        }
                    }
                    Tool::Eraser => self.erase_at(w, scale),
                    Tool::Select => {
                        if let (Some(sel), Some(last)) = (self.selected, self.move_last) {
                            if let Some(o) = self.board.pages[self.page].objects.get_mut(sel) { o.translate(w - last); }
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
                if let Some(mut o) = self.drawing.take() {
                    if let Obj::Pen { pts, widths, .. } = &mut o {
                        let (p2, w2) = compress_pen(pts, widths);
                        *pts = p2; *widths = w2;
                    }
                    let keep = match &o { Obj::Pen { pts, .. } => pts.len() > 1, _ => true };
                    if keep { self.board.pages[self.page].objects.push(o); }
                }
                self.drag_start = None;
                self.move_last = None;
            }
            if resp.clicked() && self.tool == Tool::Text && page_rect.contains(pos) {
                self.text_edit = Some((w, String::new()));
            }
        }

        if let Some((pos, text)) = &mut self.text_edit {
            let screen = origin + pos.to_vec2() * scale;
            let mut commit = false;
            egui::Area::new(egui::Id::new("text_edit")).fixed_pos(screen)
                .order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        let r = ui.add(egui::TextEdit::singleline(text).desired_width(260.0).hint_text("输入文字，回车确认"));
                        r.request_focus();
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                        if ui.button("确定").clicked() { commit = true; }
                    });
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
    }

    fn color_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (_, c) in PALETTE {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
                ui.painter().circle_filled(rect.center(), 9.0, col(*c));
                ui.painter().circle_stroke(rect.center(), 9.0, Stroke::new(1.0, Color32::from_rgb(210, 214, 220)));
                if self.color == *c {
                    ui.painter().circle_stroke(rect.center(), 11.5, Stroke::new(2.0, GREEN));
                }
                if resp.clicked() { self.color = *c; }
            }
        });
    }

    // ---------- prep mode ----------
    fn prep_ui(&mut self, ctx: &egui::Context) {
        // 手机横屏（小高度/窄宽）紧凑布局；桌面保持原样
        let screen = ctx.screen_rect();
        let compact = screen.height() <= 520.0 || screen.width() <= 900.0;
        if !self.layout_init {
            self.layout_init = true;
            if compact { self.pages_open = false; self.right_open = false; }
        }
        // title bar (dark)
        egui::TopBottomPanel::top("title")
            .frame(egui::Frame { fill: DARK, inner_margin: egui::Margin::symmetric(if compact { 8.0 } else { 14.0 }, 0.0), ..Default::default() })
            .exact_height(if compact { 32.0 } else { 40.0 })
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("▦").color(GREEN).size(if compact { 14.0 } else { 17.0 }));
                    ui.label(RichText::new(format!("{} - {}", self.course_name,
                        if self.dirty { "未保存" } else { "已保存" })).color(Color32::WHITE).size(if compact { 12.5 } else { 14.0 }));
                    ui.add_space(if compact { 6.0 } else { 18.0 });
                    for (label, panel) in [("文件", Panel::File), ("分享", Panel::Share)] {
                        let b = egui::Button::new(RichText::new(label).color(Color32::from_rgb(220, 224, 230)).size(13.0))
                            .fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
                        if ui.add(b).clicked() {
                            self.panel = if self.panel == panel { Panel::None } else { panel };
                        }
                    }
                    if compact {
                        // 手机上页面栏/属性面板默认收起，标题栏开关抽屉
                        for (label, open) in [("页面", self.pages_open), ("属性", self.right_open)] {
                            let b = egui::Button::new(RichText::new(label)
                                .color(if open { GREEN } else { Color32::from_rgb(220, 224, 230) }).size(12.5))
                                .fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
                            if ui.add(b).clicked() {
                                if label == "页面" { self.pages_open = !self.pages_open; }
                                else { self.right_open = !self.right_open; }
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if compact {
                            ui.label(RichText::new("非官方").color(MUTED).size(11.0));
                            return;
                        }
                        ui.label(RichText::new("✕").color(MUTED).size(14.0));
                        ui.add_space(10.0);
                        ui.label(RichText::new("▢").color(MUTED).size(14.0));
                        ui.add_space(10.0);
                        ui.label(RichText::new("—").color(MUTED).size(14.0));
                        ui.add_space(16.0);
                        ui.label(RichText::new("希沃白板5 Rust版 · 非官方").color(MUTED).size(12.0));
                    });
                });
            });

        // ribbon
        egui::TopBottomPanel::top("ribbon")
            .frame(egui::Frame { fill: Color32::WHITE, inner_margin: egui::Margin::symmetric(if compact { 6.0 } else { 10.0 }, if compact { 3.0 } else { 6.0 }),
                stroke: Stroke::new(1.0, Color32::from_rgb(228, 231, 235)), ..Default::default() })
            .exact_height(if compact { 54.0 } else { 76.0 })
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let teach = egui::Button::new(RichText::new("▶ 开始授课").color(Color32::WHITE).size(if compact { 13.0 } else { 15.0 }).strong())
                        .fill(GREEN).rounding(6.0).min_size(if compact { Vec2::new(92.0, 36.0) } else { Vec2::new(118.0, 46.0) });
                    if ui.add(teach).clicked() { self.mode = Mode::Teach; self.panel = Panel::None; }
                    ui.add_space(if compact { 4.0 } else { 10.0 });
                    ui.separator();
                    let items: [(&str, Panel, Color32); 11] = [
                        ("文本", Panel::None, Color32::from_rgb(60, 130, 220)),
                        ("形状", Panel::Shapes, Color32::from_rgb(240, 140, 20)),
                        ("多媒体", Panel::Media, Color32::from_rgb(20, 170, 160)),
                        ("表格", Panel::Table, Color32::from_rgb(90, 170, 60)),
                        ("课堂活动", Panel::Activity, Color32::from_rgb(230, 90, 90)),
                        ("思维导图", Panel::Mindmap, Color32::from_rgb(150, 90, 210)),
                        ("统计图表", Panel::Chart, Color32::from_rgb(40, 150, 220)),
                        ("几何", Panel::Geometry, Color32::from_rgb(230, 170, 30)),
                        ("公式", Panel::Formula, Color32::from_rgb(90, 110, 200)),
                        ("函数", Panel::Function, Color32::from_rgb(220, 90, 160)),
                        ("学科工具", Panel::Subject, Color32::from_rgb(110, 130, 150)),
                    ];
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            for (label, panel, color) in items {
                                let active = (label == "文本" && self.tool == Tool::Text)
                                    || (panel != Panel::None && self.panel == panel);
                                let (rect, resp) = ui.allocate_exact_size(if compact { Vec2::new(52.0, 46.0) } else { Vec2::new(66.0, 62.0) }, egui::Sense::click());
                                let p = ui.painter();
                                if active || resp.hovered() {
                                    p.rect_filled(rect, 8.0, Color32::from_rgb(238, 246, 241));
                                }
                                draw_icon(p, label, rect.center() + Vec2::new(0.0, if compact { -8.0 } else { -10.0 }), color);
                                p.text(rect.center() + Vec2::new(0.0, if compact { 13.0 } else { 17.0 }), egui::Align2::CENTER_CENTER, label,
                                    egui::FontId::proportional(if compact { 11.0 } else { 12.5 }), INK);
                                if resp.clicked() {
                                    if label == "文本" {
                                        self.tool = Tool::Text;
                                        self.panel = Panel::None;
                                        self.status = "点画布任意位置输入文本".into();
                                    } else {
                                        self.panel = if self.panel == panel { Panel::None } else { panel };
                                    }
                                }
                            }
                        });
                    });
                });
            });

        // status bar
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame { fill: Color32::from_rgb(247, 248, 250),
                inner_margin: egui::Margin::symmetric(if compact { 8.0 } else { 14.0 }, 0.0),
                stroke: Stroke::new(1.0, Color32::from_rgb(228, 231, 235)), ..Default::default() })
            .exact_height(if compact { 22.0 } else { 28.0 })
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(format!("课件  第{}页，共{}页", self.page + 1, self.board.pages.len()))
                        .color(MUTED).size(12.5));
                    if !compact {
                        ui.add_space(16.0);
                        ui.label(RichText::new(&self.status).color(MUTED).size(12.5));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("＋").clicked() { self.zoom = (self.zoom * 1.2).min(5.0); }
                        ui.label(RichText::new(format!("{:.0}%", self.zoom * 100.0)).color(INK).size(12.5));
                        if ui.small_button("－").clicked() { self.zoom = (self.zoom / 1.2).max(0.3); }
                        if ui.small_button("适应页面").clicked() { self.zoom = 1.0; self.pan = Vec2::ZERO; }
                    });
                });
            });

        // left page column（手机上可收起成窄条）
        let pages_collapsed = compact && !self.pages_open;
        egui::SidePanel::left("pages")
            .frame(egui::Frame { fill: Color32::from_rgb(245, 246, 248),
                inner_margin: egui::Margin::same(if compact { 6.0 } else { 10.0 }),
                stroke: Stroke::new(1.0, Color32::from_rgb(228, 231, 235)), ..Default::default() })
            .exact_width(if pages_collapsed { 40.0 } else if compact { 122.0 } else { 152.0 })
            .show(ctx, |ui| {
                if pages_collapsed {
                    ui.vertical_centered(|ui| {
                        if ui.button("»").clicked() { self.pages_open = true; }
                        ui.add_space(6.0);
                        if ui.button("＋").clicked() {
                            self.board.pages.push(Page::default());
                            self.page = self.board.pages.len() - 1;
                            self.selected = None; self.dirty = true;
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("{}/{}", self.page + 1, self.board.pages.len()))
                            .color(MUTED).size(11.0));
                    });
                    return;
                }
                if compact && ui.small_button("« 收起页面").clicked() { self.pages_open = false; }
                let new_btn = egui::Button::new(RichText::new("＋ 新建页面").color(GREEN).size(13.5))
                    .fill(Color32::WHITE).stroke(Stroke::new(1.0, Color32::from_rgb(205, 225, 215)))
                    .rounding(6.0).min_size(if compact { Vec2::new(104.0, 30.0) } else { Vec2::new(130.0, 34.0) });
                if ui.add(new_btn).clicked() {
                    self.board.pages.push(Page::default());
                    self.page = self.board.pages.len() - 1;
                    self.selected = None; self.dirty = true;
                }
                ui.add_space(10.0);
                let mut goto = None;
                let mut del_page = None;
                let mut dup_page = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, pg) in self.board.pages.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{}", i + 1)).color(
                                if i == self.page { GREEN } else { MUTED }).size(12.5));
                            let thumb_w = if compact { 84.0 } else { 112.0 };
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(thumb_w, thumb_w * 9.0 / 16.0), egui::Sense::click());
                            let p = ui.painter();
                            p.rect_filled(rect, 3.0, pg.bg.base());
                            let clip = p.with_clip_rect(rect);
                            for o in &pg.objects { draw_obj(&clip, o, rect.min, thumb_w / PAGE_W, Some(&self.textures)); }
                            p.rect_stroke(rect, 3.0, Stroke::new(if i == self.page { 2.5 } else { 1.0 },
                                if i == self.page { GREEN } else { Color32::from_rgb(205, 210, 216) }));
                            if resp.clicked() { goto = Some(i); }
                            resp.context_menu(|ui| {
                                if ui.button("复制页面").clicked() { dup_page = Some(i); ui.close_menu(); }
                                if ui.button("删除页面").clicked() { del_page = Some(i); ui.close_menu(); }
                            });
                        });
                        ui.add_space(8.0);
                    }
                });
                if let Some(i) = goto { self.page = i; self.selected = None; }
                if let Some(i) = dup_page {
                    let pg = self.board.pages[i].clone();
                    self.board.pages.insert(i + 1, pg);
                    self.page = i + 1; self.dirty = true;
                }
                if let Some(i) = del_page {
                    if self.board.pages.len() > 1 {
                        self.board.pages.remove(i);
                        if self.page >= self.board.pages.len() { self.page = self.board.pages.len() - 1; }
                        self.selected = None; self.dirty = true;
                    }
                }
            });

        // right panel（桌面常驻；手机默认收起，标题栏「属性」抽屉式打开）
        if !compact || self.right_open {
            egui::SidePanel::right("right")
                .frame(egui::Frame { fill: Color32::WHITE, inner_margin: egui::Margin::same(if compact { 8.0 } else { 12.0 }),
                    stroke: Stroke::new(1.0, Color32::from_rgb(228, 231, 235)), ..Default::default() })
                .exact_width(if compact { 236.0 } else { 224.0 })
                .show(ctx, |ui| {
                  egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if compact && ui.small_button("✕").clicked() { self.right_open = false; }
                        for (tab, label) in [(RightTab::Props, "属性"), (RightTab::Anim, "动画"), (RightTab::Layout, "版式与背景")] {
                            let active = self.right_tab == tab;
                            let b = egui::Button::new(RichText::new(label)
                                .color(if active { GREEN } else { INK }).size(13.0).strong())
                                .fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
                            if ui.add(b).clicked() { self.right_tab = tab; }
                        }
                    });
                    ui.separator();
                    match self.right_tab {
                        RightTab::Props => {
                            match self.selected.and_then(|s| self.board.pages[self.page].objects.get(s)) {
                                Some(o) => ui.label(format!("已选中：{}", o.kind_name())),
                                None => ui.label(RichText::new("未选中对象（选择工具点对象）").color(MUTED).size(12.5)),
                            };
                            ui.add_space(8.0);
                            ui.label("笔色");
                            self.color_row(ui);
                            ui.add_space(6.0);
                            ui.label(format!("粗细 {:.0}", self.width));
                            ui.add(egui::Slider::new(&mut self.width, 1.0..=24.0).show_value(false));
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("撤销").clicked() { self.do_undo(); }
                                if ui.button("重做").clicked() { self.do_redo(); }
                                if ui.button("清空本页").clicked() {
                                    self.push_undo();
                                    self.board.pages[self.page].objects.clear();
                                    self.selected = None;
                                }
                            });
                            if self.selected.is_some() {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui.button("复制选中").clicked() {
                                        if let Some(o) = self.selected
                                            .and_then(|s| self.board.pages[self.page].objects.get(s).cloned()) {
                                            self.push_undo();
                                            let mut o = o; o.translate(Vec2::new(28.0, 28.0));
                                            self.board.pages[self.page].objects.push(o);
                                            self.selected = Some(self.board.pages[self.page].objects.len() - 1);
                                        }
                                    }
                                    if ui.button("删除选中").clicked() {
                                        if let Some(sel) = self.selected.take() {
                                            self.push_undo();
                                            if sel < self.board.pages[self.page].objects.len() {
                                                self.board.pages[self.page].objects.remove(sel);
                                            }
                                        }
                                    }
                                });
                            }
                            ui.add_space(10.0);
                            ui.checkbox(&mut self.show_answers, "显示答案层");
                            ui.add_space(6.0);
                            ui.label(RichText::new("工具").color(MUTED).size(12.5));
                            ui.horizontal_wrapped(|ui| {
                                for (t, name) in [(Tool::Select, "选择"), (Tool::Pen, "钢笔"),
                                    (Tool::Highlighter, "荧光笔"), (Tool::Eraser, "橡皮"),
                                    (Tool::Text, "文本"), (Tool::Pan, "平移")] {
                                    if ui.selectable_label(self.tool == t, name).clicked() { self.tool = t; }
                                }
                            });
                        }
                        RightTab::Anim => {
                            ui.label(RichText::new("对象动画未实现。\n备课版暂不支持入场/强调动画，授课时对象直接显示。")
                                .color(MUTED).size(13.0));
                        }
                        RightTab::Layout => {
                            ui.label(RichText::new("背景").color(MUTED).size(12.5));
                            ui.add_space(4.0);
                            for bg in [Bg::White, Bg::Blackboard, Bg::Grid, Bg::Lines] {
                                let active = self.board.pages[self.page].bg == bg;
                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(if compact { 204.0 } else { 196.0 }, 52.0), egui::Sense::click());
                                let p = ui.painter();
                                p.rect_filled(rect, 5.0, bg.base());
                                if bg == Bg::Grid || bg == Bg::Lines {
                                    let lc = Color32::from_rgba_unmultiplied(120, 140, 160, 90);
                                    let mut y = rect.min.y + 13.0;
                                    while y < rect.max.y {
                                        p.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], Stroke::new(1.0, lc));
                                        y += 13.0;
                                    }
                                    if bg == Bg::Grid {
                                        let mut x = rect.min.x + 13.0;
                                        while x < rect.max.x {
                                            p.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], Stroke::new(1.0, lc));
                                            x += 13.0;
                                        }
                                    }
                                }
                                p.rect_stroke(rect, 5.0, Stroke::new(if active { 2.5 } else { 1.0 },
                                    if active { GREEN } else { Color32::from_rgb(205, 210, 216) }));
                                p.text(rect.left_bottom() + Vec2::new(8.0, -5.0), egui::Align2::LEFT_BOTTOM, bg.name(),
                                    egui::FontId::proportional(12.5),
                                    if bg == Bg::Blackboard { Color32::WHITE } else { MUTED });
                                if resp.clicked() { self.board.pages[self.page].bg = bg; self.dirty = true; }
                                ui.add_space(8.0);
                            }
                            ui.separator();
                            ui.label(RichText::new("版式").color(MUTED).size(12.5));
                            ui.add_space(4.0);
                            if ui.button("标题页版式").clicked() {
                                self.insert(vec![
                                    Obj::Text { pos: [340.0, 240.0], text: "课件标题".into(), size: 64.0, color: [35, 40, 48, 255] },
                                    Obj::Text { pos: [470.0, 350.0], text: "副标题 · 年级 / 学科".into(), size: 28.0, color: [110, 118, 128, 255] },
                                ]);
                            }
                            if ui.button("标题+正文版式").clicked() {
                                self.insert(vec![
                                    Obj::Text { pos: [110.0, 80.0], text: "标题".into(), size: 44.0, color: [35, 40, 48, 255] },
                                    Obj::Line { a: [112.0, 150.0], b: [1168.0, 150.0], color: [0, 176, 96, 255], width: 4.0 },
                                    Obj::Text { pos: [110.0, 190.0], text: "正文内容……".into(), size: 28.0, color: [70, 76, 86, 255] },
                                ]);
                            }
                        }
                    }
                  });
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame { fill: Color32::from_rgb(232, 234, 237), ..Default::default() })
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                self.canvas(ui, rect, false);
            });

        self.dropdown(ctx);
    }

    // ---------- ribbon dropdown panels ----------
    fn dropdown(&mut self, ctx: &egui::Context) {
        if self.panel == Panel::None || self.mode != Mode::Prep { return; }
        let x: f32 = match self.panel {
            Panel::File => 170.0, Panel::Share => 230.0, Panel::Shapes => 330.0,
            Panel::Media => 400.0, Panel::Table => 466.0, Panel::Activity => 532.0,
            Panel::Mindmap => 610.0, Panel::Chart => 690.0, Panel::Geometry => 780.0,
            Panel::Formula => 846.0, Panel::Function => 912.0, Panel::Subject => 980.0,
            Panel::None => 0.0,
        };
        let scr = ctx.screen_rect();
        let compact = scr.height() <= 520.0 || scr.width() <= 900.0;
        let x = x.min((scr.width() - 356.0).max(8.0));
        egui::Area::new(egui::Id::new("dropdown"))
            .fixed_pos(Pos2::new(x, if compact { 90.0 } else { 122.0 }))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame {
                    fill: Color32::WHITE, rounding: egui::Rounding::same(10.0),
                    inner_margin: egui::Margin::same(14.0),
                    stroke: Stroke::new(1.0, Color32::from_rgb(220, 224, 230)),
                    shadow: egui::epaint::Shadow { offset: Vec2::new(0.0, 6.0), blur: 18.0, spread: 0.0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 55) },
                    ..Default::default()
                }.show(ui, |ui| {
                    ui.set_max_width((scr.width() - 44.0).clamp(240.0, 340.0));
                    ui.set_max_height((scr.height() - if compact { 108.0 } else { 140.0 }).max(160.0));
                    match self.panel {
                        Panel::File => {
                            ui.label(RichText::new("文件").strong().size(14.0));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| { ui.label("课件名"); ui.text_edit_singleline(&mut self.course_name); });
                            ui.horizontal(|ui| { ui.label("路径"); ui.text_edit_singleline(&mut self.file_path); });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.button("保存课件").clicked() { self.save(); }
                                if ui.button("打开课件").clicked() { self.open(); }
                                if ui.button("导出 PNG").clicked() { self.export_png(); }
                            });
                            ui.label(RichText::new("支持希沃课件 .enbx / .enxb：路径填课件文件后点「打开课件」，或把文件拖进窗口。导入后保存为 JSON 工程。Android 填完整路径如 /sdcard/Download/课件.enbx；Web 版拖放文件导入。").color(MUTED).size(12.0));
                            ui.checkbox(&mut self.show_answers, "显示答案层（课件里点击后出现的元素）");
                        }
                        Panel::Share => {
                            ui.label(RichText::new("分享").strong().size(14.0));
                            ui.add_space(6.0);
                            ui.label("本地版无云分享链接。导出文件后自行发送：");
                            ui.horizontal(|ui| {
                                if ui.button("导出 PNG").clicked() { self.export_png(); }
                                if ui.button("保存课件 JSON").clicked() { self.save(); }
                            });
                        }
                        Panel::Shapes | Panel::Geometry => {
                            let kinds: &[ShapeKind] = if self.panel == Panel::Shapes {
                                &[ShapeKind::Line, ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Triangle,
                                  ShapeKind::Diamond, ShapeKind::Pentagon, ShapeKind::Hexagon, ShapeKind::Arrow]
                            } else {
                                &[ShapeKind::Triangle, ShapeKind::Rect, ShapeKind::Ellipse, ShapeKind::Cube,
                                  ShapeKind::Cylinder, ShapeKind::Cone, ShapeKind::Sphere, ShapeKind::Line]
                            };
                            ui.label(RichText::new(if self.panel == Panel::Shapes { "形状" } else { "几何" }).strong().size(14.0));
                            ui.add_space(6.0);
                            egui::Grid::new("shape_grid").num_columns(4).spacing([8.0, 8.0]).show(ui, |ui| {
                                for (i, kind) in kinds.iter().enumerate() {
                                    let active = self.tool == Tool::Shape(*kind);
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(72.0, 62.0), egui::Sense::click());
                                    let p = ui.painter();
                                    if active || resp.hovered() { p.rect_filled(rect, 8.0, Color32::from_rgb(238, 246, 241)); }
                                    let preview = kind.make([0.0, 0.0], [40.0, 30.0], [70, 80, 95, 255], 2.0);
                                    draw_obj(p, &preview, rect.center() + Vec2::new(-20.0, -22.0), 1.0, None);
                                    p.text(rect.center() + Vec2::new(0.0, 20.0), egui::Align2::CENTER_CENTER, kind.name(),
                                        egui::FontId::proportional(12.0), INK);
                                    if resp.clicked() {
                                        self.tool = Tool::Shape(*kind);
                                        self.panel = Panel::None;
                                        self.status = format!("在画布上拖动画{}", kind.name());
                                    }
                                    if i % 4 == 3 { ui.end_row(); }
                                }
                            });
                        }
                        Panel::Media => {
                            ui.label(RichText::new("多媒体").strong().size(14.0));
                            ui.add_space(6.0);
                            ui.label(RichText::new("插入图片/音视频文件未实现，先插入占位框占版式。").color(MUTED).size(12.5));
                            if ui.button("插入媒体占位框").clicked() {
                                self.insert(vec![
                                    Obj::Rect { a: [440.0, 200.0], b: [840.0, 470.0], color: [140, 150, 162, 255], width: 3.0 },
                                    Obj::Text { pos: [560.0, 315.0], text: "多媒体占位".into(), size: 30.0, color: [140, 150, 162, 255] },
                                ]);
                            }
                        }
                        Panel::Table => {
                            ui.label(RichText::new("表格").strong().size(14.0));
                            ui.add_space(6.0);
                            for (rows, cols) in [(3usize, 3usize), (4, 4), (5, 3)] {
                                if ui.button(format!("插入 {rows} 行 × {cols} 列")).clicked() {
                                    let (x0, y0, w, h) = (340.0f32, 180.0f32, 600.0f32, 360.0f32);
                                    let mut objs = vec![Obj::Rect { a: [x0, y0], b: [x0 + w, y0 + h], color: [90, 100, 112, 255], width: 3.0 }];
                                    for i in 1..cols {
                                        let x = x0 + w * i as f32 / cols as f32;
                                        objs.push(Obj::Line { a: [x, y0], b: [x, y0 + h], color: [90, 100, 112, 255], width: 2.0 });
                                    }
                                    for i in 1..rows {
                                        let y = y0 + h * i as f32 / rows as f32;
                                        objs.push(Obj::Line { a: [x0, y], b: [x0 + w, y], color: [90, 100, 112, 255], width: 2.0 });
                                    }
                                    self.insert(objs);
                                }
                            }
                        }
                        Panel::Activity => {
                            ui.label(RichText::new("课堂活动").strong().size(14.0));
                            ui.add_space(6.0);
                            ui.label(RichText::new("计时器").color(MUTED).size(12.5));
                            ui.horizontal(|ui| {
                                ui.add(egui::Slider::new(&mut self.timer_secs, 10.0..=600.0).suffix(" 秒"));
                                if ui.button("开始").clicked() {
                                    self.timer_end = Some(ctx.input(|i| i.time) + self.timer_secs as f64);
                                }
                                if ui.button("停止").clicked() { self.timer_end = None; }
                            });
                            if let Some(end) = self.timer_end {
                                let left = (end - ctx.input(|i| i.time)).max(0.0);
                                ui.label(RichText::new(format!("剩余 {:02}:{:02}", (left / 60.0) as i32, (left % 60.0) as i32))
                                    .size(26.0).strong().color(if left <= 0.0 { Color32::RED } else { GREEN }));
                                ctx.request_repaint();
                            }
                            ui.separator();
                            ui.label(RichText::new("随机点名（一行一个名字）").color(MUTED).size(12.5));
                            ui.add(egui::TextEdit::multiline(&mut self.names).desired_rows(4).desired_width(280.0));
                            ui.horizontal(|ui| {
                                if ui.button("随机点一个").clicked() {
                                    let list: Vec<&str> = self.names.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                                    if !list.is_empty() {
                                        let seed = (ctx.input(|i| i.time) * 1000.0) as usize;
                                        self.picked = list[seed % list.len()].to_string();
                                    }
                                }
                                if !self.picked.is_empty() {
                                    ui.label(RichText::new(format!("👉 {}", self.picked)).size(18.0).strong().color(GREEN));
                                }
                            });
                        }
                        Panel::Mindmap => {
                            ui.label(RichText::new("思维导图").strong().size(14.0));
                            ui.add_space(6.0);
                            if ui.button("插入思维导图骨架").clicked() {
                                let mut objs = vec![
                                    Obj::Rect { a: [540.0, 320.0], b: [740.0, 400.0], color: [150, 90, 210, 255], width: 4.0 },
                                    Obj::Text { pos: [585.0, 345.0], text: "中心主题".into(), size: 30.0, color: [60, 50, 80, 255] },
                                ];
                                for (i, y) in [170.0f32, 330.0, 490.0].iter().enumerate() {
                                    objs.push(Obj::Line { a: [740.0, 360.0], b: [900.0, y + 30.0], color: [150, 90, 210, 255], width: 3.0 });
                                    objs.push(Obj::Rect { a: [900.0, *y], b: [1080.0, y + 60.0], color: [150, 90, 210, 255], width: 3.0 });
                                    objs.push(Obj::Text { pos: [935.0, y + 15.0], text: format!("分支{}", i + 1), size: 26.0, color: [60, 50, 80, 255] });
                                }
                                self.insert(objs);
                            }
                            ui.label(RichText::new("插入后用选择工具拖动、文本工具改字。").color(MUTED).size(12.0));
                        }
                        Panel::Chart => {
                            ui.label(RichText::new("统计图表").strong().size(14.0));
                            ui.add_space(6.0);
                            if ui.button("插入柱状图").clicked() {
                                let data = [("一月", 180.0f32), ("二月", 260.0), ("三月", 150.0), ("四月", 320.0)];
                                let mut objs = vec![
                                    Obj::Line { a: [340.0, 560.0], b: [980.0, 560.0], color: [90, 100, 112, 255], width: 3.0 },
                                    Obj::Line { a: [340.0, 560.0], b: [340.0, 160.0], color: [90, 100, 112, 255], width: 3.0 },
                                ];
                                for (i, (label, v)) in data.iter().enumerate() {
                                    let x = 400.0 + i as f32 * 150.0;
                                    objs.push(Obj::Rect { a: [x, 560.0 - v], b: [x + 80.0, 560.0], color: [40, 150, 220, 255], width: 4.0 });
                                    objs.push(Obj::Text { pos: [x + 8.0, 575.0], text: label.to_string(), size: 24.0, color: [70, 76, 86, 255] });
                                }
                                self.insert(objs);
                            }
                        }
                        Panel::Formula => {
                            ui.label(RichText::new("公式").strong().size(14.0));
                            ui.add_space(6.0);
                            for f in ["a² + b² = c²", "S = πr²", "v = s / t", "x = (-b ± √(b²-4ac)) / 2a"] {
                                if ui.button(f).clicked() {
                                    self.insert(vec![Obj::Text { pos: [440.0, 320.0], text: f.into(), size: 44.0, color: [35, 40, 48, 255] }]);
                                }
                            }
                            ui.label(RichText::new("公式编辑器未实现，以文本插入。").color(MUTED).size(12.0));
                        }
                        Panel::Function => {
                            ui.label(RichText::new("函数").strong().size(14.0));
                            ui.add_space(6.0);
                            if ui.button("插入 y = x² 图像").clicked() {
                                let mut objs = vec![
                                    Obj::Arrow { a: [340.0, 560.0], b: [980.0, 560.0], color: [90, 100, 112, 255], width: 3.0 },
                                    Obj::Arrow { a: [660.0, 620.0], b: [660.0, 120.0], color: [90, 100, 112, 255], width: 3.0 },
                                    Obj::Text { pos: [880.0, 180.0], text: "y = x²".into(), size: 34.0, color: [220, 90, 160, 255] },
                                ];
                                let mut pts = vec![]; let mut widths = vec![];
                                for i in 0..=60 {
                                    let x = -2.4 + i as f32 / 60.0 * 4.8;
                                    pts.push([660.0 + x * 110.0, 560.0 - x * x * 62.0]);
                                    widths.push(4.0);
                                }
                                objs.push(Obj::Pen { pts, widths, color: [220, 90, 160, 255], alpha: 255 });
                                self.insert(objs);
                            }
                        }
                        Panel::Subject => {
                            ui.label(RichText::new("学科工具").strong().size(14.0));
                            ui.add_space(6.0);
                            if ui.button("插入直尺").clicked() {
                                let mut objs = vec![Obj::Rect { a: [340.0, 520.0], b: [980.0, 580.0], color: [110, 130, 150, 255], width: 3.0 }];
                                for i in 0..=16 {
                                    let x = 340.0 + i as f32 * 40.0;
                                    let len = if i % 4 == 0 { 26.0 } else { 14.0 };
                                    objs.push(Obj::Line { a: [x, 520.0], b: [x, 520.0 + len], color: [110, 130, 150, 255], width: 2.0 });
                                }
                                self.insert(objs);
                            }
                            if ui.button("插入量角器").clicked() {
                                let mut pts: Vec<[f32; 2]> = (0..=36).map(|i| {
                                    let t = i as f32 / 36.0 * std::f32::consts::PI;
                                    [640.0 + t.cos() * 260.0, 520.0 - t.sin() * 260.0]
                                }).collect();
                                pts.push([380.0, 520.0]);
                                self.insert(vec![Obj::Poly { pts, color: [110, 130, 150, 255], width: 3.0, closed: true }]);
                            }
                        }
                        Panel::None => {}
                    }
                });
            });
    }

    // ---------- teach mode ----------
    fn teach_ui(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let compact = screen.height() <= 520.0 || screen.width() <= 900.0;
        egui::CentralPanel::default()
            .frame(egui::Frame { fill: Color32::from_rgb(24, 26, 30), ..Default::default() })
            .show(ctx, |ui| {
                let mut rect = ui.available_rect_before_wrap();
                // 手机上给底部工具条留位，画布不被工具条/退出按钮遮住
                if compact { rect.max.y -= 62.0; }
                self.canvas(ui, rect, true);
            });

        // exit + page indicator
        egui::Area::new(egui::Id::new("teach_exit"))
            .anchor(egui::Align2::RIGHT_TOP, if compact { Vec2::new(-8.0, 8.0) } else { Vec2::new(-16.0, 14.0) })
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let b = egui::Button::new(RichText::new("退出授课").color(Color32::WHITE).size(if compact { 12.5 } else { 13.5 }))
                    .fill(Color32::from_rgba_unmultiplied(30, 34, 40, 215)).rounding(18.0)
                    .min_size(if compact { Vec2::new(88.0, 32.0) } else { Vec2::new(104.0, 36.0) });
                if ui.add(b).clicked() { self.mode = Mode::Prep; }
            });

        // floating toolbar
        egui::Area::new(egui::Id::new("teach_tools"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, if compact { -6.0 } else { -18.0 }))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame {
                    fill: Color32::from_rgba_unmultiplied(30, 34, 40, 232),
                    rounding: egui::Rounding::same(16.0),
                    inner_margin: egui::Margin::symmetric(if compact { 8.0 } else { 12.0 }, if compact { 5.0 } else { 8.0 }),
                    stroke: Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40)),
                    shadow: egui::epaint::Shadow { offset: Vec2::new(0.0, 6.0), blur: 20.0, spread: 0.0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 90) },
                    ..Default::default()
                }.show(ui, |ui| {
                  ui.set_max_width((screen.width() - 16.0).max(280.0));
                  egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        let tools = [
                            (Tool::Select, "选择"), (Tool::Pen, "笔"),
                            (Tool::Highlighter, "荧光笔"), (Tool::Eraser, "橡皮"),
                            (Tool::Shape(ShapeKind::Rect), "形状"), (Tool::Text, "文本"),
                        ];
                        for (t, label) in tools {
                            let active = self.tool == t
                                || (label == "形状" && matches!(self.tool, Tool::Shape(_)));
                            let (rect, resp) = ui.allocate_exact_size(if compact { Vec2::new(46.0, 44.0) } else { Vec2::new(54.0, 52.0) }, egui::Sense::click());
                            let p = ui.painter();
                            if active { p.rect_filled(rect, 10.0, GREEN); }
                            else if resp.hovered() { p.rect_filled(rect, 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)); }
                            draw_tool_icon(p, label, rect.center() + Vec2::new(0.0, if compact { -8.0 } else { -9.0 }));
                            p.text(rect.center() + Vec2::new(0.0, if compact { 12.0 } else { 14.0 }), egui::Align2::CENTER_CENTER, label,
                                egui::FontId::proportional(if compact { 10.5 } else { 11.5 }), Color32::from_rgb(215, 220, 226));
                            if resp.clicked() { self.tool = t; }
                        }
                        ui.separator();
                        for (_, c) in PALETTE.iter().take(6) {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(if compact { 21.0 } else { 24.0 }), egui::Sense::click());
                            ui.painter().circle_filled(rect.center(), 9.0, col(*c));
                            if self.color == *c {
                                ui.painter().circle_stroke(rect.center(), 11.5, Stroke::new(2.0, GREEN));
                            }
                            if resp.clicked() { self.color = *c; }
                        }
                        ui.separator();
                        let nav = |ui: &mut egui::Ui, icon: &str, label: &str| -> bool {
                            let (rect, resp) = ui.allocate_exact_size(if compact { Vec2::new(46.0, 44.0) } else { Vec2::new(54.0, 52.0) }, egui::Sense::click());
                            let p = ui.painter();
                            if resp.hovered() { p.rect_filled(rect, 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)); }
                            p.text(rect.center() + Vec2::new(0.0, if compact { -8.0 } else { -9.0 }), egui::Align2::CENTER_CENTER, icon,
                                egui::FontId::proportional(if compact { 17.0 } else { 19.0 }), Color32::WHITE);
                            p.text(rect.center() + Vec2::new(0.0, if compact { 12.0 } else { 14.0 }), egui::Align2::CENTER_CENTER, label,
                                egui::FontId::proportional(if compact { 10.5 } else { 11.5 }), Color32::from_rgb(215, 220, 226));
                            resp.clicked()
                        };
                        if nav(ui, "↩", "撤销") { self.do_undo(); }
                        if nav(ui, if self.show_answers { "◉" } else { "◎" }, "答案") {
                            self.show_answers = !self.show_answers;
                        }
                        if nav(ui, "‹", "上一页") && self.page > 0 { self.page -= 1; self.selected = None; }
                        ui.label(RichText::new(format!("{}/{}", self.page + 1, self.board.pages.len()))
                            .color(Color32::WHITE).size(14.0));
                        if nav(ui, "›", "下一页") {
                            if self.page + 1 < self.board.pages.len() { self.page += 1; }
                            else {
                                self.board.pages.push(Page::default());
                                self.page = self.board.pages.len() - 1;
                                self.dirty = true;
                            }
                            self.selected = None;
                        }
                    });
                  });
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.themed {
            self.themed = true;
            let mut visuals = egui::Visuals::light();
            visuals.panel_fill = Color32::WHITE;
            visuals.window_fill = Color32::WHITE;
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0, 176, 96, 60);
            ctx.set_visuals(visuals);
        }
        self.ensure_textures(ctx);
        // 拖放导入 .enbx/.enxb（桌面路径 / Web 文件字节）
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let name = f.path.as_ref().map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| f.name.clone());
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".enbx") || lower.ends_with(".enxb") {
                if let Some(bytes) = &f.bytes {
                    self.import_enbx(bytes, &name);
                } else if let Some(path) = &f.path {
                    match std::fs::read(path) {
                        Ok(bytes) => self.import_enbx(&bytes, &name),
                        Err(e) => self.status = format!("导入失败: {e}"),
                    }
                }
            } else if lower.ends_with(".json") {
                if let Some(path) = &f.path {
                    self.file_path = path.to_string_lossy().to_string();
                    self.open();
                }
            } else {
                self.status = format!("不支持拖放 {name}（只收 .enbx/.enxb/.json）");
            }
        }
        self.frames += 1;
        if let Some(path) = self.shot_path.clone() {
            ctx.request_repaint();
            if self.frames == 14 {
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

        let (undo, redo, del, esc) = ctx.input(|i| (
            i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
            i.modifiers.command && (i.key_pressed(egui::Key::Y) || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
            i.key_pressed(egui::Key::Escape),
        ));
        if undo { self.do_undo(); }
        if redo { self.do_redo(); }
        if esc {
            if self.panel != Panel::None { self.panel = Panel::None; }
            else if self.mode == Mode::Teach { self.mode = Mode::Prep; }
        }
        if del && self.text_edit.is_none() {
            if let Some(sel) = self.selected.take() {
                self.push_undo();
                if sel < self.board.pages[self.page].objects.len() {
                    self.board.pages[self.page].objects.remove(sel);
                }
            }
        }

        match self.mode {
            Mode::Prep => self.prep_ui(ctx),
            Mode::Teach => self.teach_ui(ctx),
        }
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

#[cfg(test)]
mod pen_tests {
    use super::*;

    #[test]
    fn scribble_compression() {
        // 模拟一笔上万点乱涂：密集采样 + 抖动
        let mut pts = vec![];
        let mut widths = vec![];
        for i in 0..12_000 {
            let t = i as f32 / 12_000.0;
            let x = 100.0 + t * 1000.0 + (t * 900.0).sin() * 18.0;
            let y = 360.0 + (t * 140.0).sin() * 160.0 + (i % 7) as f32 * 0.37;
            pts.push([x, y]);
            widths.push(4.123456);
        }
        let raw = Obj::Pen { pts: pts.clone(), widths: widths.clone(), color: [0, 0, 0, 255], alpha: 255 };
        let raw_json = serde_json::to_string(&raw).unwrap().len();
        let (p2, w2) = compress_pen(&pts, &widths);
        let comp = Obj::Pen { pts: p2.clone(), widths: w2, color: [0, 0, 0, 255], alpha: 255 };
        let comp_json = serde_json::to_string(&comp).unwrap().len();
        println!("乱涂压缩: {} 点 -> {} 点, JSON {} B -> {} B ({:.1}%)",
            pts.len(), p2.len(), raw_json, comp_json,
            comp_json as f32 / raw_json as f32 * 100.0);
        assert!(p2.len() < pts.len() / 5, "抽稀不够: {} -> {}", pts.len(), p2.len());
        assert!(comp_json < raw_json / 4);
        // 保形：首尾保留，坐标 1 位小数
        assert_eq!(p2.first().unwrap(), &[round1(pts[0][0]), round1(pts[0][1])]);
        for p in &p2 {
            assert!((p[0] * 10.0 - (p[0] * 10.0).round()).abs() < 0.01);
        }
    }
}
