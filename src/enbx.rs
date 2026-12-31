//! .enbx / .enxb （希沃白板课件）解析。
//!
//! 格式：ZIP 包，内含 Board.xml（<Slides><Item>Id</Item> 为页序，
//! SlideWidth/SlideHeight）、Slides/Slide_N.xml（每页，<Id> 与 Board 的
//! Item 映射排序，不信文件名序号）、Resources/<md5>.png|jpg|mp4
//! （元素以 id://<hash> 引用）、thumbnail.png 等。
//! 元素四类 Picture/Text/Shape/Group，<Elements> 顺序即 z-order；
//! DisplayRegion 为 "left,top,height,width"（高在宽前）；颜色 #AARRGGBB；
//! 文本逐 run 取字号/颜色/粗细；Group 子元素为相对局部坐标；
//! 带 <Animations> 的元素是点击后出现的答案层。
//! 解析器对标签命名做容错匹配（大小写/别名），未知元素跳过不崩。

use crate::{Bg, Board, Obj, Page, Rgba, Run, PAGE_H, PAGE_W};
use std::collections::HashMap;
use std::io::Read;

const MAX_ENTRY: u64 = 64 * 1024 * 1024;
const MAX_TOTAL: u64 = 256 * 1024 * 1024;

pub struct Imported {
    pub board: Board,
    pub title: Option<String>,
    pub warnings: Vec<String>,
}

fn read_zip(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("不是有效的 .enbx/.enxb（ZIP 读取失败）: {e}"))?;
    let mut map = HashMap::new();
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| format!("ZIP 条目读取失败: {e}"))?;
        let name = f.name().replace('\\', "/");
        // 路径穿越防护：拒绝绝对路径与 .. 段（我们只读内存，不落盘，仍拒绝可疑包）
        if name.starts_with('/') || name.split('/').any(|seg| seg == "..") {
            return Err(format!("课件包含可疑路径，已拒绝: {name}"));
        }
        if f.is_dir() { continue; }
        if f.size() > MAX_ENTRY {
            return Err(format!("课件内文件过大（{} 超过 64MB）", name));
        }
        total += f.size();
        if total > MAX_TOTAL {
            return Err("课件解压后超过 256MB，已拒绝".into());
        }
        let mut buf = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut buf).map_err(|e| format!("读取 {name} 失败: {e}"))?;
        map.insert(name, buf);
    }
    Ok(map)
}

fn xml<'a>(bytes: &'a [u8], what: &str) -> Result<roxmltree::Document<'a>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{what} 不是 UTF-8 文本"))?;
    // roxmltree 需要 &'a str；调用方保证 bytes 生命周期覆盖解析期。
    // 这里用 unsafe 延长不安全——改走泄漏一份 String 的简单路线（课件 XML 很小）。
    let leaked: &'a str = Box::leak(text.to_owned().into_boxed_str());
    roxmltree::Document::parse(leaked).map_err(|e| format!("{what} XML 解析失败: {e}"))
}

fn tag<'a>(n: roxmltree::Node<'a, 'a>) -> String {
    n.tag_name().name().to_ascii_lowercase()
}
fn child_text(n: roxmltree::Node, names: &[&str]) -> Option<String> {
    for c in n.children().filter(|c| c.is_element()) {
        if names.iter().any(|name| tag(c) == *name) {
            if let Some(t) = c.text() {
                let t = t.trim();
                if !t.is_empty() { return Some(t.to_string()); }
            }
        }
    }
    // 属性兜底
    for name in names {
        if let Some(v) = n.attribute(*name) {
            if !v.trim().is_empty() { return Some(v.trim().to_string()); }
        }
    }
    None
}
fn descendants<'a>(n: roxmltree::Node<'a, 'a>) -> Vec<roxmltree::Node<'a, 'a>> {
    n.descendants().filter(|d| d.is_element()).collect()
}
fn has_descendant(n: roxmltree::Node, names: &[&str]) -> bool {
    descendants(n).iter().any(|d| names.iter().any(|name| tag(*d) == *name))
}

pub fn parse_color(s: &str) -> Option<Rgba> {
    let s = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        8 => Some([((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8, ((v >> 24) & 0xff) as u8]),
        6 => Some([((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8, 255]),
        _ => None,
    }
}

/// DisplayRegion "left,top,height,width"（注意高宽顺序）→ (x, y, w, h)
fn region(n: roxmltree::Node) -> Option<[f32; 4]> {
    let s = child_text(n, &["displayregion", "region", "bounds"])?;
    let nums: Vec<f32> = s.split(|c: char| c == ',' || c == ';' || c == ' ')
        .filter(|p| !p.trim().is_empty())
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect();
    if nums.len() >= 4 {
        Some([nums[0], nums[1], nums[3], nums[2]]) // left, top, width, height
    } else {
        None
    }
}

fn clean_text(s: &str) -> String {
    // 清理转义残留：字面 \r\n\t、以及 CJK 之间的 rnt 残留标记
    let mut out = s.replace("\\r\\n\\t", "").replace("\\r\\n", "\n")
        .replace("\\n", "\n").replace("\\r", "").replace("\\t", " ");
    out = out.replace("\r\n", "\n").replace('\r', "");
    // "rnt" 残留：仅当它夹在非 ASCII 字符之间或位于行首尾时去掉，避免误伤英文单词
    let chars: Vec<char> = out.chars().collect();
    let mut res = String::new();
    let mut i = 0;
    while i < chars.len() {
        if i + 2 < chars.len() && chars[i] == 'r' && chars[i + 1] == 'n' && chars[i + 2] == 't' {
            let prev_ok = res.chars().last().map(|c| !c.is_ascii_alphanumeric()).unwrap_or(true);
            let next_ok = chars.get(i + 3).map(|c| !c.is_ascii_alphanumeric()).unwrap_or(true);
            if prev_ok && next_ok { i += 3; continue; }
        }
        res.push(chars[i]);
        i += 1;
    }
    res
}

struct Ctx<'a> {
    resources: &'a HashMap<String, Vec<u8>>,
    sx: f32,
    sy: f32,
    warnings: Vec<String>,
}

impl Ctx<'_> {
    fn resource(&self, idref: &str) -> Option<(&'static str, Vec<u8>)> {
        let hash = idref.trim().trim_start_matches("id://").trim_start_matches("id:");
        let hash = hash.split('/').last().unwrap_or(hash);
        for (name, data) in self.resources.iter() {
            let base = name.rsplit('/').next().unwrap_or(name);
            let stem = base.rsplit_once('.').map(|(s, _)| s).unwrap_or(base);
            if stem.eq_ignore_ascii_case(hash) {
                let ext = base.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
                let kind: &'static str = match ext.as_str() {
                    "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" => "image",
                    "mp4" | "mov" | "avi" | "mkv" | "webm" => "video",
                    "mp3" | "wav" | "ogg" | "m4a" => "audio",
                    _ => "file",
                };
                return Some((kind, data.clone()));
            }
        }
        None
    }

    fn element(&mut self, n: roxmltree::Node, ox: f32, oy: f32, out: &mut Vec<Obj>, answers: &mut Vec<Obj>) {
        let t = tag(n);
        let kind = child_text(n, &["type", "elementtype"]).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
        let is_answer = has_descendant(n, &["animations", "animation"]);
        let target_is_answer = is_answer;
        let mut push = |ctx: &mut Self, obj: Obj| {
            if target_is_answer { answers.push(obj); } else { out.push(obj); }
            let _ = ctx;
        };
        let reg = region(n).map(|[x, y, w, h]| [(x + ox) * self.sx, (y + oy) * self.sy, w * self.sx, h * self.sy]);

        if t.contains("group") || kind.contains("group") {
            let (gx, gy) = region(n).map(|r| (ox + r[0], oy + r[1])).unwrap_or((ox, oy));
            if let Some(container) = n.children().find(|c| c.is_element() && tag(*c) == "elements") {
                for c in container.children().filter(|c| c.is_element()) {
                    self.element(c, gx, gy, out, answers);
                }
            } else {
                for c in n.children().filter(|c| c.is_element() && tag(*c) != "displayregion") {
                    self.element(c, gx, gy, out, answers);
                }
            }
            return;
        }

        let [x, y, w, h] = match reg {
            Some(r) => r,
            None => return, // 无位置的元素无法渲染，跳过
        };

        if t.contains("picture") || t.contains("image") || kind.contains("picture") || kind.contains("image") {
            let src = child_text(n, &["source", "imagesource", "resourceid", "resource", "uri", "src"])
                .unwrap_or_default();
            match self.resource(&src) {
                Some(("image", data)) => match crate::image_to_png_b64(&data) {
                    Some(b64) => push(self, Obj::Image { a: [x, y], b: [x + w, y + h], png_b64: b64 }),
                    None => {
                        self.warnings.push("一张图片解码失败，已占位".into());
                        push(self, Obj::Media { a: [x, y], b: [x + w, y + h], label: "图片（解码失败）".into() });
                    }
                },
                Some((kind, _)) => push(self, Obj::Media {
                    a: [x, y], b: [x + w, y + h],
                    label: match kind { "video" => "视频", "audio" => "音频", _ => "媒体" }.into(),
                }),
                None => {
                    self.warnings.push(format!("图片资源缺失（{src}），已占位"));
                    push(self, Obj::Media { a: [x, y], b: [x + w, y + h], label: "图片（资源缺失）".into() });
                }
            }
            return;
        }

        if t.contains("video") || t.contains("audio") || t.contains("media") || kind.contains("video") || kind.contains("audio") {
            let label = if t.contains("audio") || kind.contains("audio") { "音频" } else { "视频" };
            push(self, Obj::Media { a: [x, y], b: [x + w, y + h], label: label.into() });
            return;
        }

        if t.contains("text") || kind.contains("text") {
            let runs = self.text_runs(n);
            if !runs.is_empty() {
                push(self, Obj::RichText { pos: [x, y], size: [w, h], runs });
            }
            return;
        }

        if t.contains("shape") || kind.contains("shape") || !kind.is_empty() {
            let shape_type = child_text(n, &["shapetype", "geometrytype", "geometry", "shape"])
                .unwrap_or_else(|| kind.clone()).to_ascii_lowercase();
            let fill = child_text(n, &["fill", "fillcolor", "background"]).and_then(|s| parse_color(&s));
            let stroke = child_text(n, &["stroke", "strokecolor", "bordercolor", "foreground"])
                .and_then(|s| parse_color(&s)).unwrap_or([60, 66, 76, 255]);
            let width = child_text(n, &["strokewidth", "borderwidth", "linewidth"])
                .and_then(|s| s.parse::<f32>().ok()).unwrap_or(2.5) * self.sx;
            let kind_name = if shape_type.contains("ellipse") || shape_type.contains("circle") || shape_type.contains("oval") {
                "ellipse"
            } else if shape_type.contains("triangle") {
                "triangle"
            } else if shape_type.contains("diamond") {
                "diamond"
            } else if shape_type.contains("pentagon") {
                "pentagon"
            } else if shape_type.contains("hexagon") {
                "hexagon"
            } else if shape_type.contains("arrow") {
                "arrow"
            } else if shape_type.contains("line") {
                "line"
            } else {
                "rect"
            };
            push(self, Obj::Shape {
                kind: kind_name.into(), a: [x, y], b: [x + w, y + h],
                stroke, width: width.max(1.0), fill,
            });
            return;
        }
        // 未知元素：尝试递归其 Elements 子容器，否则忽略
        if let Some(container) = n.children().find(|c| c.is_element() && tag(*c) == "elements") {
            for c in container.children().filter(|c| c.is_element()) {
                self.element(c, ox, oy, out, answers);
            }
        }
    }

    fn text_runs(&mut self, n: roxmltree::Node) -> Vec<Run> {
        let mut runs = vec![];
        // 逐 run：<Run><Text/><FontSize/><Foreground/><Bold/></Run> 及其别名
        let run_nodes: Vec<_> = descendants(n).into_iter()
            .filter(|d| matches!(tag(*d).as_str(), "run" | "textrun" | "span"))
            .collect();
        for r in &run_nodes {
            let text = child_text(*r, &["text", "content"]).unwrap_or_default();
            let text = clean_text(&text);
            if text.is_empty() { continue; }
            let size = child_text(*r, &["fontsize", "size"])
                .and_then(|s| s.parse::<f32>().ok()).unwrap_or(28.0) * self.sy;
            let color = child_text(*r, &["foreground", "color", "fontcolor", "fill"])
                .and_then(|s| parse_color(&s)).unwrap_or([35, 40, 48, 255]);
            let bold = child_text(*r, &["bold", "fontweight", "weight"])
                .map(|s| { let s = s.to_ascii_lowercase(); s == "true" || s == "bold" || s.parse::<i32>().map(|v| v >= 600).unwrap_or(false) })
                .unwrap_or(false);
            runs.push(Run { text, size: size.max(8.0), color, bold });
        }
        if runs.is_empty() {
            // 无 run 结构：整段文本 + 元素级样式
            if let Some(text) = child_text(n, &["text", "content"]) {
                let text = clean_text(&text);
                if !text.trim().is_empty() {
                    let size = child_text(n, &["fontsize", "size"])
                        .and_then(|s| s.parse::<f32>().ok()).unwrap_or(28.0) * self.sy;
                    let color = child_text(n, &["foreground", "color", "fontcolor"])
                        .and_then(|s| parse_color(&s)).unwrap_or([35, 40, 48, 255]);
                    runs.push(Run { text, size: size.max(8.0), color, bold: false });
                }
            }
        }
        runs
    }
}

pub fn parse_enbx(bytes: &[u8]) -> Result<Imported, String> {
    let files = read_zip(bytes)?;
    let find = |suffix: &str| -> Option<&Vec<u8>> {
        files.iter().find(|(k, _)| k.eq_ignore_ascii_case(suffix)
            || k.to_ascii_lowercase().ends_with(&format!("/{}", suffix.to_ascii_lowercase())))
            .map(|(_, v)| v)
    };
    let board_xml = find("Board.xml").ok_or("课件包里没有 Board.xml，不是希沃课件格式")?;
    let board_doc = xml(board_xml, "Board.xml")?;
    let root = board_doc.root_element();
    let slide_w = descendants(root).iter()
        .find(|d| tag(**d) == "slidewidth")
        .and_then(|d| d.text()).and_then(|t| t.trim().parse::<f32>().ok())
        .filter(|v| *v > 0.0).unwrap_or(1280.0);
    let slide_h = descendants(root).iter()
        .find(|d| tag(**d) == "slideheight")
        .and_then(|d| d.text()).and_then(|t| t.trim().parse::<f32>().ok())
        .filter(|v| *v > 0.0).unwrap_or(720.0);
    // 页序：<Slides><Item>Id</Item>
    let mut order: Vec<String> = vec![];
    for d in descendants(root) {
        if tag(d) == "slides" {
            for item in d.children().filter(|c| c.is_element()) {
                if let Some(t) = item.text() {
                    let t = t.trim();
                    if !t.is_empty() { order.push(t.to_string()); }
                } else if let Some(id) = child_text(item, &["id"]) {
                    order.push(id);
                }
            }
        }
    }

    // 收集每页 Slide XML，按 <Id> 建映射（不信文件名序号）
    let mut slides: HashMap<String, Vec<u8>> = HashMap::new();
    let mut unnamed: Vec<(String, Vec<u8>)> = vec![];
    for (name, data) in &files {
        let lower = name.to_ascii_lowercase();
        if lower.contains("slides/") && lower.ends_with(".xml") {
            let doc = xml(data, name)?;
            let id = descendants(doc.root_element()).iter()
                .find(|d| tag(**d) == "id")
                .and_then(|d| d.text()).map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());
            match id {
                Some(id) => { slides.insert(id, data.clone()); }
                None => unnamed.push((name.clone(), data.clone())),
            }
        }
    }
    if slides.is_empty() && unnamed.is_empty() {
        return Err("课件包里没有 Slides 页面".into());
    }
    if order.is_empty() {
        // Board 没给顺序时按 Id 排序兜底
        order = slides.keys().cloned().collect();
        order.sort();
    }
    unnamed.sort_by(|a, b| a.0.cmp(&b.0));

    let title = find("Document.xml").and_then(|d| {
        let doc = xml(d, "Document.xml").ok()?;
        descendants(doc.root_element()).iter()
            .find(|n| tag(**n) == "title")
            .and_then(|n| n.text()).map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    });

    let mut ctx = Ctx {
        resources: &files,
        sx: PAGE_W / slide_w,
        sy: PAGE_H / slide_h,
        warnings: vec![],
    };
    let mut pages = vec![];
    let mut unnamed_iter = unnamed.into_iter();
    for id in &order {
        let data = match slides.get(id) {
            Some(d) => d.clone(),
            None => match unnamed_iter.next() {
                Some((_, d)) => d,
                None => {
                    ctx.warnings.push(format!("第 {} 页（Id {id}）文件缺失，已跳过", pages.len() + 1));
                    continue;
                }
            },
        };
        let doc = xml(&data, "Slide")?;
        let sroot = doc.root_element();
        let mut page = Page::default();
        if let Some(bg) = child_text(sroot, &["background", "backgroundcolor"])
            .and_then(|s| parse_color(&s)) {
            if bg[3] > 0 { page.bg = Bg::Custom(bg); }
        }
        let container = sroot.children().find(|c| c.is_element() && tag(*c) == "elements");
        match container {
            Some(c) => {
                for el in c.children().filter(|e| e.is_element()) {
                    ctx.element(el, 0.0, 0.0, &mut page.objects, &mut page.answer_objects);
                }
            }
            None => {
                for el in sroot.children().filter(|e| e.is_element()
                    && !matches!(tag(*e).as_str(), "id" | "background" | "backgroundcolor")) {
                    ctx.element(el, 0.0, 0.0, &mut page.objects, &mut page.answer_objects);
                }
            }
        }
        pages.push(page);
    }
    if pages.is_empty() {
        return Err("课件里没有可解析的页面".into());
    }
    Ok(Imported { board: Board { pages }, title, warnings: ctx.warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_test_enbx() {
        let bytes = include_bytes!("../examples/test.enbx");
        let imp = parse_enbx(bytes).expect("parse test.enbx");
        assert_eq!(imp.title.as_deref(), Some("认识三角形"));
        assert_eq!(imp.board.pages.len(), 3);
        // 页序按 Board Id（slide-a 在 Slide_2.xml），不是文件名
        let p0 = &imp.board.pages[0];
        let texts: Vec<String> = p0.objects.iter().filter_map(|o| match o {
            Obj::RichText { runs, .. } => Some(runs.iter().map(|r| r.text.clone()).collect::<String>()),
            _ => None,
        }).collect();
        assert!(texts.iter().any(|t| t.contains("认识三角形")), "page1 texts: {texts:?}");
        assert!(texts.iter().any(|t| t.contains("180°") && !t.contains("rnt")), "rnt cleaned: {texts:?}");
        // 多 run 颜色/粗细
        let title = p0.objects.iter().find_map(|o| match o {
            Obj::RichText { runs, .. } if runs.iter().any(|r| r.text.contains("认识三角形")) => Some(runs.clone()),
            _ => None,
        }).unwrap();
        assert_eq!(title.len(), 2);
        assert!(title[0].bold && title[0].color == [255, 255, 255, 255]);
        // DisplayRegion 高宽顺序：图片 region 90,300,240,480 → w=480,h=240
        let img = p0.objects.iter().find_map(|o| match o {
            Obj::Image { a, b, .. } => Some((*a, *b)), _ => None,
        }).expect("image object");
        assert_eq!(img, ([90.0, 300.0], [570.0, 540.0]));
        // Group 子元素相对坐标：椭圆 680+10, 300+10
        let ellipse = p0.objects.iter().find_map(|o| match o {
            Obj::Shape { kind, a, .. } if kind == "ellipse" => Some(*a), _ => None,
        }).expect("group ellipse");
        assert_eq!(ellipse, [690.0, 310.0]);
        // 视频占位 + 答案层
        assert!(p0.objects.iter().any(|o| matches!(o, Obj::Media { label, .. } if label == "视频")));
        assert_eq!(p0.answer_objects.len(), 1);
        // 第2页是练习页
        let p1_texts: Vec<String> = imp.board.pages[1].objects.iter().filter_map(|o| match o {
            Obj::RichText { runs, .. } => Some(runs.iter().map(|r| r.text.clone()).collect::<String>()),
            _ => None,
        }).collect();
        assert!(p1_texts.iter().any(|t| t.contains("课堂练习")), "{p1_texts:?}");
    }

    #[test]
    fn rejects_garbage_and_traversal() {
        assert!(parse_enbx(b"not a zip").is_err());
        // 路径穿越包
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            use std::io::Write;
            zw.start_file("../evil.xml", zip::write::SimpleFileOptions::default()).unwrap();
            zw.write_all(b"x").unwrap();
            zw.finish().unwrap();
        }
        assert!(parse_enbx(&buf.into_inner()).is_err());
    }
}
