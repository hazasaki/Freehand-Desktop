use crate::UiEvent;
use std::time::{Duration, Instant};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    platform::windows::WindowBuilderExtWindows,
    window::{Window, WindowBuilder},
};
use wry::{WebView, WebViewBuilder};

#[derive(Debug, PartialEq)]
pub enum Action {
    Ready(bool),
    Stroke,
    Stay,
    Grab([u8; 2]),
    Drop,
    Reply(bool),
}
impl Action {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "reduce" | "normal" => Some(Self::Ready(s == "reduce")),
            "pet" => Some(Self::Stroke),
            "stay" => Some(Self::Stay),
            "drop" => Some(Self::Drop),
            _ if s.len() <= 48 => {
                let obj: serde_json::Value = serde_json::from_str(s).ok()?;
                let point: [u8; 2] = serde_json::from_value(obj.get("grab")?.clone()).ok()?;
                point.iter().all(|n| *n <= 120).then_some(Self::Grab(point))
            }
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone)]
enum Mood {
    Wave,
    Idle,
    Walk,
    Sleep,
    Look,
    Purr,
    Carry,
    Surprise,
    Cheer,
}
use Mood::*;
#[derive(PartialEq, Copy, Clone)]
struct Pose {
    mood: Mood,
    left: bool,
    x: i8,
    y: i8,
    pinned: bool,
}
struct Behavior {
    pose: Pose,
    until: Instant,
    quiet: Instant,
    grab: Option<[u8; 2]>,
    reduced: bool,
    walks: u32,
}
impl Behavior {
    fn new(now: Instant) -> Self {
        Self {
            pose: Pose {
                mood: Wave,
                left: false,
                x: 0,
                y: 0,
                pinned: false,
            },
            until: now + Duration::from_secs(2),
            quiet: now,
            grab: None,
            reduced: false,
            walks: 0,
        }
    }
    fn set(&mut self, mood: Mood, now: Instant, ms: u64) {
        self.pose.mood = mood;
        self.until = now + Duration::from_millis(ms);
    }
    fn react(&mut self, action: Action, now: Instant) {
        match action {
            Action::Ready(reduced) => {
                self.reduced = reduced;
                if reduced && self.pose.mood == Walk {
                    self.set(Idle, now, 3000);
                }
            }
            Action::Grab(point) => {
                self.grab = Some(point);
                self.set(Carry, now, 30000);
            }
            Action::Drop if self.grab.take().is_some() => {
                self.set(Wave, now, 1100);
            }
            Action::Stay => {
                self.pose.pinned = !self.pose.pinned;
                if self.grab.is_none() {
                    self.set(Wave, now, 1000);
                }
            }
            Action::Stroke if self.grab.is_none() => self.set(Purr, now, 1800),
            Action::Reply(ok) if self.grab.is_none() => {
                self.set(if ok { Cheer } else { Surprise }, now, 2800)
            }
            _ => return,
        }
        self.quiet = now;
    }
    // Only local distance and direction affect Inky. No cursor history or screen content.
    fn update(&mut self, now: Instant, dx: f64, dy: f64) {
        if self.grab.is_some() && now >= self.until {
            self.react(Action::Drop, now);
        }
        let near = dx.hypot(dy) < 175.;
        if near && matches!(self.pose.mood, Idle | Walk | Sleep | Look) {
            self.quiet = now;
            self.set(Look, now, 450);
        } else if now >= self.until {
            if self.pose.mood == Sleep {
                self.quiet = now;
                self.set(Wave, now, 1500);
            } else if now.duration_since(self.quiet).as_secs() >= 45 {
                self.set(Sleep, now, 26000);
            } else if self.pose.mood == Idle && !self.pose.pinned && !self.reduced {
                self.walks = self.walks.wrapping_add(1);
                self.pose.left = matches!(self.walks % 4, 2 | 3);
                self.set(Walk, now, 1400 + u64::from(self.walks % 3) * 460);
            } else {
                self.set(Idle, now, 4800 + u64::from(self.walks % 4) * 1150);
            }
        }
        let follow = self.pose.mood == Look && !self.reduced;
        self.pose.x = if follow {
            (dx / 22.).round().clamp(-3., 3.) as i8
        } else {
            0
        };
        self.pose.y = if follow {
            (dy / 26.).round().clamp(-3., 3.) as i8
        } else {
            0
        };
    }
}

pub struct Pet {
    view: WebView,
    window: Window,
    brain: Behavior,
    shown: Option<Pose>,
    pub next: Instant,
}
impl Pet {
    pub fn new(
        target: &EventLoopWindowTarget<UiEvent>,
        proxy: EventLoopProxy<UiEvent>,
    ) -> Option<Self> {
        let size = LogicalSize::new(120., 120.);
        let window = WindowBuilder::new()
            .with_title("Freehand Companion")
            .with_min_inner_size(size)
            .with_inner_size(size)
            .with_skip_taskbar(true)
            .with_transparent(true)
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_focused(false)
            .with_visible(false)
            .build(target)
            .ok()?;
        let monitor = window.primary_monitor()?;
        let origin = monitor.position();
        window.set_outer_position(PhysicalPosition::new(
            origin.x + 100,
            origin.y
                + monitor
                    .size()
                    .height
                    .saturating_sub(window.outer_size().height + 90) as i32,
        ));
        let view = WebViewBuilder::new()
            .with_transparent(true)
            .with_html(include_str!("../assets/inky.html"))
            .with_ipc_handler(move |req| {
                let event = match req.body().as_str() {
                    "focus" => UiEvent::Focus,
                    s => match Action::parse(s) {
                        Some(action) => UiEvent::Interact(action),
                        None => return,
                    },
                };
                let _ = proxy.send_event(event);
            })
            .build(&window)
            .ok()?;
        window.set_visible(true);
        let now = Instant::now();
        Some(Self {
            window,
            view,
            brain: Behavior::new(now),
            shown: None,
            next: now,
        })
    }
    pub fn react(&mut self, action: Action) {
        self.next = Instant::now();
        if matches!(action, Action::Ready(_)) {
            self.shown = None;
        }
        self.brain.react(action, self.next);
    }
    // During a drag the cursor can cross monitor boundaries. Snap inside only on release.
    fn settle(&self) {
        if let (Some(screen), Ok(mut pos)) =
            (self.window.current_monitor(), self.window.outer_position())
        {
            let origin = screen.position();
            let size = screen.size();
            let pet = self.window.outer_size();
            pos.x = pos.x.clamp(
                origin.x,
                origin.x + size.width.saturating_sub(pet.width) as i32,
            );
            pos.y = pos.y.clamp(
                origin.y,
                origin.y + size.height.saturating_sub(pet.height) as i32,
            );
            self.window.set_outer_position(pos);
        }
    }
    pub fn tick(&mut self) {
        let now = Instant::now();
        if now < self.next {
            return;
        }
        self.next = now + Duration::from_millis(160);
        let (Ok(cursor), Ok(mut pos)) =
            (self.window.cursor_position(), self.window.outer_position())
        else {
            return;
        };
        let scale = self.window.scale_factor();
        self.brain.update(
            now,
            (cursor.x - f64::from(pos.x)) / scale - 60.,
            (cursor.y - f64::from(pos.y)) / scale - 60.,
        );
        if self.shown.is_some_and(|p| p.mood == Carry) && self.brain.grab.is_none() {
            self.settle();
        }
        let pose = &mut self.brain.pose;
        if let Some([x, y]) = self.brain.grab {
            pos.x = (cursor.x - f64::from(x) * scale).round() as i32;
            pos.y = (cursor.y - f64::from(y) * scale).round() as i32;
            self.window.set_outer_position(pos);
            self.next = now + Duration::from_millis(16);
        } else if pose.mood == Walk
            && let Some(screen) = self.window.current_monitor()
        {
            let left = screen.position().x;
            let right = left
                + screen
                    .size()
                    .width
                    .saturating_sub(self.window.outer_size().width) as i32;
            if pos.x >= right {
                pose.left = true;
            } else if pos.x <= left {
                pose.left = false;
            }
            let step = (2. * scale).round() as i32;
            pos.x = (pos.x + if pose.left { -step } else { step }).clamp(left, right);
            self.window.set_outer_position(pos);
            self.next = now + Duration::from_millis(32);
        } else if pose.mood == Look {
            self.next = now + Duration::from_millis(50);
        }
        if self.shown != Some(*pose) {
            let name = format!("{:?}", pose.mood).to_lowercase();
            let _ = self.view.evaluate_script(&format!(
                "window.pose?.('{name}',{},{},{},{})",
                pose.left, pose.x, pose.y, pose.pinned
            ));
            self.shown = Some(*pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approach_nap_and_react() {
        let start = Instant::now();
        let at = |n| start + Duration::from_secs(n);
        let mut b = Behavior::new(start);
        b.update(at(3), 400., 0.);
        assert_eq!(b.pose.mood, Idle);
        b.update(at(8), 400., 0.);
        assert_eq!(b.pose.mood, Walk);
        b.update(at(9), 110., 0.);
        assert_eq!(b.pose.mood, Look);
        b.update(at(10), 400., 0.);
        b.update(at(56), 400., 0.);
        assert_eq!(b.pose.mood, Sleep);
        b.react(Action::Stroke, at(57));
        assert_eq!(b.pose.mood, Purr);
        b.react(Action::Reply(true), at(58));
        assert_eq!(b.pose.mood, Cheer);
        b.react(Action::Grab([40, 60]), at(59));
        b.react(Action::Reply(false), at(60));
        assert_eq!(b.pose.mood, Carry);
        b.update(at(90), 400., 0.);
        assert!(b.grab.is_none());
    }
    #[test]
    fn stay_and_reduced_motion_do_not_walk() {
        for action in [Action::Stay, Action::Ready(true)] {
            let start = Instant::now();
            let mut b = Behavior::new(start);
            b.react(action, start);
            for n in 0..120 {
                b.update(start + Duration::from_secs(n), 300., 0.);
                assert_ne!(b.pose.mood, Walk);
            }
        }
        assert_eq!(
            Action::parse(r#"{"grab":[60,33]}"#),
            Some(Action::Grab([60, 33]))
        );
        assert!(Action::parse(r#"{"grab":[121,0]}"#).is_none());
    }
    #[test]
    #[ignore = "Opens a temporary companion window on Windows"]
    fn companion_moves() {
        use tao::{event_loop::EventLoopBuilder, platform::windows::EventLoopBuilderExtWindows};
        let target = EventLoopBuilder::<UiEvent>::with_user_event()
            .with_any_thread(true)
            .build();
        let mut pet = Pet::new(&target, target.create_proxy()).unwrap();
        assert_eq!(pet.window.outer_size(), pet.window.inner_size());
        let start = pet.window.outer_position().unwrap();
        pet.brain.pose.mood = Walk;
        pet.tick();
        assert_ne!(start, pet.window.outer_position().unwrap());
    }
}
