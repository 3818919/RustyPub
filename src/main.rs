#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod gfx;
mod pubfile;
mod schema;

use app::{Action, Editor, SharedGraphics};
use serde::Deserialize;
use serde_json::json;
use std::borrow::Cow;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, WindowBuilder},
};
use wry::{
    http::{header, Response},
    WebViewBuilder,
};

const ICON: &[u8] = include_bytes!("../assets/rustypub.png");

#[derive(Deserialize)]
struct Message {
    request_id: u32,
    #[serde(flatten)]
    action: Action,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let icon = image::load_from_memory(ICON)?.into_rgba8();
    let (width, height) = icon.dimensions();
    let window = WindowBuilder::new()
        .with_title("RustyPub")
        .with_inner_size(LogicalSize::new(1320, 850))
        .with_min_inner_size(LogicalSize::new(940, 580))
        .with_window_icon(Some(Icon::from_rgba(icon.into_raw(), width, height)?))
        .build(&event_loop)?;

    let mut editor = Editor::new();
    let graphics = editor.graphics.clone();
    let builder = WebViewBuilder::new()
        .with_custom_protocol("rustypub".into(), move |_, request| {
            asset(request.uri().path(), &graphics)
        })
        .with_navigation_handler(|url| {
            matches!(
                url.as_str(),
                "rustypub://localhost/"
                    | "rustypub://localhost"
                    | "http://rustypub.localhost/"
                    | "http://rustypub.localhost"
                    | "about:blank"
            )
        })
        .with_ipc_handler(move |request| {
            let _ = proxy.send_event(request.into_body());
        })
        .with_url("rustypub://localhost/");
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().unwrap())?
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;

    let mut ready = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } if ready => {
                let _ = webview.evaluate_script("window.requestEditorClose()");
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(message) if message == "close" => *flow = ControlFlow::Exit,
            Event::UserEvent(message) => {
                if let Ok(message) = serde_json::from_str::<Message>(&message) {
                    ready |= matches!(message.action, Action::Init);
                    let result = match editor.act(message.action, &window) {
                        Ok(value) => json!({ "result": value }),
                        Err(error) => json!({ "error": error.to_string() }),
                    };
                    let script = format!(
                        "window.receiveEditorResponse({}, {});",
                        message.request_id, result
                    );
                    let _ = webview.evaluate_script(&script);
                }
            }
            _ => {}
        }
    })
}

fn asset(path: &str, graphics: &SharedGraphics) -> Response<Cow<'static, [u8]>> {
    let (mime, bytes) = match path {
        "/" => (
            "text/html; charset=utf-8",
            Cow::Borrowed(&include_bytes!("../ui/index.html")[..]),
        ),
        "/style.css" => (
            "text/css; charset=utf-8",
            Cow::Borrowed(&include_bytes!("../ui/style.css")[..]),
        ),
        "/editor.js" => (
            "text/javascript; charset=utf-8",
            Cow::Borrowed(&include_bytes!("../ui/editor.js")[..]),
        ),
        "/icon.png" => ("image/png", Cow::Borrowed(ICON)),
        _ => {
            let parts = path.trim_start_matches('/').split('/').collect::<Vec<_>>();
            let mut graphics = graphics.lock().unwrap();
            let png = (|| {
                let png = match parts.as_slice() {
                    ["gfx", generation, file, id]
                        if generation.parse::<u64>().ok()? == graphics.generation =>
                    {
                        graphics.png(file.parse().ok()?, id.parse().ok()?)?
                    }
                    ["walk", generation, item_type, gender, id, offhand, frame]
                        if generation.parse::<u64>().ok()? == graphics.generation =>
                    {
                        graphics.walking(
                            item_type.parse().ok()?,
                            gender.parse().ok()?,
                            id.parse().ok()?,
                            offhand.parse().ok()?,
                            frame.parse().ok()?,
                        )?
                    }
                    _ => return None,
                };
                Some(png)
            })();
            match png {
                Some(bytes) => ("image/png", Cow::Owned(bytes.to_vec())),
                None => {
                    return Response::builder()
                        .status(404)
                        .body(Cow::Borrowed(&[][..]))
                        .unwrap()
                }
            }
        }
    };
    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self'; base-uri 'none'; form-action 'none'")
        .body(bytes)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_can_distinguish_requests_from_record_ids() {
        let message: Message = serde_json::from_str(
            r#"{"request_id":12,"action":"set_number","tab":0,"id":47,"index":5,"value":1}"#,
        )
        .unwrap();
        assert_eq!(message.request_id, 12);
        assert!(matches!(message.action, Action::SetNumber { id: 47, .. }));
    }
}
