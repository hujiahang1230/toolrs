//! 截图编辑器的数据层：纯像素变换、标注合成、撤销与会话历史。
//!
//! `Shot` 使用顶向下、每像素 BGRA 的缓冲区。标注始终保存为原始图片像素坐标，
//! UI 缩放只影响绘制，不影响编辑或导出结果。

use crate::platform::windows::ffi;
use crate::tools::shot::{self, Shot};
use crate::util::{last_error, wide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl EditRect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left: left.min(right),
            top: top.min(bottom),
            right: left.max(right),
            bottom: top.max(bottom),
        }
    }

    pub fn from_size(w: i32, h: i32) -> Self {
        Self::new(0, 0, w.max(0), h.max(0))
    }

    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_empty(self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    pub fn contains(self, p: Point) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    pub fn intersect(self, other: &Self) -> Option<Self> {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = self.right.min(other.right);
        let bottom = self.bottom.min(other.bottom);
        // 先判断原始边界，再构造矩形；不能用 new normalize 掉 disjoint 区域。
        if right <= left || bottom <= top {
            None
        } else {
            Some(Self {
                left,
                top,
                right,
                bottom,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotTool {
    Select,
    Crop,
    Rectangle,
    Arrow,
    Text,
    Brush,
    Line,
    Ellipse,
}

#[derive(Clone, Debug)]
pub enum ShotAnnotation {
    Rectangle {
        rect: EditRect,
        color: [u8; 3],
        thickness: i32,
    },
    Arrow {
        from: Point,
        to: Point,
        color: [u8; 3],
        thickness: i32,
    },
    Text {
        at: Point,
        text: String,
        color: [u8; 3],
    },
    Brush {
        points: Vec<Point>,
        color: [u8; 3],
        thickness: i32,
    },
    Line {
        from: Point,
        to: Point,
        color: [u8; 3],
        thickness: i32,
    },
    Ellipse {
        rect: EditRect,
        color: [u8; 3],
        thickness: i32,
    },
}

impl ShotAnnotation {
    pub fn color(&self) -> [u8; 3] {
        match self {
            Self::Rectangle { color, .. }
            | Self::Arrow { color, .. }
            | Self::Text { color, .. }
            | Self::Brush { color, .. }
            | Self::Line { color, .. }
            | Self::Ellipse { color, .. } => *color,
        }
    }
}

#[derive(Clone)]
struct EditorSnapshot {
    shot: Shot,
    annotations: Vec<ShotAnnotation>,
}

#[derive(Clone)]
pub struct ShotHistoryEntry {
    pub label: String,
    pub shot: Shot,
}

/// 页面级编辑器状态。历史记录仅保存当前进程，最多保留 6 次捕获；
/// 撤销栈最多保留 16 步，避免大屏截图无限占用内存。
pub struct EditorState {
    undo: Vec<EditorSnapshot>,
    pub annotations: Vec<ShotAnnotation>,
    pub tool: ShotTool,
    /// 0 表示按可用区域自适应；否则为实际缩放倍数。
    pub zoom: f32,
    pub drag_start: Option<Point>,
    pub drag_current: Option<Point>,
    pub brush_points: Vec<Point>,
    pub crop: Option<EditRect>,
    pub text_input: String,
    pub text_position: Option<Point>,
    pub color: [u8; 3],
    pub thickness: i32,
    pub history: Vec<ShotHistoryEntry>,
    pub history_open: bool,
    pub last_saved_path: Option<String>,
}

impl EditorState {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            annotations: Vec::new(),
            tool: ShotTool::Select,
            zoom: 0.0,
            drag_start: None,
            drag_current: None,
            brush_points: Vec::new(),
            crop: None,
            text_input: String::new(),
            text_position: None,
            color: [255, 59, 48],
            thickness: 4,
            history: Vec::new(),
            history_open: false,
            last_saved_path: None,
        }
    }

    /// 新捕获后重置编辑状态，并把原图加入会话历史。
    pub fn record_capture(&mut self, shot: &Shot) {
        self.reset_editing();
        self.last_saved_path = None;
        let label = shot
            .title
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| format!("{} × {}", shot.w, shot.h));
        self.history.push(ShotHistoryEntry {
            label,
            shot: shot.clone(),
        });
        if self.history.len() > 6 {
            let extra = self.history.len() - 6;
            self.history.drain(..extra);
        }
    }

    /// 恢复历史图片时保留历史列表，但清空当前图片的编辑状态。
    pub fn restore_history(&mut self, index: usize) -> Option<Shot> {
        let shot = self.history.get(index).map(|entry| entry.shot.clone())?;
        self.reset_editing();
        Some(shot)
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.history_open = false;
    }

    pub fn reset_editing(&mut self) {
        self.undo.clear();
        self.annotations.clear();
        self.tool = ShotTool::Select;
        self.zoom = 0.0;
        self.clear_transient();
        self.text_input.clear();
    }

    pub fn set_tool(&mut self, tool: ShotTool) {
        self.tool = tool;
        self.clear_transient();
    }

    fn clear_transient(&mut self) {
        self.drag_start = None;
        self.drag_current = None;
        self.brush_points.clear();
        self.crop = None;
        self.text_position = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn push_undo(&mut self, shot: &Shot) {
        self.undo.push(EditorSnapshot {
            shot: shot.clone(),
            annotations: self.annotations.clone(),
        });
        if self.undo.len() > 16 {
            let extra = self.undo.len() - 16;
            self.undo.drain(..extra);
        }
    }

    pub fn add_annotation(&mut self, shot: &Shot, annotation: ShotAnnotation) {
        self.push_undo(shot);
        self.annotations.push(annotation);
        self.clear_transient();
    }

    pub fn clear_annotations(&mut self, shot: &Shot) {
        if self.annotations.is_empty() {
            return;
        }
        self.push_undo(shot);
        self.annotations.clear();
        self.clear_transient();
    }

    /// 撤销同时恢复像素和标注，避免只恢复一半编辑状态。
    pub fn undo(&mut self, shot: &mut Shot) -> bool {
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        *shot = snapshot.shot;
        self.annotations = snapshot.annotations;
        self.clear_transient();
        true
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

fn buffer_len(shot: &Shot) -> Result<usize, String> {
    if shot.w <= 0 || shot.h <= 0 {
        return Err("图片尺寸无效".into());
    }
    let len = (shot.w as usize)
        .checked_mul(shot.h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "图片尺寸过大".to_string())?;
    if shot.bgra.len() != len {
        return Err(format!(
            "图片缓冲区长度不符：期望 {len} 字节，实际 {} 字节",
            shot.bgra.len()
        ));
    }
    Ok(len)
}

/// 判断线段或点是否可能影响裁剪区域。包围盒判断保守保留相交线段，
/// 后续光栅化仍会按像素裁剪，避免把越界点之间的笔迹错误连接。
fn segment_intersects_bounds(from: Point, to: Point, bounds: EditRect, thickness: i32) -> bool {
    let padding = ((thickness.max(1) - 1) / 2).max(0) as i64;
    let min_x = from.x.min(to.x) as i64 - padding;
    let max_x = from.x.max(to.x) as i64 + padding;
    let min_y = from.y.min(to.y) as i64 - padding;
    let max_y = from.y.max(to.y) as i64 + padding;
    let left = bounds.left as i64;
    let right = bounds.right as i64;
    let top = bounds.top as i64;
    let bottom = bounds.bottom as i64;
    !(max_x < left || min_x >= right || max_y < top || min_y >= bottom)
}

/// 矩形/椭圆先做保守的带线宽包围盒判断；实际 outline 是否相交由光栅化决定。
fn rect_intersects_bounds(rect: EditRect, bounds: EditRect, thickness: i32) -> bool {
    let padding = ((thickness.max(1) - 1) / 2).max(0) as i64;
    let min_x = rect.left as i64 - padding;
    let max_x = rect.right as i64 - 1 + padding;
    let min_y = rect.top as i64 - padding;
    let max_y = rect.bottom as i64 - 1 + padding;
    let left = bounds.left as i64;
    let right = bounds.right as i64;
    let top = bounds.top as i64;
    let bottom = bounds.bottom as i64;
    !(max_x < left || min_x >= right || max_y < top || min_y >= bottom)
}

/// 裁剪图片，并把标注平移到新坐标系；超出裁剪范围的标注会被裁掉。
pub fn crop_with_annotations(
    shot: &Shot,
    annotations: &[ShotAnnotation],
    requested: EditRect,
) -> Result<(Shot, Vec<ShotAnnotation>), String> {
    buffer_len(shot)?;
    let bounds = EditRect::from_size(shot.w, shot.h);
    let rect = requested
        .intersect(&bounds)
        .ok_or_else(|| "裁剪区域不在图片范围内".to_string())?;
    let w = rect.width();
    let h = rect.height();
    let len = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "裁剪尺寸过大".to_string())?;
    let mut bgra = Vec::with_capacity(len);
    for y in rect.top..rect.bottom {
        let start = ((y as usize) * shot.w as usize + rect.left as usize) * 4;
        let end = start + w as usize * 4;
        bgra.extend_from_slice(&shot.bgra[start..end]);
    }
    let cropped = Shot {
        w,
        h,
        bgra,
        title: shot.title.clone(),
    };
    let new_bounds = EditRect::from_size(w, h);
    let mut mapped = Vec::new();
    for annotation in annotations {
        match annotation {
            ShotAnnotation::Rectangle {
                rect: r,
                color,
                thickness,
            } => {
                let moved = EditRect::new(
                    r.left - rect.left,
                    r.top - rect.top,
                    r.right - rect.left,
                    r.bottom - rect.top,
                );
                if rect_intersects_bounds(moved, new_bounds, *thickness) {
                    mapped.push(ShotAnnotation::Rectangle {
                        rect: moved,
                        color: *color,
                        thickness: *thickness,
                    });
                }
            }
            ShotAnnotation::Arrow {
                from,
                to,
                color,
                thickness,
            } => {
                let from = Point::new(from.x - rect.left, from.y - rect.top);
                let to = Point::new(to.x - rect.left, to.y - rect.top);
                let line_bounds = EditRect::new(from.x, from.y, to.x, to.y);
                // 横线/竖线的包围盒可能只有 0 宽或高，expanded 后仍可正确相交。
                let line_bounds = EditRect::new(
                    line_bounds.left,
                    line_bounds.top,
                    line_bounds.right + 1,
                    line_bounds.bottom + 1,
                );
                if line_bounds.intersect(&new_bounds).is_some() {
                    mapped.push(ShotAnnotation::Arrow {
                        from,
                        to,
                        color: *color,
                        thickness: *thickness,
                    });
                }
            }
            ShotAnnotation::Text { at, text, color } => {
                let at = Point::new(at.x - rect.left, at.y - rect.top);
                if new_bounds.contains(at) {
                    mapped.push(ShotAnnotation::Text {
                        at,
                        text: text.clone(),
                        color: *color,
                    });
                }
            }
            ShotAnnotation::Brush {
                points,
                color,
                thickness,
            } => {
                let points = points
                    .iter()
                    .map(|p| Point::new(p.x - rect.left, p.y - rect.top))
                    .collect::<Vec<_>>();
                let intersects = match points.as_slice() {
                    [] => false,
                    [point] => segment_intersects_bounds(*point, *point, new_bounds, *thickness),
                    _ => points.windows(2).any(|segment| {
                        segment_intersects_bounds(segment[0], segment[1], new_bounds, *thickness)
                    }),
                };
                if intersects {
                    mapped.push(ShotAnnotation::Brush {
                        points,
                        color: *color,
                        thickness: *thickness,
                    });
                }
            }
            ShotAnnotation::Line {
                from,
                to,
                color,
                thickness,
            } => {
                let from = Point::new(from.x - rect.left, from.y - rect.top);
                let to = Point::new(to.x - rect.left, to.y - rect.top);
                if segment_intersects_bounds(from, to, new_bounds, *thickness) {
                    mapped.push(ShotAnnotation::Line {
                        from,
                        to,
                        color: *color,
                        thickness: *thickness,
                    });
                }
            }
            ShotAnnotation::Ellipse {
                rect: r,
                color,
                thickness,
            } => {
                let moved = EditRect::new(
                    r.left - rect.left,
                    r.top - rect.top,
                    r.right - rect.left,
                    r.bottom - rect.top,
                );
                if rect_intersects_bounds(moved, new_bounds, *thickness) {
                    mapped.push(ShotAnnotation::Ellipse {
                        rect: moved,
                        color: *color,
                        thickness: *thickness,
                    });
                }
            }
        }
    }
    Ok((cropped, mapped))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotTransform {
    RotateClockwise,
    RotateCounterclockwise,
    FlipHorizontal,
    FlipVertical,
}

fn map_point(p: Point, w: i32, h: i32, transform: ShotTransform) -> Point {
    match transform {
        ShotTransform::RotateClockwise => Point::new(h - 1 - p.y, p.x),
        ShotTransform::RotateCounterclockwise => Point::new(p.y, w - 1 - p.x),
        ShotTransform::FlipHorizontal => Point::new(w - 1 - p.x, p.y),
        ShotTransform::FlipVertical => Point::new(p.x, h - 1 - p.y),
    }
}

fn map_annotation(
    annotation: &ShotAnnotation,
    w: i32,
    h: i32,
    transform: ShotTransform,
) -> ShotAnnotation {
    match annotation {
        ShotAnnotation::Rectangle {
            rect,
            color,
            thickness,
        } => {
            let a = map_point(Point::new(rect.left, rect.top), w, h, transform);
            let b = map_point(Point::new(rect.right - 1, rect.bottom - 1), w, h, transform);
            let mapped = EditRect::new(a.x, a.y, b.x, b.y);
            //(rect.right, rect.bottom) 是 exclusive 边界，变换后仍需加一。
            ShotAnnotation::Rectangle {
                rect: EditRect::new(mapped.left, mapped.top, mapped.right + 1, mapped.bottom + 1),
                color: *color,
                thickness: *thickness,
            }
        }
        ShotAnnotation::Arrow {
            from,
            to,
            color,
            thickness,
        } => ShotAnnotation::Arrow {
            from: map_point(*from, w, h, transform),
            to: map_point(*to, w, h, transform),
            color: *color,
            thickness: *thickness,
        },
        ShotAnnotation::Text { at, text, color } => ShotAnnotation::Text {
            at: map_point(*at, w, h, transform),
            text: text.clone(),
            color: *color,
        },
        ShotAnnotation::Brush {
            points,
            color,
            thickness,
        } => ShotAnnotation::Brush {
            points: points
                .iter()
                .map(|p| map_point(*p, w, h, transform))
                .collect(),
            color: *color,
            thickness: *thickness,
        },
        ShotAnnotation::Line {
            from,
            to,
            color,
            thickness,
        } => ShotAnnotation::Line {
            from: map_point(*from, w, h, transform),
            to: map_point(*to, w, h, transform),
            color: *color,
            thickness: *thickness,
        },
        ShotAnnotation::Ellipse {
            rect,
            color,
            thickness,
        } => {
            let a = map_point(Point::new(rect.left, rect.top), w, h, transform);
            let b = map_point(Point::new(rect.right - 1, rect.bottom - 1), w, h, transform);
            let mapped = EditRect::new(a.x, a.y, b.x, b.y);
            ShotAnnotation::Ellipse {
                rect: EditRect::new(mapped.left, mapped.top, mapped.right + 1, mapped.bottom + 1),
                color: *color,
                thickness: *thickness,
            }
        }
    }
}

/// 旋转 90° 或翻转，并同步变换所有标注坐标。
pub fn transform_with_annotations(
    shot: &Shot,
    annotations: &[ShotAnnotation],
    transform: ShotTransform,
) -> Result<(Shot, Vec<ShotAnnotation>), String> {
    buffer_len(shot)?;
    let (w, h) = match transform {
        ShotTransform::RotateClockwise | ShotTransform::RotateCounterclockwise => (shot.h, shot.w),
        ShotTransform::FlipHorizontal | ShotTransform::FlipVertical => (shot.w, shot.h),
    };
    let len = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "变换后尺寸过大".to_string())?;
    let mut bgra = vec![0u8; len];
    for y in 0..shot.h {
        for x in 0..shot.w {
            let source = ((y as usize) * shot.w as usize + x as usize) * 4;
            let mapped = map_point(Point::new(x, y), shot.w, shot.h, transform);
            let target = ((mapped.y as usize) * w as usize + mapped.x as usize) * 4;
            bgra[target..target + 4].copy_from_slice(&shot.bgra[source..source + 4]);
        }
    }
    let mapped_annotations = annotations
        .iter()
        .map(|a| map_annotation(a, shot.w, shot.h, transform))
        .collect::<Vec<_>>();
    Ok((
        Shot {
            w,
            h,
            bgra,
            title: shot.title.clone(),
        },
        mapped_annotations,
    ))
}

fn put_pixel(shot: &mut Shot, x: i32, y: i32, color: [u8; 3]) {
    if x < 0 || y < 0 || x >= shot.w || y >= shot.h {
        return;
    }
    let offset = ((y as usize) * shot.w as usize + x as usize) * 4;
    shot.bgra[offset] = color[2];
    shot.bgra[offset + 1] = color[1];
    shot.bgra[offset + 2] = color[0];
    shot.bgra[offset + 3] = 255;
}

fn draw_line(shot: &mut Shot, from: Point, to: Point, color: [u8; 3], thickness: i32) {
    let mut x0 = from.x as i64;
    let mut y0 = from.y as i64;
    let x1 = to.x as i64;
    let y1 = to.y as i64;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let radius = (thickness.max(1) - 1) / 2;
    loop {
        for oy in -radius..=radius {
            for ox in -radius..=radius {
                put_pixel(
                    shot,
                    (x0 + ox as i64) as i32,
                    (y0 + oy as i64) as i32,
                    color,
                );
            }
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_rectangle(shot: &mut Shot, rect: EditRect, color: [u8; 3], thickness: i32) {
    let bounds = EditRect::from_size(shot.w, shot.h);
    if !rect_intersects_bounds(rect, bounds, thickness) {
        return;
    }
    // 保留原始矩形几何，由 draw_line/put_pixel 裁剪像素，避免在裁剪边上
    // 不应存在的额外边框。
    let tl = Point::new(rect.left, rect.top);
    let tr = Point::new(rect.right.saturating_sub(1), rect.top);
    let bl = Point::new(rect.left, rect.bottom.saturating_sub(1));
    let br = Point::new(rect.right.saturating_sub(1), rect.bottom.saturating_sub(1));
    draw_line(shot, tl, tr, color, thickness);
    draw_line(shot, tr, br, color, thickness);
    draw_line(shot, br, bl, color, thickness);
    draw_line(shot, bl, tl, color, thickness);
}

fn draw_arrow(shot: &mut Shot, from: Point, to: Point, color: [u8; 3], thickness: i32) {
    draw_line(shot, from, to, color, thickness);
    let dx = (to.x - from.x) as f64;
    let dy = (to.y - from.y) as f64;
    let length = dx.hypot(dy);
    if length < 1.0 {
        return;
    }
    let angle = dy.atan2(dx);
    let head = (length * 0.25).clamp(6.0, 30.0).min(length * 0.5);
    for offset in [-0.45, 0.45] {
        let a = angle + offset;
        let tip = Point::new(
            (to.x as f64 - head * a.cos()).round() as i32,
            (to.y as f64 - head * a.sin()).round() as i32,
        );
        draw_line(shot, to, tip, color, thickness);
    }
}

fn draw_brush(shot: &mut Shot, points: &[Point], color: [u8; 3], thickness: i32) {
    let Some(first) = points.first() else {
        return;
    };
    if points.len() == 1 {
        draw_line(shot, *first, *first, color, thickness);
        return;
    }
    for segment in points.windows(2) {
        draw_line(shot, segment[0], segment[1], color, thickness);
    }
}

fn draw_ellipse(shot: &mut Shot, rect: EditRect, color: [u8; 3], thickness: i32) {
    let bounds = EditRect::from_size(shot.w, shot.h);
    if !rect_intersects_bounds(rect, bounds, thickness) {
        return;
    }
    if rect.width() < 1 || rect.height() < 1 {
        return;
    }
    // 与矩形一样保留原始椭圆中心和半径；只裁剪最终像素，避免越界后
    // 把椭圆压缩成一个不同的形状。
    let left = rect.left as f64;
    let right = rect.right.saturating_sub(1) as f64;
    let top = rect.top as f64;
    let bottom = rect.bottom.saturating_sub(1) as f64;
    let cx = (left + right) * 0.5;
    let cy = (top + bottom) * 0.5;
    let rx = ((right - left) * 0.5).max(0.5);
    let ry = ((bottom - top) * 0.5).max(0.5);
    let steps = 128usize;
    let mut previous: Option<Point> = None;
    for i in 0..=steps {
        let angle = i as f64 / steps as f64 * std::f64::consts::TAU;
        let point = Point::new(
            (cx + rx * angle.cos()).round() as i32,
            (cy + ry * angle.sin()).round() as i32,
        );
        if let Some(previous) = previous {
            draw_line(shot, previous, point, color, thickness);
        }
        previous = Some(point);
    }
}

fn gdi_color(color: [u8; 3]) -> u32 {
    color[0] as u32 | ((color[1] as u32) << 8) | ((color[2] as u32) << 16)
}

/// 使用系统字体渲染文字到 DIB，保证 PNG/BMP/剪贴板中的文字与预览一致。
fn draw_text(shot: &mut Shot, at: Point, text: &str, color: [u8; 3]) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    let len = buffer_len(shot)?;
    unsafe {
        let screen_dc = ffi::GetDC(0);
        if screen_dc == 0 {
            return Err(format!("获取屏幕 DC 失败：{}", last_error()));
        }
        let info = shot::dib_info(shot.w, shot.h);
        let mut bits: *mut std::os::raw::c_void = std::ptr::null_mut();
        let dib = ffi::CreateDIBSection(screen_dc, &info, ffi::DIB_RGB_COLORS, &mut bits, 0, 0);
        if dib == 0 || bits.is_null() {
            ffi::ReleaseDC(0, screen_dc);
            return Err(format!("创建文字渲染位图失败：{}", last_error()));
        }
        let mem_dc = ffi::CreateCompatibleDC(screen_dc);
        if mem_dc == 0 {
            ffi::DeleteObject(dib);
            ffi::ReleaseDC(0, screen_dc);
            return Err(format!("创建文字渲染 DC 失败：{}", last_error()));
        }
        let old_obj = ffi::SelectObject(mem_dc, dib);
        std::ptr::copy_nonoverlapping(shot.bgra.as_ptr(), bits as *mut u8, len);
        ffi::SetBkMode(mem_dc, ffi::TRANSPARENT);
        let old_font = ffi::SelectObject(mem_dc, ffi::GetStockObject(ffi::DEFAULT_GUI_FONT));
        let text_w = wide(text);
        let count = text_w.len().saturating_sub(1) as i32;
        // 深色阴影提升文字在复杂截图上的可读性。
        ffi::SetTextColor(mem_dc, gdi_color([0, 0, 0]));
        let shadow_ok = ffi::TextOutW(mem_dc, at.x + 1, at.y + 1, text_w.as_ptr(), count);
        ffi::SetTextColor(mem_dc, gdi_color(color));
        let text_ok = ffi::TextOutW(mem_dc, at.x, at.y, text_w.as_ptr(), count);
        ffi::SelectObject(mem_dc, old_font);
        std::ptr::copy_nonoverlapping(bits as *const u8, shot.bgra.as_mut_ptr(), len);
        ffi::SelectObject(mem_dc, old_obj);
        ffi::DeleteObject(dib);
        ffi::DeleteDC(mem_dc);
        ffi::ReleaseDC(0, screen_dc);
        if shadow_ok == 0 || text_ok == 0 {
            return Err("文字渲染失败".into());
        }
    }
    for pixel in shot.bgra.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(())
}

/// 将所有待处理标注合成到图片；保存和复制都必须经过这里。
pub fn flatten(shot: &Shot, annotations: &[ShotAnnotation]) -> Result<Shot, String> {
    buffer_len(shot)?;
    let mut out = shot.clone();
    for annotation in annotations {
        match annotation {
            ShotAnnotation::Rectangle {
                rect,
                color,
                thickness,
            } => draw_rectangle(&mut out, *rect, *color, *thickness),
            ShotAnnotation::Arrow {
                from,
                to,
                color,
                thickness,
            } => draw_arrow(&mut out, *from, *to, *color, *thickness),
            ShotAnnotation::Text { at, text, color } => draw_text(&mut out, *at, text, *color)?,
            ShotAnnotation::Brush {
                points,
                color,
                thickness,
            } => draw_brush(&mut out, points, *color, *thickness),
            ShotAnnotation::Line {
                from,
                to,
                color,
                thickness,
            } => draw_line(&mut out, *from, *to, *color, *thickness),
            ShotAnnotation::Ellipse {
                rect,
                color,
                thickness,
            } => draw_ellipse(&mut out, *rect, *color, *thickness),
        }
    }
    for pixel in out.bgra.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Shot {
        let mut bgra = Vec::new();
        for y in 0..2 {
            for x in 0..3 {
                bgra.extend_from_slice(&[x as u8, y as u8, 10, 255]);
            }
        }
        Shot {
            w: 3,
            h: 2,
            bgra,
            title: None,
        }
    }

    #[test]
    fn crop_copies_pixels_and_moves_annotations() {
        let shot = sample();
        let annotations = vec![ShotAnnotation::Text {
            at: Point::new(2, 1),
            text: "A".into(),
            color: [255, 0, 0],
        }];
        let (cropped, mapped) =
            crop_with_annotations(&shot, &annotations, EditRect::new(1, 0, 3, 2)).unwrap();
        assert_eq!((cropped.w, cropped.h), (2, 2));
        assert_eq!(&cropped.bgra[0..4], &[1u8, 0, 10, 255][..]);
        assert!(matches!(
            mapped.as_slice(),
            [ShotAnnotation::Text { at, .. }] if *at == Point::new(1, 1)
        ));
    }

    #[test]
    fn rotate_clockwise_maps_pixels_and_points() {
        let shot = sample();
        let annotations = vec![ShotAnnotation::Arrow {
            from: Point::new(0, 0),
            to: Point::new(2, 1),
            color: [255, 0, 0],
            thickness: 2,
        }];
        let (rotated, mapped) =
            transform_with_annotations(&shot, &annotations, ShotTransform::RotateClockwise)
                .unwrap();
        assert_eq!((rotated.w, rotated.h), (2, 3));
        assert_eq!(&rotated.bgra[0..4], &[0u8, 1, 10, 255][..]);
        assert!(matches!(
            mapped.as_slice(),
            [ShotAnnotation::Arrow { from, to, .. }]
                if *from == Point::new(1, 0) && *to == Point::new(0, 2)
        ));
    }

    #[test]
    fn flips_have_expected_dimensions_and_pixels() {
        let shot = sample();
        let (horizontal, _) =
            transform_with_annotations(&shot, &[], ShotTransform::FlipHorizontal).unwrap();
        assert_eq!(&horizontal.bgra[0..4], &[2u8, 0, 10, 255][..]);
        let (vertical, _) =
            transform_with_annotations(&shot, &[], ShotTransform::FlipVertical).unwrap();
        assert_eq!(&vertical.bgra[0..4], &[0u8, 1, 10, 255][..]);
    }

    #[test]
    fn rectangle_and_arrow_are_rasterized() {
        let shot = sample();
        let annotations = vec![
            ShotAnnotation::Rectangle {
                rect: EditRect::new(0, 0, 3, 2),
                color: [255, 0, 0],
                thickness: 1,
            },
            ShotAnnotation::Arrow {
                from: Point::new(0, 0),
                to: Point::new(2, 1),
                color: [0, 255, 0],
                thickness: 1,
            },
        ];
        let flattened = flatten(&shot, &annotations).unwrap();
        assert!(flattened
            .bgra
            .chunks_exact(4)
            .any(|p| p[0] == 0 && p[1] == 0 && p[2] == 255));
        assert!(flattened.bgra.chunks_exact(4).any(|p| p[1] == 255));
    }

    #[test]
    fn brush_line_and_ellipse_are_rasterized_and_transformed() {
        let shot = sample();
        let annotations = vec![
            ShotAnnotation::Brush {
                points: vec![Point::new(0, 0), Point::new(2, 1)],
                color: [255, 0, 0],
                thickness: 1,
            },
            ShotAnnotation::Line {
                from: Point::new(0, 1),
                to: Point::new(2, 0),
                color: [0, 255, 0],
                thickness: 1,
            },
            ShotAnnotation::Ellipse {
                rect: EditRect::from_size(shot.w, shot.h),
                color: [0, 0, 255],
                thickness: 1,
            },
        ];
        let flattened = flatten(&shot, &annotations).unwrap();
        assert!(flattened
            .bgra
            .chunks_exact(4)
            .any(|p| p[0] == 255 && p[1] == 0 && p[2] == 0));
        let (_, mapped) =
            transform_with_annotations(&shot, &annotations, ShotTransform::RotateClockwise)
                .unwrap();
        assert_eq!(mapped.len(), 3);
    }

    #[test]
    fn undo_restores_pixels_and_annotations() {
        let shot = sample();
        let mut editor = EditorState::new();
        for text in ["first", "second"] {
            editor.add_annotation(
                &shot,
                ShotAnnotation::Text {
                    at: Point::new(0, 0),
                    text: text.into(),
                    color: [255, 0, 0],
                },
            );
        }
        assert_eq!(editor.annotations.len(), 2);
        let mut current = shot.clone();
        assert!(editor.undo(&mut current));
        assert_eq!(editor.annotations.len(), 1);
        assert!(editor.undo(&mut current));
        assert_eq!(editor.annotations.len(), 0);
        assert_eq!((current.w, current.h), (3, 2));
        assert!(!editor.can_undo());
    }

    #[test]
    fn disjoint_and_horizontal_annotations_are_handled() {
        let shot = sample();
        let bounds = EditRect::from_size(shot.w, shot.h);
        assert!(EditRect::new(8, 8, 9, 9).intersect(&bounds).is_none());
        let annotations = vec![ShotAnnotation::Arrow {
            from: Point::new(0, 1),
            to: Point::new(2, 1),
            color: [255, 0, 0],
            thickness: 1,
        }];
        let (_, mapped) =
            crop_with_annotations(&shot, &annotations, EditRect::new(0, 0, 3, 2)).unwrap();
        assert_eq!(mapped.len(), 1);
    }

    #[test]
    fn rotating_a_full_rectangle_keeps_its_bounds() {
        let shot = sample();
        let annotations = vec![ShotAnnotation::Rectangle {
            rect: EditRect::from_size(shot.w, shot.h),
            color: [255, 0, 0],
            thickness: 1,
        }];
        let (_, mapped) =
            transform_with_annotations(&shot, &annotations, ShotTransform::RotateClockwise)
                .unwrap();
        assert!(matches!(
            mapped.as_slice(),
            [ShotAnnotation::Rectangle { rect, .. }]
                if *rect == EditRect::from_size(2, 3)
        ));
    }

    #[test]
    fn crop_line_uses_segment_intersection() {
        let shot = sample();
        let bounds = EditRect::from_size(shot.w, shot.h);
        assert!(segment_intersects_bounds(
            Point::new(-2, 1),
            Point::new(4, 1),
            bounds,
            1
        ));
        assert!(segment_intersects_bounds(
            Point::new(1, -2),
            Point::new(1, 4),
            bounds,
            1
        ));
        assert!(!segment_intersects_bounds(
            Point::new(8, 8),
            Point::new(9, 9),
            bounds,
            1
        ));
        assert!(!rect_intersects_bounds(
            EditRect::new(-2, 0, 0, 2),
            bounds,
            1
        ));
        assert!(rect_intersects_bounds(
            EditRect::new(-2, 0, 0, 2),
            bounds,
            3
        ));

        let annotations = vec![
            ShotAnnotation::Line {
                from: Point::new(-2, 1),
                to: Point::new(4, 1),
                color: [255, 0, 0],
                thickness: 1,
            },
            ShotAnnotation::Line {
                from: Point::new(8, 8),
                to: Point::new(9, 9),
                color: [0, 255, 0],
                thickness: 1,
            },
        ];
        let (_, mapped) = crop_with_annotations(&shot, &annotations, bounds).unwrap();
        assert_eq!(mapped.len(), 1);
        assert!(matches!(
            mapped.as_slice(),
            [ShotAnnotation::Line { from, to, .. }]
                if *from == Point::new(-2, 1) && *to == Point::new(4, 1)
        ));
    }

    #[test]
    fn crop_preserves_crossing_annotation_geometry() {
        let mut bgra = vec![0u8; 9 * 7 * 4];
        for pixel in bgra.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[10, 20, 30, 255]);
        }
        let shot = Shot {
            w: 9,
            h: 7,
            bgra,
            title: None,
        };
        let annotations = vec![
            ShotAnnotation::Brush {
                points: vec![Point::new(-2, 3), Point::new(3, 3), Point::new(11, 3)],
                color: [255, 0, 0],
                thickness: 1,
            },
            ShotAnnotation::Rectangle {
                rect: EditRect::new(-2, -2, 11, 9),
                color: [0, 0, 255],
                thickness: 1,
            },
            ShotAnnotation::Ellipse {
                rect: EditRect::new(-2, -2, 11, 9),
                color: [0, 255, 0],
                thickness: 1,
            },
        ];
        let crop = EditRect::new(2, 1, 7, 6);
        let expected = flatten(&shot, &annotations).unwrap();
        let (cropped, mapped) = crop_with_annotations(&shot, &annotations, crop).unwrap();
        let actual = flatten(&cropped, &mapped).unwrap();

        assert_eq!(mapped.len(), 3);
        assert!(matches!(
            &mapped[0],
            ShotAnnotation::Brush { points, .. } if points.len() == 3
        ));
        assert!(matches!(
            &mapped[2],
            ShotAnnotation::Ellipse { rect, .. }
                if *rect == EditRect::new(-4, -3, 9, 8)
        ));
        for y in crop.top..crop.bottom {
            for x in crop.left..crop.right {
                let expected_index = (y as usize * shot.w as usize + x as usize) * 4;
                let actual_index =
                    ((y - crop.top) as usize * cropped.w as usize + (x - crop.left) as usize) * 4;
                assert_eq!(
                    &actual.bgra[actual_index..actual_index + 4],
                    &expected.bgra[expected_index..expected_index + 4],
                    "crop changed pixel at ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn invalid_crop_is_rejected() {
        let shot = sample();
        assert!(crop_with_annotations(&shot, &[], EditRect::new(8, 8, 9, 9)).is_err());
    }
}
