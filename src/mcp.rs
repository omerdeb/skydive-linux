//! Minimal stdio JSON-RPC 2.0 MCP server (`skydive-linux --mcp`).

use crate::{config::Config, desktop::DesktopController};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    sync::Arc,
};

pub fn handle_jsonrpc_line(line: &str, desktop: &DesktopController, rt: &tokio::runtime::Runtime) -> Option<Value> {
    let req: Value = serde_json::from_str(line).ok()?;
    let method = req["method"].as_str()?;
    let id = req.get("id").cloned();

    // Notifications have no id and expect no reply.
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "skydive-linux",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "observe_screen",
                    "description": "Capture current desktop screenshot (JPEG base64) and active AT-SPI UI tree.",
                    "inputSchema": {"type": "object", "properties": {}}
                },
                {
                    "name": "desktop_act",
                    "description": "Perform a desktop action: click, move_mouse, drag, scroll, type_text, press_keys, window, open_app, open_url.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "action": {"type": "string"},
                            "args": {"type": "object"}
                        },
                        "required": ["action"]
                    }
                },
                {
                    "name": "task_status",
                    "description": "Return Skydive Linux runtime status and active model configuration.",
                    "inputSchema": {"type": "object", "properties": {}}
                },
                {
                    "name": "stop_task",
                    "description": "Stop any active desktop automation session.",
                    "inputSchema": {"type": "object", "properties": {}}
                }
            ]
        })),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let args = req["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            match name {
                "task_status" => {
                    let cfg = Config::load();
                    Ok(json!({
                        "content": [{
                            "type": "text",
                            "text": json!({
                                "version": env!("CARGO_PKG_VERSION"),
                                "way": desktop.name(),
                                "wayland": desktop.is_wayland(),
                                "portal_connected": desktop.is_connected(),
                                "model": cfg.model,
                                "provider": cfg.provider,
                                "mode": cfg.mode
                            }).to_string()
                        }]
                    }))
                }
                "stop_task" => Ok(json!({
                    "content": [{"type": "text", "text": "Stopped."}]
                })),
                "observe_screen" => match rt.block_on(desktop.observe(true)) {
                    Ok((frame, ui, _)) => {
                        Ok(json!({
                            "content": [
                                {"type": "text", "text": format!("{}x{}\n{}", frame.orig_w, frame.orig_h, ui)},
                                {"type": "image", "data": frame.jpeg_b64, "mimeType": "image/jpeg"}
                            ]
                        }))
                    }
                    Err(e) => Err((-32000, e)),
                },
                "desktop_act" => {
                    let action = args["action"].as_str().unwrap_or("");
                    let a = args.get("args").cloned().unwrap_or_else(|| json!({}));
                    let res = match action {
                        "click" => rt.block_on(desktop.click(
                            a["x"].as_f64().unwrap_or(500.0),
                            a["y"].as_f64().unwrap_or(500.0),
                            a["button"].as_str().unwrap_or("left"),
                            a["double"].as_bool().unwrap_or(false),
                        )).map(|_| "Clicked.".into()),
                        "move_mouse" => rt.block_on(desktop.move_mouse(
                            a["x"].as_f64().unwrap_or(500.0),
                            a["y"].as_f64().unwrap_or(500.0),
                        )).map(|_| "Moved.".into()),
                        "type_text" => rt.block_on(desktop.type_text(
                            a["text"].as_str().unwrap_or(""),
                            a["app"].as_str().unwrap_or(""),
                            false,
                        )).map(|_| "Typed.".into()),
                        "press_keys" => {
                            let keys: Vec<String> = a["keys"]
                                .as_array()
                                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                                .unwrap_or_default();
                            rt.block_on(desktop.press_keys(&keys)).map(|_| "Pressed.".into())
                        }
                        "drag" => {
                            let n = |name: &str| a[name].as_f64().unwrap_or(500.0);
                            rt.block_on(desktop.drag(n("x1"), n("y1"), n("x2"), n("y2"))).map(|_| "Dragged.".into())
                        }
                        "scroll" => {
                            let n = |name: &str| a[name].as_f64().unwrap_or(500.0);
                            let clicks = |name: &str| a[name].as_i64().unwrap_or(0).clamp(-30, 30) as i32;
                            rt.block_on(desktop.scroll(n("x"), n("y"), clicks("dx"), clicks("dy"))).map(|_| "Scrolled.".into())
                        }
                        "window" => {
                            const WORKS: [&str; 6] = ["close", "minimize", "maximize", "halfLeft", "halfRight", "showDesktop"];
                            match WORKS.into_iter().find(|w| Some(*w) == a["work"].as_str()) {
                                Some(work) => rt.block_on(desktop.window_work(work)).map(|_| "Done.".into()),
                                None => Err(format!("work: {}", WORKS.join(", "))),
                            }
                        }
                        "open_app" => desktop.open_app(a["name"].as_str().unwrap_or("")),
                        "open_url" => desktop.open_url(a["url"].as_str().unwrap_or("")),
                        other => Err(format!("Unsupported action: {other}")),
                    };
                    match res {
                        Ok(txt) => Ok(json!({"content": [{"type": "text", "text": txt}]})),
                        Err(e) => Err((-32000, e)),
                    }
                }
                other => Err((-32601, format!("Unknown tool: {other}"))),
            }
        }
        other => Err((-32601, format!("Unknown method: {other}"))),
    };

    match result {
        Ok(res) => Some(json!({"jsonrpc": "2.0", "id": id, "result": res})),
        Err((code, msg)) => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": code, "message": msg}
        })),
    }
}

pub fn run_stdio() -> Result<(), String> {
    let cfg = Config::load();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    let on_tok = Arc::new(|tok: String| {
        let mut c = Config::load();
        c.portal_restore_token = Some(tok);
        let _ = c.save();
    });
    let desktop = DesktopController::new(cfg.portal_restore_token, on_tok);
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_jsonrpc_line(&line, &desktop, &rt) {
            writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let desktop = DesktopController::new(None, Arc::new(|_| {}));

        let init = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            &desktop,
            &rt,
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "skydive-linux");

        let tools = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            &desktop,
            &rt,
        )
        .unwrap();
        let list = tools["result"]["tools"].as_array().unwrap();
        assert!(list.len() >= 4);

        let notif = handle_jsonrpc_line(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            &desktop,
            &rt,
        );
        assert!(notif.is_none());
    }
}
