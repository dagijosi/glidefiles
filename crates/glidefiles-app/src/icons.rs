use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke, Vec2};
use glidefiles_core::{EntryKind, FileEntry};

/// Uniform vector icon identifiers replacing every emoji across the interface.
/// All icons are drawn at a consistent visual weight (`1.5px` stroke) on a 16x16 logical grid.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    // Brand
    BrandMark,
    // Navigation & Sidebar
    Home,
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Videos,
    Drive,
    Pin,
    // Actions & Chrome
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Refresh,
    Plus,
    Close,
    Search,
    ListView,
    GridView,
    DualPane,
    PreviewPane,
    Sidebar,
    Settings,
    Command,
    FolderPlus,
    Undo,
    Trash,
    Copy,
    Edit,
    Extract,
    Check,
    Warning,
    Info,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    // Window controls
    WinMinimize,
    WinMaximize,
    WinRestore,
    // Entry types
    Folder,
    File,
    Code,
    Image,
    Video,
    Audio,
    Archive,
    Pdf,
    TextDoc,
    Executable,
    Symlink,
}

/// Allocates a fixed-size square for an icon and paints it centered.
pub fn paint_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let s = size / 16.0;
    let stroke_w = (1.45 * s).clamp(1.1, 2.2);
    let st = Stroke::new(stroke_w, color);
    let thin = Stroke::new((1.2 * s).clamp(0.95, 1.8), color);
    let p = |x: f32, y: f32| pos2(center.x + (x - 8.0) * s, center.y + (y - 8.0) * s);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));

    match icon {
        Icon::BrandMark => {
            // Minimal geometric layered glide mark (two offset rounded planes)
            let back = r(2.2, 4.2, 11.4, 12.2);
            painter.rect_stroke(back, 2.0 * s, thin, egui::StrokeKind::Middle);
            let front = r(4.6, 2.6, 13.8, 10.6);
            painter.rect_filled(front, 2.0 * s, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 46));
            painter.rect_stroke(front, 2.0 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(6.8, 6.6), p(11.6, 6.6)], thin);
        }

        Icon::Home => {
            painter.line_segment([p(2.2, 7.6), p(8.0, 2.8)], st);
            painter.line_segment([p(8.0, 2.8), p(13.8, 7.6)], st);
            painter.line_segment([p(4.0, 6.4), p(4.0, 13.2)], st);
            painter.line_segment([p(4.0, 13.2), p(12.0, 13.2)], st);
            painter.line_segment([p(12.0, 13.2), p(12.0, 6.4)], st);
            painter.rect_stroke(r(6.8, 9.2, 9.2, 13.2), 0.5 * s, thin, egui::StrokeKind::Middle);
        }

        Icon::Desktop => {
            painter.rect_stroke(r(2.0, 2.8, 14.0, 10.6), 1.4 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(8.0, 10.6), p(8.0, 13.2)], st);
            painter.line_segment([p(5.2, 13.2), p(10.8, 13.2)], st);
        }

        Icon::Downloads => {
            painter.line_segment([p(8.0, 2.6), p(8.0, 10.2)], st);
            painter.line_segment([p(5.0, 7.4), p(8.0, 10.4)], st);
            painter.line_segment([p(11.0, 7.4), p(8.0, 10.4)], st);
            painter.line_segment([p(3.0, 11.4), p(3.0, 13.2)], st);
            painter.line_segment([p(3.0, 13.2), p(13.0, 13.2)], st);
            painter.line_segment([p(13.0, 13.2), p(13.0, 11.4)], st);
        }

        Icon::Documents => {
            paint_doc_outline(painter, &p, st);
            painter.line_segment([p(5.6, 8.2), p(10.4, 8.2)], thin);
            painter.line_segment([p(5.6, 10.8), p(9.2, 10.8)], thin);
        }

        Icon::Pictures => {
            painter.rect_stroke(r(2.2, 3.0, 13.8, 13.0), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.circle_filled(p(5.7, 6.2), 1.15 * s, color);
            painter.line_segment([p(2.8, 11.8), p(6.4, 8.6)], thin);
            painter.line_segment([p(6.4, 8.6), p(9.0, 11.0)], thin);
            painter.line_segment([p(9.0, 11.0), p(11.2, 9.2)], thin);
            painter.line_segment([p(11.2, 9.2), p(13.3, 11.4)], thin);
        }

        Icon::Videos => {
            painter.rect_stroke(r(2.0, 3.6, 14.0, 12.4), 1.6 * s, st, egui::StrokeKind::Middle);
            let tri = vec![p(6.8, 5.8), p(6.8, 10.2), p(10.6, 8.0)];
            painter.add(egui::Shape::closed_line(tri, thin));
        }

        Icon::Drive => {
            painter.rect_stroke(r(2.0, 4.6, 14.0, 11.6), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(2.0, 8.6), p(14.0, 8.6)], thin);
            painter.circle_filled(p(11.2, 10.2), 0.9 * s, color);
        }

        Icon::Pin => {
            painter.line_segment([p(5.5, 2.8), p(10.5, 2.8)], st);
            painter.line_segment([p(6.2, 2.8), p(5.4, 7.6)], st);
            painter.line_segment([p(9.8, 2.8), p(10.6, 7.6)], st);
            painter.line_segment([p(3.8, 7.6), p(12.2, 7.6)], st);
            painter.line_segment([p(8.0, 7.6), p(8.0, 13.4)], st);
        }

        Icon::ArrowLeft => {
            painter.line_segment([p(13.0, 8.0), p(3.2, 8.0)], st);
            painter.line_segment([p(7.2, 4.0), p(3.2, 8.0)], st);
            painter.line_segment([p(7.2, 12.0), p(3.2, 8.0)], st);
        }

        Icon::ArrowRight => {
            painter.line_segment([p(3.0, 8.0), p(12.8, 8.0)], st);
            painter.line_segment([p(8.8, 4.0), p(12.8, 8.0)], st);
            painter.line_segment([p(8.8, 12.0), p(12.8, 8.0)], st);
        }

        Icon::ArrowUp => {
            painter.line_segment([p(8.0, 13.0), p(8.0, 3.2)], st);
            painter.line_segment([p(4.0, 7.2), p(8.0, 3.2)], st);
            painter.line_segment([p(12.0, 7.2), p(8.0, 3.2)], st);
        }

        Icon::Refresh => {
            let center_arc = p(8.0, 8.0);
            let rad = 4.9 * s;
            let n = 18;
            let start = -0.35_f32;
            let end = std::f32::consts::TAU - 1.15;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let a = start + (end - start) * t;
                    pos2(center_arc.x + a.cos() * rad, center_arc.y + a.sin() * rad)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            // Arrow head
            let tip = pos2(center_arc.x + start.cos() * rad, center_arc.y + start.sin() * rad);
            painter.line_segment([tip, tip + vec2(-3.0 * s, -0.4 * s)], st);
            painter.line_segment([tip, tip + vec2(-0.5 * s, -3.0 * s)], st);
        }

        Icon::Plus => {
            painter.line_segment([p(8.0, 3.4), p(8.0, 12.6)], st);
            painter.line_segment([p(3.4, 8.0), p(12.6, 8.0)], st);
        }

        Icon::Close => {
            painter.line_segment([p(4.2, 4.2), p(11.8, 11.8)], st);
            painter.line_segment([p(11.8, 4.2), p(4.2, 11.8)], st);
        }

        Icon::Search => {
            painter.circle_stroke(p(7.1, 7.1), 4.1 * s, st);
            painter.line_segment([p(10.1, 10.1), p(13.2, 13.2)], st);
        }

        Icon::ListView => {
            for y in [4.5, 8.0, 11.5] {
                painter.line_segment([p(5.2, y), p(13.2, y)], st);
                painter.circle_filled(p(3.0, y), 0.85 * s, color);
            }
        }

        Icon::GridView => {
            painter.rect_stroke(r(2.6, 2.6, 6.8, 6.8), 1.0 * s, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r(9.2, 2.6, 13.4, 6.8), 1.0 * s, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r(2.6, 9.2, 6.8, 13.4), 1.0 * s, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r(9.2, 9.2, 13.4, 13.4), 1.0 * s, st, egui::StrokeKind::Middle);
        }

        Icon::DualPane => {
            painter.rect_stroke(r(2.0, 3.0, 14.0, 13.0), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(8.0, 3.0), p(8.0, 13.0)], st);
        }

        Icon::PreviewPane => {
            painter.rect_stroke(r(2.0, 3.0, 14.0, 13.0), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(9.8, 3.0), p(9.8, 13.0)], st);
            painter.rect_filled(
                r(10.6, 3.8, 13.2, 12.2),
                0.6 * s,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 55),
            );
        }

        Icon::Sidebar => {
            painter.rect_stroke(r(2.0, 3.0, 14.0, 13.0), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(6.2, 3.0), p(6.2, 13.0)], st);
        }

        Icon::Settings => {
            // Sliders / tuning icon (cleaner than a cramped gear at 16px)
            painter.line_segment([p(2.6, 4.8), p(13.4, 4.8)], thin);
            painter.line_segment([p(2.6, 8.0), p(13.4, 8.0)], thin);
            painter.line_segment([p(2.6, 11.2), p(13.4, 11.2)], thin);
            painter.circle_filled(p(5.8, 4.8), 1.55 * s, color);
            painter.circle_filled(p(10.4, 8.0), 1.55 * s, color);
            painter.circle_filled(p(6.8, 11.2), 1.55 * s, color);
        }

        Icon::Command => {
            // Command palette prompt (`>_`)
            painter.rect_stroke(r(2.0, 2.8, 14.0, 13.2), 1.8 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(4.8, 6.2), p(7.0, 8.2)], st);
            painter.line_segment([p(7.0, 8.2), p(4.8, 10.2)], st);
            painter.line_segment([p(8.2, 10.4), p(11.4, 10.4)], st);
        }

        Icon::FolderPlus => {
            paint_folder_outline(painter, &p, st, None);
            painter.line_segment([p(8.0, 6.8), p(8.0, 11.2)], thin);
            painter.line_segment([p(5.8, 9.0), p(10.2, 9.0)], thin);
        }

        Icon::Undo => {
            painter.line_segment([p(3.2, 6.2), p(5.8, 3.6)], st);
            painter.line_segment([p(3.2, 6.2), p(5.8, 8.8)], st);
            let pts = vec![
                p(3.4, 6.2),
                p(9.6, 6.2),
                p(11.6, 6.9),
                p(12.6, 8.5),
                p(12.2, 10.5),
                p(10.6, 11.8),
                p(7.2, 12.0),
            ];
            painter.add(egui::Shape::line(pts, st));
        }

        Icon::Trash => {
            painter.line_segment([p(2.8, 4.6), p(13.2, 4.6)], st);
            painter.line_segment([p(6.2, 4.6), p(6.2, 3.0)], st);
            painter.line_segment([p(6.2, 3.0), p(9.8, 3.0)], st);
            painter.line_segment([p(9.8, 3.0), p(9.8, 4.6)], st);
            painter.line_segment([p(4.0, 4.6), p(4.8, 13.0)], st);
            painter.line_segment([p(4.8, 13.0), p(11.2, 13.0)], st);
            painter.line_segment([p(11.2, 13.0), p(12.0, 4.6)], st);
            painter.line_segment([p(6.9, 7.0), p(7.1, 10.8)], thin);
            painter.line_segment([p(9.1, 7.0), p(8.9, 10.8)], thin);
        }

        Icon::Copy => {
            painter.rect_stroke(r(5.6, 5.4, 12.6, 13.2), 1.2 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(3.4, 10.6), p(3.4, 3.6)], thin);
            painter.line_segment([p(3.4, 3.6), p(9.6, 3.6)], thin);
        }

        Icon::Edit => {
            let pts = vec![p(3.2, 12.8), p(3.8, 9.8), p(10.6, 3.0), p(13.0, 5.4), p(6.2, 12.2)];
            painter.add(egui::Shape::closed_line(pts, st));
            painter.line_segment([p(9.0, 4.6), p(11.4, 7.0)], thin);
        }

        Icon::Extract => {
            painter.rect_stroke(r(2.6, 6.2, 13.4, 13.0), 1.4 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(8.0, 8.6), p(8.0, 2.8)], st);
            painter.line_segment([p(5.6, 5.2), p(8.0, 2.8)], st);
            painter.line_segment([p(10.4, 5.2), p(8.0, 2.8)], st);
        }

        Icon::Check => {
            painter.line_segment([p(3.4, 8.4), p(6.6, 11.6)], st);
            painter.line_segment([p(6.6, 11.6), p(12.8, 4.8)], st);
        }

        Icon::Warning => {
            let tri = vec![p(8.0, 2.6), p(13.8, 13.0), p(2.2, 13.0)];
            painter.add(egui::Shape::closed_line(tri, st));
            painter.line_segment([p(8.0, 6.2), p(8.0, 9.6)], st);
            painter.circle_filled(p(8.0, 11.4), 0.7 * s, color);
        }

        Icon::Info => {
            painter.circle_stroke(p(8.0, 8.0), 5.6 * s, st);
            painter.line_segment([p(8.0, 7.4), p(8.0, 11.0)], st);
            painter.circle_filled(p(8.0, 5.2), 0.75 * s, color);
        }

        Icon::ChevronRight => {
            painter.line_segment([p(6.2, 4.2), p(10.0, 8.0)], st);
            painter.line_segment([p(10.0, 8.0), p(6.2, 11.8)], st);
        }

        Icon::ChevronUp => {
            painter.line_segment([p(4.4, 10.0), p(8.0, 6.2)], st);
            painter.line_segment([p(8.0, 6.2), p(11.6, 10.0)], st);
        }

        Icon::ChevronDown => {
            painter.line_segment([p(4.4, 6.2), p(8.0, 10.0)], st);
            painter.line_segment([p(8.0, 10.0), p(11.6, 6.2)], st);
        }

        Icon::WinMinimize => {
            painter.line_segment([p(3.2, 8.2), p(12.8, 8.2)], thin);
        }

        Icon::WinMaximize => {
            painter.rect_stroke(r(3.4, 3.4, 12.6, 12.6), 1.0 * s, thin, egui::StrokeKind::Middle);
        }

        Icon::WinRestore => {
            painter.rect_stroke(r(3.0, 5.2, 10.6, 12.8), 1.0 * s, thin, egui::StrokeKind::Middle);
            painter.line_segment([p(5.2, 5.2), p(5.2, 3.2)], thin);
            painter.line_segment([p(5.2, 3.2), p(12.8, 3.2)], thin);
            painter.line_segment([p(12.8, 3.2), p(12.8, 10.8)], thin);
            painter.line_segment([p(12.8, 10.8), p(10.6, 10.8)], thin);
        }

        Icon::Folder => {
            // Solid, layered folder silhouette so folders stand apart from outline file icons immediately.
            let tab_pts = vec![
                p(1.8, 3.6),
                p(6.0, 3.6),
                p(7.5, 5.4),
                p(14.2, 5.4),
                p(14.2, 7.6),
                p(1.8, 7.6),
            ];
            let back_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 190);
            painter.add(egui::Shape::convex_polygon(tab_pts, back_col, Stroke::NONE));

            let body = r(1.8, 5.8, 14.2, 13.0);
            painter.rect_filled(body, 1.5 * s, color);
            // Subtle top highlight crease for depth
            painter.line_segment(
                [p(2.4, 6.4), p(13.6, 6.4)],
                Stroke::new((0.9 * s).clamp(0.75, 1.5), Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
            );
        }

        Icon::File => {
            paint_doc_outline(painter, &p, st);
        }

        Icon::Code => {
            painter.line_segment([p(5.8, 5.0), p(2.8, 8.0)], st);
            painter.line_segment([p(2.8, 8.0), p(5.8, 11.0)], st);
            painter.line_segment([p(10.2, 5.0), p(13.2, 8.0)], st);
            painter.line_segment([p(13.2, 8.0), p(10.2, 11.0)], st);
            painter.line_segment([p(9.0, 3.8), p(7.0, 12.2)], thin);
        }

        Icon::Image => {
            painter.rect_stroke(r(2.2, 3.0, 13.8, 13.0), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.circle_filled(p(5.7, 6.2), 1.1 * s, color);
            painter.line_segment([p(3.0, 11.8), p(6.6, 8.6)], thin);
            painter.line_segment([p(6.6, 8.6), p(9.2, 11.0)], thin);
            painter.line_segment([p(9.2, 11.0), p(11.3, 9.2)], thin);
            painter.line_segment([p(11.3, 9.2), p(13.2, 11.2)], thin);
        }

        Icon::Video => {
            painter.rect_stroke(r(2.0, 3.6, 14.0, 12.4), 1.5 * s, st, egui::StrokeKind::Middle);
            let tri = vec![p(6.8, 5.8), p(6.8, 10.2), p(10.6, 8.0)];
            painter.add(egui::Shape::closed_line(tri, thin));
        }

        Icon::Audio => {
            painter.line_segment([p(6.2, 11.4), p(6.2, 4.0)], st);
            painter.line_segment([p(6.2, 4.0), p(12.2, 2.8)], st);
            painter.line_segment([p(12.2, 2.8), p(12.2, 10.2)], st);
            painter.circle_filled(p(4.6, 11.6), 1.7 * s, color);
            painter.circle_filled(p(10.6, 10.4), 1.7 * s, color);
        }

        Icon::Archive => {
            painter.rect_stroke(r(2.8, 2.6, 13.2, 13.4), 1.4 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(8.0, 2.6), p(8.0, 13.4)], thin);
            for y in [4.8, 7.2, 9.6] {
                painter.line_segment([p(6.7, y), p(9.3, y)], thin);
            }
        }

        Icon::Pdf => {
            paint_doc_outline(painter, &p, st);
            painter.line_segment([p(5.6, 9.0), p(10.4, 9.0)], thin);
            painter.line_segment([p(5.6, 11.4), p(8.8, 11.4)], thin);
        }

        Icon::TextDoc => {
            paint_doc_outline(painter, &p, st);
            painter.line_segment([p(5.6, 7.6), p(10.4, 7.6)], thin);
            painter.line_segment([p(5.6, 9.8), p(10.4, 9.8)], thin);
            painter.line_segment([p(5.6, 11.9), p(8.6, 11.9)], thin);
        }

        Icon::Executable => {
            painter.rect_stroke(r(2.2, 3.0, 13.8, 13.0), 1.5 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(2.2, 6.2), p(13.8, 6.2)], thin);
            painter.line_segment([p(5.2, 8.6), p(7.0, 10.0)], thin);
            painter.line_segment([p(7.0, 10.0), p(5.2, 11.4)], thin);
        }

        Icon::Symlink => {
            painter.rect_stroke(r(2.4, 3.4, 13.6, 12.6), 1.6 * s, st, egui::StrokeKind::Middle);
            painter.line_segment([p(6.2, 10.2), p(10.4, 6.0)], st);
            painter.line_segment([p(7.6, 6.0), p(10.4, 6.0)], st);
            painter.line_segment([p(10.4, 6.0), p(10.4, 8.8)], st);
        }
    }
}

fn paint_doc_outline(painter: &Painter, p: &impl Fn(f32, f32) -> Pos2, st: Stroke) {
    let pts = vec![
        p(3.6, 2.4),
        p(9.6, 2.4),
        p(12.4, 5.2),
        p(12.4, 13.6),
        p(3.6, 13.6),
    ];
    painter.add(egui::Shape::closed_line(pts, st));
    painter.line_segment([p(9.4, 2.6), p(9.4, 5.6)], st);
    painter.line_segment([p(9.4, 5.6), p(12.2, 5.6)], st);
}

fn paint_folder_outline(
    painter: &Painter,
    p: &impl Fn(f32, f32) -> Pos2,
    st: Stroke,
    fill: Option<Color32>,
) {
    let pts = vec![
        p(2.2, 4.0),
        p(6.2, 4.0),
        p(7.6, 5.6),
        p(13.8, 5.6),
        p(13.8, 12.8),
        p(2.2, 12.8),
    ];
    if let Some(f) = fill {
        painter.add(egui::Shape::convex_polygon(pts.clone(), f, Stroke::NONE));
    }
    painter.add(egui::Shape::closed_line(pts, st));
}

/// Allocates a tiny widget slot and paints the icon.
#[allow(dead_code)]
pub fn show_icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon(ui.painter(), rect.center(), size, icon, color);
    resp
}

pub fn quick_access_icon(label: &str) -> Icon {
    match label {
        "Home" => Icon::Home,
        "Desktop" => Icon::Desktop,
        "Downloads" => Icon::Downloads,
        "Documents" => Icon::Documents,
        "Pictures" => Icon::Pictures,
        "Videos" => Icon::Videos,
        _ => Icon::Folder,
    }
}

/// Paints a sharp, balanced two-tone folder or filled color-accented file icon.
/// Designed on a normalized 16x16 grid with smooth rounded shapes so it stays crisp
/// at 100%, 125%, and 150% DPI scaling.
pub fn paint_entry_icon(
    painter: &Painter,
    center: Pos2,
    size: f32,
    entry: &FileEntry,
    palette: &crate::theme::Palette,
    dimmed: bool,
) {
    let alpha = if dimmed { 130 } else { 255 };
    let a = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as u32 * alpha as u32) / 255) as u8);
    let s = size / 16.0;
    let p = |x: f32, y: f32| pos2(center.x + (x - 8.0) * s, center.y + (y - 8.0) * s);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));

    if entry.kind == EntryKind::Directory {
        // Smooth two-tone filled folder (darker back plate + tab, brighter front body)
        let back = a(palette.folder_back_tint);
        let front = a(palette.folder_tint);

        // Rounded back plate
        painter.rect_filled(r(1.5, 4.4, 14.5, 12.8), 1.6 * s, back);
        // Smooth top-left tab merged seamlessly into back plate
        let tab = vec![
            p(1.5, 5.2),
            p(1.5, 3.6),
            p(2.3, 2.9),
            p(6.1, 2.9),
            p(7.5, 4.4),
            p(1.5, 4.4),
        ];
        painter.add(egui::Shape::convex_polygon(tab, back, Stroke::NONE));
        // Rounded front pocket (clean flat tone — zero stripes)
        painter.rect_filled(r(1.5, 6.0, 14.5, 13.1), 1.7 * s, front);
        return;
    }

    // Filled rounded document silhouette matching folder visual weight
    let base = a(palette.file_tint);
    let fold = a(palette.file_fold_tint);
    let accent = a(file_accent_color(entry, palette));

    // Main page body with top-right corner cut
    let body = vec![
        p(2.9, 1.8),
        p(9.9, 1.8),
        p(13.1, 5.0),
        p(13.1, 13.6),
        p(12.5, 14.2),
        p(3.5, 14.2),
        p(2.9, 13.6),
    ];
    painter.add(egui::Shape::convex_polygon(body, base, Stroke::NONE));

    // Subtle folded corner triangle
    let corner = vec![p(9.9, 1.8), p(13.1, 5.0), p(9.9, 5.0)];
    painter.add(egui::Shape::convex_polygon(corner, fold, Stroke::NONE));

    // Small type-specific color accent pill at the lower portion of the document
    let badge_h = 2.6;
    let badge_rect = r(4.5, 8.8, 11.5, 8.8 + badge_h);
    painter.rect_filled(badge_rect, 0.9 * s, accent);

    // For symlinks, add a subtle corner dot marker
    if entry.kind == EntryKind::Symlink {
        painter.circle_filled(p(5.2, 4.4), 1.25 * s, a(palette.accent));
    }
}

fn file_accent_color(entry: &FileEntry, palette: &crate::theme::Palette) -> Color32 {
    match entry.kind {
        EntryKind::Directory => palette.folder_tint,
        EntryKind::Symlink => palette.accent,
        EntryKind::Archive => palette.accent_archive,
        EntryKind::File => match entry.extension.to_ascii_lowercase().as_str() {
            "txt" | "md" | "doc" | "docx" | "rtf" | "csv" => palette.accent_text_doc,
            "log" | "ini" | "cfg" | "conf" => palette.accent_log,
            "exe" | "msi" | "bat" | "cmd" | "appimage" => palette.accent_exe,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" => palette.accent_image,
            "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => palette.accent_archive,
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "h" | "go" | "java"
            | "cs" | "toml" | "yaml" | "yml" | "json" | "html" | "css" | "sql" | "sh" | "ps1" => {
                palette.accent_code
            }
            "pdf" => palette.accent_pdf,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "mp3" | "wav" | "flac" | "ogg" => {
                palette.accent_media
            }
            _ => palette.file_fold_tint,
        },
    }
}

/// Maps a file entry to a clean vector icon and quiet semantic color.
/// Keeps chrome calm while letting folders, archives, and code remain instantly scannable.
#[allow(dead_code)]
pub fn entry_icon(entry: &FileEntry, palette: &crate::theme::Palette) -> (Icon, Color32) {
    match entry.kind {
        EntryKind::Directory => (Icon::Folder, palette.folder_tint),
        EntryKind::Symlink => (Icon::Symlink, palette.accent),
        EntryKind::Archive => (Icon::Archive, palette.file_tint),
        EntryKind::File => match entry.extension.to_ascii_lowercase().as_str() {
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "h" | "go" | "java"
            | "cs" | "toml" | "yaml" | "yml" | "json" | "html" | "css" | "sql" | "sh" | "ps1" => {
                (Icon::Code, palette.file_tint)
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" => {
                (Icon::Image, palette.file_tint)
            }
            "mp4" | "mkv" | "mov" | "avi" | "webm" => (Icon::Video, palette.file_tint),
            "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" => (Icon::Audio, palette.file_tint),
            "pdf" => (Icon::Pdf, palette.danger_muted),
            "md" | "txt" | "log" | "csv" => (Icon::TextDoc, palette.file_tint),
            "exe" | "msi" | "bat" | "appimage" => (Icon::Executable, palette.file_tint),
            _ => (Icon::File, palette.text_muted),
        },
    }
}
