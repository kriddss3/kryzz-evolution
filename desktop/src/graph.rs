//! The CLI owns primary facts. A future engine with a child-event stream can
//! feed reconcile() snapshots of (stable id, parent stage, state). A role
//! preset, review, or successful check never creates an extra agent.
use crate::bridge::{Phase, Snapshot};
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum State {
    #[default]
    Waiting,
    Running,
    Complete,
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Check,
    Gate,
    Operation,
    Agent,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::Running => "Running",
            Self::Complete => "Complete",
            Self::Failed(Failure::Check) => "Check failed",
            Self::Failed(Failure::Gate) => "Gate failed",
            Self::Failed(Failure::Operation) => "CLI error",
            Self::Failed(Failure::Agent) => "Agent error",
        }
    }
}

pub fn stages(s: &Snapshot) -> [State; 3] {
    let build = match s.run["passed"].as_bool() {
        Some(true) => State::Complete,
        Some(false) => State::Failed(Failure::Check),
        None => State::Waiting,
    };
    let critique = if s.proposal.is_object() {
        State::Complete
    } else {
        State::Waiting
    };
    let gate = match s.state() {
        "eligible" | "approved" if !s.pairs().is_empty() => State::Complete,
        "rejected"
            if s.proposal["reason"]
                .as_str()
                .is_some_and(|r| r.ends_with(" gate")) =>
        {
            State::Failed(Failure::Gate)
        }
        _ => State::Waiting,
    };
    [build, critique, gate]
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Status {
    pub state: State,
    failed_at: Option<Instant>,
}
impl Status {
    pub fn set(&mut self, new: State, now: Instant, motion: bool) {
        if !motion {
            self.failed_at = None;
        }
        if new == self.state {
            return;
        }
        // A single monotonic impulse per transition. Repainting, reordering
        // or re-reading the same failed status cannot renew it.
        self.failed_at =
            (motion && matches!(new, State::Failed(_)) && !matches!(self.state, State::Failed(_)))
                .then_some(now);
        self.state = new;
    }
    pub fn flash(&mut self, now: Instant, reduced: bool) -> f32 {
        if let Some(start) = self.failed_at {
            let t = now.saturating_duration_since(start).as_secs_f32() / 0.32;
            if !reduced && t < 1. {
                return (1. - t).powi(2);
            }
            self.failed_at = None;
        }
        0.
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}
impl Slot {
    fn new(x: f32, y: f32, radius: f32) -> Self {
        Self { x, y, radius }
    }
    fn tween(self, b: Self, t: f32) -> Self {
        Self::new(
            self.x + (b.x - self.x) * t,
            self.y + (b.y - self.y) * t,
            self.radius + (b.radius - self.radius) * t,
        )
    }
    fn seed(self) -> Self {
        Self { radius: 0., ..self }
    }
}
#[derive(Debug)]
struct Motion {
    from: Slot,
    to: Slot,
    since: Instant,
}
impl Motion {
    fn at(&self, now: Instant) -> Slot {
        let t = (now.saturating_duration_since(self.since).as_secs_f32() / 0.38).min(1.);
        if t == 1. {
            self.to
        } else {
            self.from.tween(self.to, t * t * (3. - 2. * t))
        }
    }
    fn aim(&mut self, to: Slot, now: Instant, reduced: bool) {
        if reduced {
            self.from = to;
            self.to = to;
        } else if self.to != to {
            self.from = self.at(now);
            self.to = to;
            self.since = now;
        }
    }
}

pub struct Agent {
    pub id: String,
    pub parent: Phase,
    pub state: State,
}
struct Child {
    parent: Phase,
    motion: Motion,
    status: Status,
}
pub struct Node {
    pub id: String,
    pub parent: Phase,
    pub slot: Slot,
    pub status: Status,
}
pub struct Frame {
    pub stages: [Slot; 3],
    pub children: Vec<Node>,
    pub moving: bool,
}
pub struct Graph {
    stages: [Motion; 3],
    children: BTreeMap<String, Child>,
    pub preview: Option<usize>,
    pub synthetic: bool,
    demonstration_error: Option<Instant>,
}
const NORMAL: [Slot; 3] = [
    Slot {
        x: 0.50,
        y: 0.226,
        radius: 32.,
    },
    Slot {
        x: 0.28,
        y: 0.796,
        radius: 32.,
    },
    Slot {
        x: 0.72,
        y: 0.796,
        radius: 32.,
    },
];
impl Default for Graph {
    fn default() -> Self {
        Self {
            stages: NORMAL.map(|p| Motion {
                from: p,
                to: p,
                since: Instant::now(),
            }),
            children: BTreeMap::new(),
            preview: None,
            synthetic: false,
            demonstration_error: None,
        }
    }
}

impl Graph {
    // Child IDs are opaque engine identifiers. Place siblings in stable
    // lexical order, independent of the order of events in a snapshot.
    pub fn reconcile(&mut self, agents: Vec<Agent>, now: Instant, reduced: bool) {
        let wanted: BTreeMap<_, _> = agents
            .into_iter()
            .map(|a| (a.id, (a.parent, a.state)))
            .collect();
        let count = wanted.len();
        let rows = count.div_ceil(5).max(1);
        let base = if count == 0 {
            NORMAL
        } else {
            [
                Slot::new(0.5, 0.18, 25.),
                Slot::new(0.31, 0.515, 25.),
                Slot::new(0.69, 0.515, 25.),
            ]
        };
        for (i, m) in self.stages.iter_mut().enumerate() {
            m.aim(base[i], now, reduced);
        }
        for (id, c) in &mut self.children {
            if !wanted.contains_key(id) {
                c.motion.aim(base[c.parent as usize].seed(), now, reduced);
            }
        }
        for (idx, (id, (parent, state))) in wanted.into_iter().enumerate() {
            let row = idx / 5;
            let cols = (count - row * 5).min(5);
            let seed = self.stages[parent as usize].at(now).seed();
            let to = Slot::new(
                0.5 + ((idx % 5) as f32 - (cols - 1) as f32 / 2.) * 0.184,
                0.675 + 0.305 * (row as f32 + 0.5) / rows as f32,
                (29. / rows as f32).min(20.),
            );
            let c = self.children.entry(id).or_insert_with(|| Child {
                parent,
                motion: Motion {
                    from: seed,
                    to: seed,
                    since: now,
                },
                status: Status::default(),
            });
            c.parent = parent;
            c.motion.aim(to, now, reduced);
            c.status.set(state, now, !reduced);
        }
    }

    /// This is the only source of children for v0.2 and v0.3 and is
    /// explicitly opt-in. It never changes live stage results or receipts.
    pub fn demo(&mut self, n: Option<usize>, now: Instant, reduced: bool) {
        if n == self.preview {
            return;
        }
        self.synthetic = true;
        self.preview = n;
        // Show the synthetic error once the hexagon is visible. The live
        // engine path never schedules or manufactures an outcome.
        self.demonstration_error =
            (n == Some(5) && !reduced).then_some(now + std::time::Duration::from_millis(425));
        let children = (0..n.unwrap_or(0))
            .map(|i| Agent {
                id: format!("A{}", i + 1),
                parent: if i < 2 {
                    Phase::Critique
                } else if i == 2 {
                    Phase::Build
                } else {
                    Phase::Verify
                },
                state: match i {
                    2 if !reduced => State::Running,
                    2 => State::Failed(Failure::Agent),
                    3 => State::Running,
                    _ => State::Complete,
                },
            })
            .collect();
        self.reconcile(children, now, reduced);
    }
    pub fn frame(&mut self, now: Instant, reduced: bool) -> Frame {
        if self
            .demonstration_error
            .is_some_and(|t| reduced || now >= t)
        {
            self.demonstration_error = None;
            if let Some(c) = self.children.get_mut("A3") {
                c.status.set(State::Failed(Failure::Agent), now, !reduced);
            }
        }
        let mut moving = self.demonstration_error.is_some();
        let mut sample = |m: &mut Motion| {
            if reduced {
                m.aim(m.to, now, true)
            }
            let point = m.at(now);
            moving |= point != m.to;
            point
        };
        let stages = self.stages.each_mut().map(&mut sample);
        let mut children = Vec::with_capacity(self.children.len());
        self.children.retain(|id, c| {
            let slot = sample(&mut c.motion);
            if slot.radius == 0. && c.motion.to.radius == 0. {
                return false;
            }
            if reduced {
                c.status.failed_at = None;
            }
            children.push(Node {
                id: id.clone(),
                parent: c.parent,
                slot,
                status: c.status,
            });
            true
        });
        if self.preview.is_none() && children.is_empty() {
            self.synthetic = false;
        }
        Frame {
            stages,
            children,
            moving,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;
    #[test]
    fn demo_expands_retracts_and_preserves_identity() {
        let now = Instant::now();
        let mut g = Graph::default();
        let tick = |ms| now + Duration::from_millis(ms);
        g.demo(Some(0), now, false);
        assert_eq!(g.frame(now, false).stages, NORMAL);
        g.demo(Some(1), now, false);
        let one = g.frame(tick(400), false);
        assert_eq!(one.children.len(), 1);
        g.demo(Some(5), tick(401), false);
        let initial = g.frame(tick(401), false);
        assert_eq!(initial.children[0].slot, one.children[0].slot);
        let mid = g.frame(tick(580), false);
        assert!(mid.moving && mid.children[0].slot.x < one.children[0].slot.x);
        let expanded = g.frame(tick(900), false);
        assert_eq!(expanded.children.len(), 5);
        assert!(expanded.children.iter().all(|c| c.slot.radius == 20.));
        assert_eq!(
            expanded.children[2].status.state,
            State::Failed(Failure::Agent)
        );
        g.demo(Some(0), tick(910), false);
        assert!(g.frame(tick(980), false).moving);
        let empty = g.frame(tick(1500), false);
        assert_eq!(empty.stages, NORMAL);
        assert!(empty.children.is_empty() && !empty.moving);
        g.demo(Some(5), tick(1600), true);
        assert!(!g.frame(tick(1600), false).moving);
        g.demo(None, tick(1601), true);
        assert!(g.frame(tick(1601), true).children.is_empty());
    }
    #[test]
    fn reorder_mid_flight_and_repeat_never_restart_a_failure() {
        let mut g = Graph::default();
        let now = Instant::now();
        let tick = |ms| now + Duration::from_millis(ms);
        let child = |key: &str, state| Agent {
            id: key.into(),
            parent: Phase::Build,
            state,
        };
        g.reconcile(
            vec![child("Z", State::Running), child("M", State::Complete)],
            now,
            false,
        );
        let before = g.frame(tick(160), false);
        g.reconcile(
            vec![
                child("M", State::Complete),
                child("Z", State::Failed(Failure::Agent)),
            ],
            tick(160),
            false,
        );
        let after = g.frame(tick(160), false);
        assert_eq!(before.children[1].id, after.children[1].id);
        assert_eq!(before.children[1].slot, after.children[1].slot);
        assert!(!g.synthetic);
        g.reconcile(
            vec![child("Z", State::Failed(Failure::Agent))],
            tick(190),
            false,
        );
        let mut n = g.frame(tick(600), false);
        assert_eq!(n.children.len(), 1);
        assert_eq!(n.children[0].status.flash(tick(600), false), 0.);
        assert_eq!(n.children[0].status.state, State::Failed(Failure::Agent));
    }
    #[test]
    fn one_flash_per_failure_no_flash_after_reload_or_reduced_motion() {
        let now = Instant::now();
        let mut s = Status::default();
        let error = State::Failed(Failure::Check);
        s.set(error, now, false);
        assert_eq!(s.flash(now, false), 0.);
        s.set(State::Running, now, true);
        s.set(error, now, true);
        assert_eq!(s.flash(now, false), 1.);
        let mid = now + Duration::from_millis(160);
        s.set(error, mid, true);
        assert!((s.flash(mid, false) - 0.25).abs() < 0.001);
        let end = now + Duration::from_millis(350);
        s.set(error, end, true);
        assert_eq!(s.flash(end, false), 0.);
        assert_eq!(s.state, error);
        s.set(State::Running, end, true);
        s.set(error, end, true);
        assert_eq!(s.flash(end, true), 0.);
        assert_eq!(s.flash(end, false), 0.);
    }
    #[test]
    fn verifier_and_operator_rejections_are_distinct() {
        let mut s = Snapshot {
            proposal: json!({"state":"rejected","reason":"operator"}),
            run: json!({"passed":false}),
            ..Default::default()
        };
        assert_eq!(
            stages(&s),
            [
                State::Failed(Failure::Check),
                State::Complete,
                State::Waiting
            ]
        );
        s.proposal["reason"] = json!("training gate");
        assert_eq!(stages(&s)[2], State::Failed(Failure::Gate));
    }
}
