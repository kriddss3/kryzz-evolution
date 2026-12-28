//! Vector marks, type, keyboard-addressable controls and the signal diagram.
use crate::{
    bridge::{Phase, Snapshot},
    graph::{self, Failure, Graph, State, Status},
};
use eframe::egui::{self, *};
use std::time::{Duration, Instant};

pub const BLACK: Color32 = Color32::BLACK;
pub const WHITE: Color32 = Color32::from_rgb(247, 247, 245);
pub const SUB: Color32 = Color32::from_gray(186);
pub const LINE: Color32 = Color32::from_gray(166);
pub const DIM: Color32 = Color32::from_gray(118);
pub const GREEN: Color32 = Color32::from_rgb(77, 255, 97);
pub const PINK: Color32 = Color32::from_rgb(255, 136, 209);

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn edge(p: &Painter, a: Pos2, b: Pos2, c: Color32, w: f32) {
    p.line_segment([a, b], Stroke::new(w, c));
}
pub fn rule(ui: &Ui, x: f32, to: f32, y: f32) {
    edge(ui.painter(), pos2(x, y), pos2(to, y), LINE, 1.);
}
pub fn divider(ui: &Ui, x: f32, y: f32, to: f32) {
    edge(ui.painter(), pos2(x, y), pos2(x, to), LINE, 1.);
}
pub fn frame(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_stroke(r, 0., (1., c), StrokeKind::Inside);
}
pub fn fill(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_filled(r, 0., c);
}
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn label(ui: &Ui, r: Rect, s: &str, font: FontId, color: Color32, align: Align) {
    if r.width() < 1. || !ui.is_rect_visible(r) {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), font, color);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    let g = ui.painter().layout_job(job);
    let x = match align {
        Align::Min => r.left(),
        Align::Center => r.center().x - g.size().x * 0.5,
        Align::Max => r.right() - g.size().x,
    };
    let pos = pos2(x, r.center().y - g.size().y * 0.5);
    let painter = ui.painter().with_clip_rect(r);
    painter.galley(pos, g.clone(), color);
    {
        let response = ui.interact(
            r,
            ui.id().with((s, r.left().to_bits(), r.top().to_bits())),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, s));
        if g.elided {
            response.on_hover_text(s);
        }
    }
}
pub fn left(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32) {
    label(ui, r, s, mono(size), c, Align::Min)
}
pub fn mid(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32) {
    label(ui, r, s, mono(size), c, Align::Center)
}
pub fn right(ui: &Ui, r: Rect, s: &str, size: f32, c: Color32) {
    label(ui, r, s, mono(size), c, Align::Max)
}
pub fn bold(ui: &Ui, r: Rect, s: &str, size: f32) {
    left(ui, r, s, size, WHITE);
    ui.painter().with_clip_rect(r).text(
        r.left_center() + vec2(0.75, 0.),
        Align2::LEFT_CENTER,
        s,
        mono(size),
        WHITE,
    );
}

pub fn tap(
    ui: &Ui,
    r: Rect,
    key: impl std::hash::Hash,
    description: &str,
    enabled: bool,
) -> Response {
    let id = ui.id().with(key);
    let response = ui.interact(
        r,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, description));
    if !enabled {
        return response;
    }
    let hover = response.hovered() || response.has_focus();
    let anim = if ui.style().animation_time == 0. {
        if hover {
            1.
        } else {
            0.
        }
    } else {
        ui.ctx()
            .animate_bool_with_time(id.with("hover"), hover, 0.095)
    };
    if anim > 0. {
        fill(ui, r, Color32::from_white_alpha((anim * 32.) as u8))
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r.shrink(1.), 0., (2., WHITE), StrokeKind::Inside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn button(ui: &Ui, r: Rect, key: &str, name: &str, enabled: bool, primary: bool) -> bool {
    let color = if enabled { WHITE } else { DIM };
    if primary && enabled {
        fill(ui, r, WHITE)
    }
    let res = tap(ui, r, key, name, enabled);
    frame(ui, r, color);
    mid(
        ui,
        r,
        name,
        (r.height() * 0.46).clamp(12., 17.),
        if primary && enabled { BLACK } else { color },
    );
    enabled && res.clicked()
}

pub fn arrow(p: &Painter, center: Pos2, down: bool, size: f32, color: Color32) {
    let points = if down {
        [(-1., -0.65), (1., -0.65), (0., 0.75)]
    } else {
        [(-0.6, -1.), (-0.6, 1.), (0.8, 0.)]
    };
    p.add(Shape::convex_polygon(
        points
            .into_iter()
            .map(|(x, y)| center + size * vec2(x, y))
            .collect(),
        color,
        Stroke::NONE,
    ));
}

pub fn cross(p: &Painter, c: Pos2, size: f32) {
    for v in [vec2(size, 0.), vec2(0., size)] {
        edge(p, c - v, c + v, WHITE, 1.1)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Folder,
    Shell,
    Book,
    Layers,
    Checks,
    Nodes,
    Gear,
    History,
    File,
    Branch,
    Triad,
    Sliders,
    Send,
    Play,
    Pause,
    Stop,
    Dot,
    Back,
    Menu,
}
pub fn icon(p: &Painter, center: Pos2, w: f32, kind: Icon, c: Color32) {
    let point = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * (w / 24.);
    let stroke = Stroke::new((w / 14.).clamp(1.25, 2.), c);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x, y, r: f32| {
        p.circle(point(x, y), r * w / 24., BLACK, stroke);
    };
    match kind {
        Icon::Layers => {
            path(&[(1., 7.), (12., 1.8), (23., 7.), (12., 12.4), (1., 7.)]);
            path(&[(1., 12.), (12., 17.3), (23., 12.)]);
            path(&[(1., 17.), (12., 22.3), (23., 17.)]);
        }
        Icon::Folder => path(&[
            (1., 5.),
            (2., 4.),
            (8., 4.),
            (10., 7.),
            (22., 7.),
            (23., 8.),
            (23., 20.),
            (22., 21.),
            (2., 21.),
            (1., 20.),
            (1., 5.),
        ]),
        Icon::Shell => {
            path(&[(2., 5.), (12., 12.), (2., 19.)]);
            path(&[(14., 19.), (23., 19.)]);
        }
        Icon::Book => path(&[
            (12., 6.),
            (8., 4.),
            (4., 4.),
            (1., 5.),
            (1., 21.),
            (5., 20.),
            (9., 20.),
            (12., 22.),
            (12., 6.),
            (16., 4.),
            (20., 4.),
            (23., 5.),
            (23., 21.),
            (19., 20.),
            (15., 20.),
            (12., 22.),
        ]),
        Icon::Checks => {
            path(&[(2., 2.), (22., 2.), (22., 22.), (2., 22.), (2., 2.)]);
            path(&[(6., 12.), (10., 16.), (18., 7.)]);
        }
        Icon::Nodes => {
            path(&[(3., 19.), (12., 4.), (21., 19.), (3., 19.)]);
            for (x, y) in [(3., 19.), (12., 4.), (21., 19.)] {
                circle(x, y, 2.7)
            }
        }
        Icon::Gear => {
            let pts: Vec<_> = (0..=32)
                .map(|i| {
                    let a = (i as f32 - 0.5) * std::f32::consts::TAU / 32.;
                    let rad = if i % 4 < 2 { 11. } else { 8.5 };
                    (12. + rad * a.cos(), 12. + rad * a.sin())
                })
                .collect();
            path(&pts);
            circle(12., 12., 3.6);
        }
        Icon::History => {
            for j in [0., std::f32::consts::PI] {
                let pts: Vec<_> = (0..=16)
                    .map(|i| {
                        let a = j + 0.18 + i as f32 * 0.16;
                        (12. + 9. * a.cos(), 12. + 9. * a.sin())
                    })
                    .collect();
                path(&pts);
            }
            path(&[(3., 6.), (3., 10.), (7., 10.)]);
            path(&[(17., 14.), (21., 14.), (21., 18.)]);
        }
        Icon::File => {
            path(&[
                (4., 2.),
                (17., 2.),
                (21., 6.),
                (21., 22.),
                (4., 22.),
                (4., 2.),
            ]);
            for y in [9., 13., 17.] {
                path(&[(8., y), (17., y)])
            }
        }
        Icon::Branch => {
            path(&[(6., 4.), (6., 20.)]);
            path(&[(6., 14.), (9., 11.), (15., 10.), (18., 7.), (18., 4.)]);
            circle(6., 4., 2.3);
            circle(6., 20., 2.3);
            circle(18., 4., 2.3);
        }
        Icon::Triad => {
            path(&[(1., 21.), (12., 2.), (23., 21.), (1., 21.)]);
            path(&[(6., 21.), (12., 14.), (18., 21.)]);
            path(&[(7., 11.), (12., 13.), (17., 11.)]);
            circle(12., 13., 1.4)
        }
        Icon::Sliders => {
            for (x, y) in [(17., 5.), (7., 12.), (12., 19.)] {
                path(&[(1., y), (23., y)]);
                circle(x, y, 2.)
            }
        }
        Icon::Send => {
            path(&[(3., 12.), (21., 12.)]);
            path(&[(14., 5.), (21., 12.), (14., 19.)]);
        }
        Icon::Back => {
            path(&[(21., 12.), (3., 12.)]);
            path(&[(10., 5.), (3., 12.), (10., 19.)]);
        }
        Icon::Play => arrow(p, center, false, w * 0.36, c),
        Icon::Pause => {
            for x in [8., 16.] {
                p.rect_filled(
                    Rect::from_center_size(point(x, 12.), vec2(0.17 * w, 0.68 * w)),
                    0.,
                    c,
                );
            }
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(center, Vec2::splat(w * 0.59)), 0., c);
        }
        Icon::Dot => {
            p.circle_filled(center, w * 0.25, c);
        }
        Icon::Menu => {
            for y in [5., 12., 19.] {
                path(&[(2., y), (22., y)])
            }
        }
    }
}

pub fn logo(ui: &Ui, r: Rect, small: bool) {
    let w = if small { 32. } else { r.width() / 6.65 };
    let d = w / 4.;
    let x = if small {
        r.center().x - w / 2.
    } else {
        r.left()
    };
    for i in 0..4 {
        fill(
            ui,
            rect(
                x + i as f32 * d,
                r.center().y - if i % 2 == 0 { 0. } else { d },
                d - 0.25,
                d - 0.25,
            ),
            WHITE,
        )
    }
    if !small {
        let b = rect(x + 1.35 * w, r.center().y - 0.295 * w, 2.68 * w, 0.59 * w);
        fill(ui, b, WHITE);
        mid(ui, b, "K R Y Z Z", w * 0.435, BLACK);
        let t = rect(b.right() + 0.24 * w, r.top(), 2.43 * w, r.height());
        left(ui, t, "EVOLUTION", w * 0.42, WHITE);
    }
}

#[derive(Default)]
pub struct Signal {
    pub project: bool,
    pub stages: [Status; 3],
    pub graph: Graph,
    pub active: Option<Phase>,
    pub last: Option<Phase>,
    pub flights: Vec<(usize, usize, Instant)>,
}
impl Signal {
    // Review is requested only for a measured, failed build. The gate
    // begins only after the CLI returns a validated proposal.
    pub fn prerequisite(&mut self, next: Phase, reduced: bool) {
        let now = Instant::now();
        match next {
            Phase::Critique => self.stages[0].set(State::Failed(Failure::Check), now, !reduced),
            Phase::Verify => self.stages[1].set(State::Complete, now, !reduced),
            _ => return,
        }
        self.active = None;
    }
    pub fn settle(&mut self, data: &Snapshot, reduced: bool) {
        let now = Instant::now();
        let live = self.active.take().is_some();
        for (s, result) in self.stages.iter_mut().zip(graph::stages(data)) {
            s.set(result, now, live && !reduced);
        }
    }
    pub fn blocked(&mut self, reduced: bool, stopped: bool) {
        if let Some(stage) = self.active.take() {
            self.stages[stage as usize].set(
                if stopped {
                    State::Waiting
                } else {
                    State::Failed(Failure::Operation)
                },
                Instant::now(),
                !reduced,
            );
        }
    }

    pub fn start(&mut self, next: Phase, reduced: bool) {
        if let Some(old) = self.last {
            if old != next && !reduced {
                self.flights
                    .push((old as usize, next as usize, Instant::now()))
            }
        }
        self.stages[next as usize].set(State::Running, Instant::now(), !reduced);
        self.last = Some(next);
        self.active = Some(next);
    }
    pub fn draw(
        &mut self,
        ui: &Ui,
        r: Rect,
        reduced: bool,
        paused: bool,
        version: &str,
        state: &str,
    ) -> Option<usize> {
        let p = ui.painter();
        let step = (r.width() / 25.).clamp(11., 20.);
        let c = r.center();
        for i in -22..=22 {
            let d = step * i as f32;
            if d.abs() < r.width() * 0.5 {
                edge(
                    p,
                    pos2(c.x + d, r.top()),
                    pos2(c.x + d, r.bottom()),
                    Color32::from_gray(38),
                    1.,
                )
            }
            if d.abs() < r.height() * 0.5 {
                edge(
                    p,
                    pos2(r.left(), c.y + d),
                    pos2(r.right(), c.y + d),
                    Color32::from_gray(38),
                    1.,
                )
            }
        }
        frame(ui, r, Color32::from_gray(48));
        let unit = (r.width() / 418.).min(r.height() / 265.).clamp(0.57, 1.28);
        for x in [r.left(), c.x, r.right()] {
            for y in [r.top(), c.y + 5. * unit, r.bottom()] {
                cross(p, pos2(x, y), 7.7 * unit)
            }
        }
        let now = Instant::now();
        let layout = self.graph.frame(now, reduced);
        let point = |s: graph::Slot| pos2(r.left() + s.x * r.width(), r.top() + s.y * r.height());
        let pts = layout.stages.map(point);
        let demo = self.graph.synthetic;
        let count = format!("{} CHILDREN", self.graph.preview.unwrap_or_default());
        let units = format!("UNIT / {:02}", layout.children.len() + 3);
        let first = if demo {
            ["MAGI-03", "SYNTHETIC", "PREVIEW"]
        } else {
            ["MAGI-03", "AGENT TRIAD", version]
        };
        let second = if demo {
            [
                "KRYZZ",
                if self.graph.preview == Some(1) {
                    "1 CHILD"
                } else {
                    &count
                },
                "DEMO",
            ]
        } else {
            ["KRYZZ", &units, state]
        };
        let f = (13.3 * unit).max(10.);
        let a = r.shrink(15. * unit);
        for (j, v) in first.iter().enumerate() {
            left(
                ui,
                rect(
                    a.left(),
                    a.top() + j as f32 * f * 1.31,
                    a.width() * 0.42,
                    f * 1.32,
                ),
                v,
                f,
                WHITE,
            );
        }
        for (j, v) in second.iter().enumerate() {
            right(
                ui,
                rect(
                    a.right() - a.width() * 0.40,
                    a.top() + j as f32 * f * 1.31,
                    a.width() * 0.4,
                    f * 1.32,
                ),
                v,
                f,
                WHITE,
            );
        }
        for node in &layout.children {
            let parent = pts[node.parent as usize];
            let child = point(node.slot);
            edge(p, parent, child, BLACK, 4. * unit);
            edge(p, parent, child, SUB, 1.15);
        }
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (from, to) = (pts[i], pts[j]);
            let v = (to - from).normalized();
            let n = v.rot90();
            edge(p, from, to, BLACK, 8. * unit);
            for offset in [-3.5, 3.5] {
                let d = n * offset * unit;
                edge(p, from + d, to + d, WHITE, 1.15);
            }
            let mid = (from + to.to_vec2()) * 0.5;
            for t in [-7., 7.] {
                edge(
                    p,
                    mid + t * unit * v - 5. * unit * n,
                    mid + t * unit * v + 5. * unit * n,
                    WHITE,
                    1.25,
                );
            }
            edge(
                p,
                mid - 2.5 * unit * v,
                mid + 2.5 * unit * v,
                WHITE,
                4.0 * unit,
            );
        }
        if reduced || paused {
            self.flights.clear()
        }
        self.flights.retain(|(i, j, start)| {
            let t = start.elapsed().as_secs_f32() / 0.65;
            if t >= 1. {
                return false;
            }
            let v = (pts[*j] - pts[*i]).normalized();
            let head = pts[*i].lerp(pts[*j], t * t * (3. - 2. * t));
            for k in (0..10).rev() {
                let offset = k as f32 * unit * 2.6;
                edge(
                    p,
                    head - offset * v,
                    head - (offset + 2.8) * v,
                    Color32::from_white_alpha(255 - k * 22),
                    unit * 4.,
                );
            }
            p.circle_filled(head, unit * 4., WHITE);
            true
        });
        let animate = !reduced && !paused;
        let mut moving = layout.moving || !self.flights.is_empty();
        let mut clicked = None;
        for (i, center) in pts.iter().enumerate() {
            let label = format!("0{}", i + 1);
            let desc = if self.project {
                [
                    "Inspect builder",
                    "Inspect independent checks",
                    "Inspect export",
                ][i]
            } else {
                [
                    "Inspect build checks",
                    "Inspect critique",
                    "Inspect deterministic verifier",
                ][i]
            };
            let node = Hex {
                center: *center,
                rad: layout.stages[i].radius * unit,
                id: &label,
                desc,
            };
            let flash = self.stages[i].flash(now, reduced);
            let state = self.stages[i].state;
            moving |= flash > 0. || (state == State::Running && animate);
            if node.draw(ui, state, flash, animate, true) {
                clicked = Some(i)
            }
        }
        for mut child in layout.children {
            let rad = child.slot.radius * unit;
            if rad < 1. {
                continue;
            }
            let node = Hex {
                center: point(child.slot),
                rad,
                id: &child.id,
                desc: if demo { "Synthetic child" } else { "Subagent" },
            };
            let flash = child.status.flash(now, reduced);
            let state = child.status.state;
            moving |= flash > 0. || (state == State::Running && animate);
            node.draw(ui, state, flash, animate, false);
        }
        if moving {
            ui.ctx().request_repaint_after(Duration::from_millis(16))
        }
        clicked
    }
}

struct Hex<'a> {
    center: Pos2,
    rad: f32,
    id: &'a str,
    desc: &'a str,
}
impl Hex<'_> {
    fn draw(&self, ui: &Ui, state: State, flash: f32, animate: bool, inspect: bool) -> bool {
        let p = ui.painter();
        let Self {
            center,
            rad,
            id,
            desc,
        } = *self;
        let poly = |radius: f32| {
            (0..6)
                .map(|k| center + radius * Vec2::angled(k as f32 * std::f32::consts::TAU / 6.))
                .collect::<Vec<_>>()
        };
        let running = state == State::Running;
        if running {
            let pulse = if animate {
                (ui.input(|i| i.time as f32) * 5.).sin() * 0.5 + 0.5
            } else {
                0.4
            };
            p.add(Shape::closed_line(
                poly(rad * (1.13 + 0.17 * pulse)),
                Stroke::new(1.4, Color32::from_gray((222. - 118. * pulse) as u8)),
            ));
        }
        let name = format!("{desc} {id} · {}", state.label());
        let hit = Rect::from_center_size(center, Vec2::splat(rad * 1.7));
        let response = if inspect {
            tap(ui, hit, ("node", id), &name, true)
        } else {
            let res = ui.interact(hit, ui.id().with(("child", id)), Sense::hover());
            res.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &name));
            res
        }
        .on_hover_text(&name);
        let lit = running || response.hovered() || response.has_focus();
        let done = state == State::Complete;
        let failed = matches!(state, State::Failed(_));
        let stroke = if done { GREEN } else { WHITE };
        let fill = if flash > 0. {
            Color32::from_rgb(
                (flash * 255.) as u8,
                (flash * 38.) as u8,
                (flash * 38.) as u8,
            )
        } else if lit {
            stroke
        } else if done {
            Color32::from_rgb(0, 44, 12)
        } else {
            BLACK
        };
        p.add(Shape::convex_polygon(
            poly(rad),
            fill,
            Stroke::new(1.5, stroke),
        ));
        if rad >= 7. {
            p.text(
                center,
                Align2::CENTER_CENTER,
                id,
                mono((rad * 0.73).max(9.)),
                if lit && flash == 0. { BLACK } else { stroke },
            );
        }
        if (failed || done) && rad > 9. {
            let b = center + vec2(rad * 0.72, -rad * 0.61);
            let size = (rad * 0.315).clamp(5.3, 10.);
            p.circle_filled(b, size + 1., BLACK);
            p.circle_filled(b, size, stroke);
            if failed {
                p.text(b, Align2::CENTER_CENTER, "!", mono(size * 1.84), BLACK);
            } else {
                edge(
                    p,
                    b + vec2(-0.54, 0.) * size,
                    b + vec2(-0.14, 0.38) * size,
                    BLACK,
                    1.6,
                );
                edge(
                    p,
                    b + vec2(-0.14, 0.38) * size,
                    b + vec2(0.55, -0.41) * size,
                    BLACK,
                    1.6,
                );
            }
        }
        response.clicked()
    }
}

pub fn syntax(ui: &Ui, r: Rect, s: &str, size: f32) {
    let mut job = egui::text::LayoutJob::default();
    let mut rest = s;
    while !rest.is_empty() {
        let c = rest.as_bytes()[0];
        let n = if c.is_ascii_alphanumeric() || c == b'_' {
            rest.bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count()
        } else {
            rest.chars().next().unwrap().len_utf8()
        };
        let tok = &rest[..n];
        rest = &rest[n..];
        let col = match tok {
            "def" | "if" | "return" | "not" | "in" | "and" | "or" | "=" | "<" | ">" => PINK,
            "retry_policy" | "min" | "max" => Color32::from_rgb(255, 225, 94),
            "True" | "False" => Color32::from_rgb(89, 255, 214),
            _ if c.is_ascii_digit() => Color32::from_rgb(255, 164, 72),
            _ if c.is_ascii_alphabetic() => Color32::from_rgb(112, 220, 230),
            _ => WHITE,
        };
        job.append(tok, 0., TextFormat::simple(mono(size), col));
    }
    let g = ui.painter().layout_job(job);
    ui.painter().with_clip_rect(r).galley(
        pos2(r.left(), r.center().y - g.size().y * 0.5),
        g,
        WHITE,
    );
}
