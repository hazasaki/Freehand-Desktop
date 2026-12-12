use crate::UiEvent;
use std::time::{Duration, Instant};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event_loop::EventLoopWindowTarget,
    platform::windows::WindowBuilderExtWindows,
    window::{Window, WindowBuilder},
};
use wry::{WebView, WebViewBuilder};

pub struct Pet {
    _view: WebView,
    window: Window,
    pub moving: bool,
    pub next: Instant,
    step: i32,
}
impl Pet {
    pub fn new(
        target: &EventLoopWindowTarget<UiEvent>,
        proxy: tao::event_loop::EventLoopProxy<UiEvent>,
    ) -> Option<Self> {
        let window = WindowBuilder::new()
            .with_title("Freehand Companion")
            .with_inner_size(LogicalSize::new(68., 68.))
            .with_skip_taskbar(true)
            .with_transparent(true)
            .with_decorations(false)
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
            origin.y + monitor.size().height as i32 - 200,
        ));
        let html = format!(
            r#"<!doctype html><style>body{{margin:0;overflow:hidden}}button{{background:none;border:0;cursor:pointer;padding:2px}}svg{{filter:drop-shadow(0 2px 2px #0007)}}</style>
        <button aria-label="Return to Freehand" title="Open Freehand · Right-click to pause or resume" onclick="ipc.postMessage('focus')" oncontextmenu="event.preventDefault();ipc.postMessage('pause')">{}</button>
        <script>if(matchMedia('(prefers-reduced-motion: reduce)').matches)ipc.postMessage('pause')</script>"#,
            include_str!("../assets/companion.svg")
        );
        let view = WebViewBuilder::new()
            .with_transparent(true)
            .with_html(html)
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(if req.body() == "focus" {
                    UiEvent::Focus
                } else {
                    UiEvent::PausePet
                });
            })
            .build(&window)
            .ok()?;
        window.set_visible(true);
        Some(Self {
            window,
            _view: view,
            moving: true,
            next: Instant::now(),
            step: 2,
        })
    }
    pub fn tick(&mut self) {
        if Instant::now() < self.next {
            return;
        }
        self.next = Instant::now() + Duration::from_millis(40);
        if let (Some(screen), Ok(mut pos)) =
            (self.window.current_monitor(), self.window.outer_position())
        {
            let left = screen.position().x;
            let right = left
                + screen
                    .size()
                    .width
                    .saturating_sub(self.window.outer_size().width) as i32;
            if pos.x >= right {
                self.step = -2;
            } else if pos.x <= left {
                self.step = 2;
            }
            pos.x = (pos.x + self.step).clamp(left, right);
            self.window.set_outer_position(pos);
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "opens a temporary companion window on Windows"]
fn companion_moves() {
    use tao::{event_loop::EventLoopBuilder, platform::windows::EventLoopBuilderExtWindows};
    let target = EventLoopBuilder::<UiEvent>::with_user_event()
        .with_any_thread(true)
        .build();
    let mut pet = Pet::new(&target, target.create_proxy()).unwrap();
    let start = pet.window.outer_position().unwrap();
    pet.tick();
    assert_ne!(start, pet.window.outer_position().unwrap());
}
