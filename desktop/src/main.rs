#![windows_subsystem = "windows"]
mod notify;
mod pet;
mod update;
use std::{
    env,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, Theme, UserAttentionType, WindowBuilder},
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

const NAME: &str = "Freehand Desktop";
fn wsl() -> Command {
    let system = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    let mut cmd = Command::new(system.join("System32/wsl.exe"));
    cmd.creation_flags(0x08000000)
        .args(["--distribution", "Ubuntu", "--cd", "~", "--exec"]);
    cmd
}

struct Host {
    origin: String,
    token: String,
}
impl Host {
    fn launch() -> Result<Self, &'static str> {
        let result = wsl()
            .args([
                "/bin/sh",
                "-c",
                r#"runtime="$HOME/.local/share/freehand-desktop/current"
if [ ! -x "$runtime/bin/python" ]; then runtime="$HOME/.local/share/uv/tools/freehand-ai"; fi
exec "$runtime/bin/python" -I -c "$1""#,
                "freehand-desktop",
                include_str!("bootstrap.py"),
            ])
            .output()
            .map_err(|_| "Could not open WSL. Install Ubuntu for this Windows account.")?;
        if !result.status.success() {
            return Err(
                "Freehand could not start in Ubuntu. Check ~/.freehand/web.log or run Setup again.",
            );
        }
        let host: serde_json::Value = serde_json::from_slice(&result.stdout)
            .map_err(|_| "Unexpected response from Freehand.")?;
        if host["error"] == "busy" {
            return Err(
                "An earlier version of Freehand is still running a task or terminal. Reopen Desktop when it finishes. No tasks were stopped.",
            );
        }
        if host["error"] == "upgrade" {
            return Err(
                "Swarm, Media or Studio is missing. Run Setup again or check freehand-tree doctor.",
            );
        }
        let port = host["port"]
            .as_u64()
            .filter(|p| (1..=65535).contains(p))
            .ok_or("Invalid Freehand port.")?;
        let token = host["token"]
            .as_str()
            .filter(|v| {
                v.len() >= 20
                    && v.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            })
            .ok_or("Missing Freehand session token.")?;
        Ok(Self {
            origin: format!("http://127.0.0.1:{port}"),
            token: token.into(),
        })
    }
    fn init_script(&self) -> String {
        include_str!("desktop.js")
            .replace("HOST", &serde_json::json!(self.origin).to_string())
            .replace("AUTH", &serde_json::json!(self.token).to_string())
    }
}
fn local_page(url: &str, origin: &str) -> bool {
    url.strip_prefix(origin)
        .is_some_and(|path| path == "/" || path.starts_with("/#"))
}
fn valid_session(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn session_url(origin: &str, session: Option<String>) -> String {
    match session.filter(|id| valid_session(id)) {
        Some(id) => format!("{origin}/#{id}"),
        None => format!("{origin}/"),
    }
}
fn folder_path(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    for prefix in [
        r"\\wsl.localhost\Ubuntu\",
        r"\\wsl$\Ubuntu\",
        r"UNC\wsl.localhost\Ubuntu\",
    ] {
        if let Some(relative) = path.strip_prefix(prefix) {
            return Some(format!("/{}", relative.replace('\\', "/")));
        }
    }
    let converted = wsl().args(["/usr/bin/wslpath", "-u", path]).output().ok()?;
    let value = String::from_utf8(converted.stdout).ok()?;
    (converted.status.success() && value.starts_with('/'))
        .then(|| value.trim_end_matches(['\r', '\n']).to_owned())
}
#[derive(Debug)]
enum UiEvent {
    Pet(bool),
    Interact(pet::Action),
    Theme(Option<Theme>),
    Check(bool),
    Checked(bool, Result<Option<update::Release>, &'static str>),
    Installed(bool),
    Folder,
    Focus,
    Attention,
    Notice(String, bool),
    OpenSession(String),
}
// Keep native Snap, system menus and keyboard handling. Older Windows builds
// without caption colors still get the standard light/dark title bar.
fn caption(window: &tao::window::Window, theme: Option<Theme>) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute},
    };
    window.set_theme(theme);
    // COLORREF is 0x00BBGGRR. Match --bg and --ink from FreeHand's app.css.
    let (bg, ink) = match theme {
        Some(Theme::Dark) => (0x110f0f_u32, 0xefeded_u32),
        Some(Theme::Light) => (0xffffff, 0x1b1818),
        _ => (u32::MAX, u32::MAX), // DWMWA_COLOR_DEFAULT for high contrast
    };
    let hwnd = HWND(window.hwnd() as _);
    for (attr, color) in [(DWMWA_CAPTION_COLOR, bg), (DWMWA_TEXT_COLOR, ink)] {
        // SAFETY: This is the live Tao window on its owning thread. Both attributes
        // synchronously read one COLORREF, and color lives through the call.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attr,
                std::ptr::from_ref(&color).cast(),
                size_of::<u32>() as u32,
            )
        };
    }
}
fn run() -> Result<(), &'static str> {
    let host = Host::launch()?;
    let profile = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set.")?)
        .join("FreehandDesktop/WebView2");
    std::fs::create_dir_all(&profile)
        .map_err(|_| "Could not open the Freehand Desktop profile.")?;
    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let icon = image::load_from_memory(include_bytes!("../assets/favicon.png"))
        .unwrap()
        .into_rgba8();
    let window = WindowBuilder::new()
        .with_title(NAME)
        .with_inner_size(LogicalSize::new(1350., 850.))
        .with_min_inner_size(LogicalSize::new(580., 460.))
        .with_window_icon(Icon::from_rgba(icon.into_raw(), 256, 256).ok())
        .with_background_color((15, 15, 17, 255))
        .build(&event_loop)
        .map_err(|_| "Windows could not create a window.")?;
    let mut context = WebContext::new(Some(profile));
    let proxy = event_loop.create_proxy();
    let activation = event_loop.create_proxy();
    let mut recent = std::collections::VecDeque::new();
    let origin = host.origin.clone();
    let allowed = origin.clone();
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color((15, 15, 17, 255))
        .with_initialization_script(host.init_script())
        .with_navigation_handler(move |url| local_page(&url, &allowed))
        .with_new_window_req_handler(|url, _| {
            if url.starts_with("https://") || url.starts_with("http://") {
                let _ = open::that_detached(url);
            }
            NewWindowResponse::Deny
        })
        .with_ipc_handler(move |req| {
            if !local_page(&req.uri().to_string(), &origin) {
                return;
            }
            let event = match req.body().as_str() {
                "theme:system" => UiEvent::Theme(None),
                "theme:light" => UiEvent::Theme(Some(Theme::Light)),
                "theme:dark" => UiEvent::Theme(Some(Theme::Dark)),
                "pet:on" => UiEvent::Pet(true),
                "pet:off" => UiEvent::Pet(false),
                "autoUpdate" => UiEvent::Check(true),
                "checkUpdates" => UiEvent::Check(false),
                "pickFolder" => UiEvent::Folder,
                "attention" => UiEvent::Attention,
                "focus" => UiEvent::Focus,
                body => match notify::parse(body) {
                    Some(e) => e,
                    None => return,
                },
            };
            let _ = proxy.send_event(event);
        })
        .with_url(session_url(&host.origin, env::args().nth(1)))
        .build(&window)
        .map_err(|_| "Could not start Microsoft Edge WebView2 Runtime.")?;
    let mut pet: Option<pet::Pet> = None;
    let mut checking = false;
    let handle = move |event: Event<'_, UiEvent>,
                       target: &tao::event_loop::EventLoopWindowTarget<UiEvent>,
                       flow: &mut ControlFlow| {
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if window_id == window.id() {
                    *flow = ControlFlow::Exit;
                    return;
                }
                pet = None;
                let _ = web.evaluate_script("localStorage.removeItem('fh.pet')");
            }
            Event::UserEvent(UiEvent::Pet(on)) => {
                if !on {
                    pet = None;
                } else if pet.is_none() {
                    pet = pet::Pet::new(target, activation.clone());
                    if pet.is_none() {
                        alert("Cannot open the companion window.");
                    }
                }
            }
            Event::UserEvent(UiEvent::Theme(theme)) => caption(&window, theme),
            Event::UserEvent(UiEvent::Interact(action)) => {
                if let Some(p) = &mut pet {
                    p.react(action);
                }
            }
            Event::MainEventsCleared => {
                if let Some(p) = pet.as_mut() {
                    p.tick();
                }
            }
            Event::UserEvent(UiEvent::Check(auto)) if !checking => {
                checking = true;
                let events = activation.clone();
                std::thread::spawn(move || {
                    let _ = events.send_event(UiEvent::Checked(auto, update::check()));
                });
            }
            Event::UserEvent(UiEvent::Checked(auto, result)) => {
                checking = false;
                match result {
                    Ok(Some(release)) => {
                        let consent=rfd::MessageDialog::new().set_parent(&window).set_title(NAME)
                        .set_description(format!("Download {} from hazasaki/Freehand-Desktop, verify GitHub's SHA-256 and launch Setup? This community installer is unsigned. Finish active work and close Desktop before continuing in Setup.",release.tag))
                        .set_buttons(rfd::MessageButtons::YesNo).show();
                        if consent == rfd::MessageDialogResult::Yes {
                            checking = true;
                            let events = activation.clone();
                            std::thread::spawn(move || {
                                let _ = events.send_event(UiEvent::Installed(release.install()));
                            });
                        }
                    }
                    Ok(None) if !auto => {
                        let _ = web.evaluate_script("toast('Desktop is up to date.')");
                    }
                    Err(message) if !auto => alert(message),
                    _ => {}
                }
            }
            Event::UserEvent(UiEvent::Installed(ok)) => {
                checking = false;
                if !ok {
                    alert("Could not download, verify or launch the installer. No update applied.");
                }
            }
            Event::UserEvent(UiEvent::Focus) => {
                window.set_minimized(false);
                window.set_focus();
            }
            Event::UserEvent(UiEvent::Attention) => {
                window.request_user_attention(Some(UserAttentionType::Informational))
            }
            Event::UserEvent(UiEvent::Notice(id, done)) => {
                if let Some(p) = &mut pet {
                    p.react(pet::Action::Reply(done));
                }
                match notify::show(id, done, activation.clone()) {
                    Ok(Some(note)) => {
                        if recent.len() >= 32 {
                            recent.pop_front();
                        }
                        recent.push_back(note);
                    }
                    _ => {
                        let _ = web.evaluate_script("window.onFreehandNoticeUnavailable?.()");
                    }
                }
            }
            Event::UserEvent(UiEvent::OpenSession(id)) => {
                window.set_minimized(false);
                window.set_focus();
                let _ = web.evaluate_script(&format!(
                    "window.onFreehandSession?.({})",
                    serde_json::json!(id)
                ));
            }
            Event::UserEvent(UiEvent::Folder) => {
                let selected = rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title("Freehand · Choose a Windows or WSL folder")
                    .pick_folder();
                let value = selected.as_deref().and_then(folder_path);
                if selected.is_some() && value.is_none() {
                    alert(
                        "WSL cannot access this folder. Choose a local drive or a folder in Ubuntu.",
                    );
                }
                let _ = web.evaluate_script(&format!(
                    "window.onFolderPicked?.({})",
                    serde_json::json!(value)
                ));
            }
            _ => {}
        }
        *flow = pet
            .as_ref()
            .map_or(ControlFlow::Wait, |p| ControlFlow::WaitUntil(p.next));
    };
    event_loop.run(handle);
}
fn alert(msg: &str) {
    rfd::MessageDialog::new()
        .set_title(NAME)
        .set_description(msg)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
fn main() {
    if let Err(message) = run() {
        alert(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_trusted_shell() {
        let host = "http://127.0.0.1:123";
        assert!(local_page(
            &session_url(host, Some("2026-test".into())),
            host
        ));
        for url in [
            "http://127.0.0.1:1234/",
            "http://127.0.0.1:123@other/",
            "http://127.0.0.1:123/api/preview",
            "file:///test",
        ] {
            assert!(!local_page(url, host));
        }
        assert_eq!(
            session_url(host, Some("?token=x".into())),
            format!("{host}/")
        );
    }
    #[test]
    fn ubuntu_paths() {
        assert_eq!(
            folder_path(Path::new(r"\\wsl.localhost\Ubuntu\home\me\café project")).unwrap(),
            "/home/me/café project"
        );
    }
}
