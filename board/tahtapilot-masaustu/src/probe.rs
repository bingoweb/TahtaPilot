//! Read-only measurements of the classroom desktop for the lab's `probe`
//! (ROADMAP Step 5.1), moved from the old shell. No user document names.
use serde_json::{Value, json};

fn line_value<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(prefix))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn bus_names(text: &str) -> Vec<&str> {
    const PREFIXES: [&str; 6] = [
        "org.mpris.MediaPlayer2.",
        "org.cinnamon",
        "org.gnome.ScreenSaver",
        "org.freedesktop.ScreenSaver",
        "org.freedesktop.portal.",
        "org.freedesktop.Notifications",
    ];
    let mut names: Vec<_> = text
        .split('\'')
        .skip(1)
        .step_by(2)
        .filter(|name| PREFIXES.iter().any(|prefix| name.starts_with(prefix)))
        .collect();
    names.sort_unstable();
    names.truncate(60);
    names
}

fn version_info(text: &str) -> Value {
    json!({"version": line_value(text, "ProductVersion="), "build": line_value(text, "buildid=")})
}

fn limit_size(data: &mut Value) -> Result<(), &'static str> {
    const LIMIT: usize = 48 * 1024;
    const LISTS: [(&str, usize); 5] = [
        ("/apps", 400),
        ("/busNames", 60),
        ("/x11/netSupported", 120),
        ("/x11/clients", 30),
        ("/backlight", usize::MAX),
    ];
    for (path, cap) in LISTS {
        if let Some(list) = data.pointer_mut(path).and_then(Value::as_array_mut) {
            list.truncate(cap);
        }
    }
    for (path, _) in LISTS {
        while serde_json::to_vec(data).map_err(|_| "probe_failed")?.len() >= LIMIT {
            if data
                .pointer_mut(path)
                .and_then(Value::as_array_mut)
                .and_then(Vec::pop)
                .is_none()
            {
                break;
            }
        }
    }
    if serde_json::to_vec(data).map_err(|_| "probe_failed")?.len() >= LIMIT {
        return Err("probe_failed");
    }
    Ok(())
}

#[cfg(unix)]
fn executable_on_path(program: &str, path: &std::ffi::OsStr) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path).any(|dir| {
        std::fs::metadata(dir.join(program))
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    })
}

#[cfg(unix)]
fn run(program: &str, args: &[&str], timeout: std::time::Duration) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    if timeout.is_zero() {
        return None;
    }
    let deadline = Instant::now() + timeout.min(Duration::from_secs(2));
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let Some(mut pipe) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    // Drain the pipe while the child runs, retaining at most 8 KiB.
    std::thread::spawn(move || {
        let mut captured = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            match pipe.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => captured.extend_from_slice(&buffer[..n.min(8192 - captured.len())]),
                Err(_) => return,
            }
        }
        let _ = send.send(captured);
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let bytes = receive
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .ok()?;
                let value = String::from_utf8_lossy(&bytes).trim().to_owned();
                return (!value.is_empty()).then_some(value);
            }
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(
                    Duration::from_millis(20)
                        .min(deadline.saturating_duration_since(Instant::now())),
                );
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(unix)]
mod desktop {
    use super::{bus_names, executable_on_path, limit_size, line_value, run, version_info};
    use serde_json::{Value, json};
    use std::path::Path;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, GetPropertyReply};
    use x11rb::rust_connection::RustConnection;

    const MIMES: [&str; 15] = [
        "application/pdf",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.ms-powerpoint",
        "application/vnd.oasis.opendocument.presentation",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/msword",
        "application/vnd.oasis.opendocument.text",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "image/jpeg",
        "image/png",
        "video/mp4",
        "video/quicktime",
        "video/webm",
        "audio/mpeg",
        "x-scheme-handler/https",
    ];
    const TOOLS: [&str; 14] = [
        "xdg-open",
        "xdg-mime",
        "gio",
        "gdbus",
        "busctl",
        "pactl",
        "wpctl",
        "xdotool",
        "wmctrl",
        "xrandr",
        "brightnessctl",
        "soffice",
        "cinnamon-screensaver-command",
        "notify-send",
    ];

    fn left(deadline: Instant) -> Duration {
        deadline.saturating_duration_since(Instant::now())
    }

    fn available(deadline: Instant) -> bool {
        !left(deadline).is_zero()
    }

    fn command(deadline: Instant, program: &str, args: &[&str]) -> Option<String> {
        run(program, args, left(deadline))
    }

    fn dbus(deadline: Instant, bus: &str, dest: &str, path: &str, method: &str) -> Option<String> {
        command(
            deadline,
            "gdbus",
            &[
                "call",
                bus,
                "--dest",
                dest,
                "--object-path",
                path,
                "--method",
                method,
            ],
        )
    }

    fn apps(deadline: Instant) -> Option<Vec<String>> {
        if !available(deadline) {
            return None;
        }
        let mut paths = vec![
            Path::new("/usr/share/applications").to_path_buf(),
            Path::new("/usr/local/share/applications").to_path_buf(),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            paths.push(Path::new(&home).join(".local/share/applications"));
        }
        let mut names = std::collections::BTreeSet::new();
        for path in paths {
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    if !available(deadline) {
                        return None;
                    }
                    if let Ok(name) = entry.file_name().into_string()
                        && name.ends_with(".desktop")
                        && entry.path().is_file()
                    {
                        names.insert(name);
                    }
                }
            }
        }
        Some(names.into_iter().take(400).collect())
    }

    fn atom(conn: &RustConnection, name: &[u8]) -> Option<u32> {
        let id = conn.intern_atom(true, name).ok()?.reply().ok()?.atom;
        (id != 0).then_some(id)
    }

    fn property(conn: &RustConnection, window: u32, name: &[u8]) -> Option<GetPropertyReply> {
        let id = atom(conn, name)?;
        conn.get_property(false, window, id, AtomEnum::ANY, 0, 2048)
            .ok()?
            .reply()
            .ok()
    }

    fn atom_name(conn: &RustConnection, id: u32) -> Option<String> {
        let reply = conn.get_atom_name(id).ok()?.reply().ok()?;
        String::from_utf8(reply.name).ok()
    }

    fn property_ids(conn: &RustConnection, window: u32, name: &[u8]) -> Option<Vec<u32>> {
        Some(property(conn, window, name)?.value32()?.collect())
    }

    fn client_info(conn: &RustConnection, window: u32) -> Value {
        let class = property(conn, window, b"WM_CLASS").and_then(|reply| {
            let class = reply.value.split(|byte| *byte == 0).nth(1)?;
            String::from_utf8(class.to_vec())
                .ok()
                .filter(|name| !name.is_empty())
        });
        let window_type = property_ids(conn, window, b"_NET_WM_WINDOW_TYPE")
            .and_then(|ids| atom_name(conn, *ids.first()?))
            .map(|name| {
                name.strip_prefix("_NET_WM_WINDOW_TYPE_")
                    .unwrap_or(&name)
                    .to_owned()
            });
        let fullscreen = atom(conn, b"_NET_WM_STATE_FULLSCREEN").is_some_and(|id| {
            property_ids(conn, window, b"_NET_WM_STATE").is_some_and(|ids| ids.contains(&id))
        });
        json!({"class": class, "type": window_type, "fullscreen": fullscreen})
    }

    fn x11(deadline: Instant) -> Option<Value> {
        let (conn, screen_number) = x11rb::connect(None).ok()?;
        let screen = conn.setup().roots.get(screen_number)?;
        let root = screen.root;
        let wm = property_ids(&conn, root, b"_NET_SUPPORTING_WM_CHECK")
            .and_then(|ids| property(&conn, *ids.first()?, b"_NET_WM_NAME"))
            .and_then(|reply| String::from_utf8(reply.value).ok())
            .filter(|name| !name.is_empty());
        let net_supported = property_ids(&conn, root, b"_NET_SUPPORTED").map(|ids| {
            let mut names: Vec<_> = ids
                .into_iter()
                .take_while(|_| available(deadline))
                .filter_map(|id| atom_name(&conn, id))
                .collect();
            names.sort_unstable();
            names.truncate(120);
            names
        });
        let xtest = conn
            .query_extension(b"XTEST")
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.present);
        let clients = property_ids(&conn, root, b"_NET_CLIENT_LIST").map(|ids| {
            ids.into_iter()
                .take(30)
                .take_while(|_| available(deadline))
                .map(|window| client_info(&conn, window))
                .collect::<Vec<_>>()
        });
        Some(json!({
            "wm": wm, "netSupported": net_supported, "xtest": xtest,
            "screens": format!("{}x{}", screen.width_in_pixels, screen.height_in_pixels),
            "clients": clients
        }))
    }

    fn bounded_x11(deadline: Instant) -> Option<Value> {
        if !available(deadline) {
            return None;
        }
        // A stalled display server cannot hold up the probe response.
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = send.send(x11(deadline));
        });
        receive.recv_timeout(left(deadline)).ok().flatten()
    }

    fn backlight(deadline: Instant) -> Option<Vec<Value>> {
        if !available(deadline) {
            return None;
        }
        let mut items = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/sys/class/backlight") {
            for entry in entries.flatten() {
                if !available(deadline) {
                    return None;
                }
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let number = |file| {
                    std::fs::read_to_string(path.join(file))
                        .ok()
                        .and_then(|text| text.trim().parse::<u64>().ok())
                };
                items.push(json!({"name": entry.file_name().to_string_lossy(),
                    "max": number("max_brightness"), "now": number("brightness")}));
            }
        }
        Some(items)
    }

    pub(super) fn collect() -> Result<Value, &'static str> {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(15);
        let session = json!({
            "type": std::env::var("XDG_SESSION_TYPE").ok(),
            "desktop": std::env::var("XDG_CURRENT_DESKTOP").ok(),
            "sessionName": std::env::var("DESKTOP_SESSION").ok(),
            "lang": std::env::var("LANG").ok(),
        });
        let defaults: serde_json::Map<String, Value> = MIMES
            .into_iter()
            .map(|mime| {
                (
                    mime.to_owned(),
                    json!(command(deadline, "xdg-mime", &["query", "default", mime])),
                )
            })
            .collect();
        let apps = apps(deadline);
        let tools = available(deadline).then(|| {
            let path = std::env::var_os("PATH").unwrap_or_default();
            TOOLS
                .into_iter()
                .map(|name| (name.to_owned(), json!(executable_on_path(name, &path))))
                .collect::<serde_json::Map<String, Value>>()
        });
        let notify = |method| {
            dbus(
                deadline,
                "--session",
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                method,
            )
        };
        let notifications = json!({
            "server": notify("org.freedesktop.Notifications.GetServerInformation"),
            "capabilities": notify("org.freedesktop.Notifications.GetCapabilities"),
        });
        let names = dbus(
            deadline,
            "--session",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.ListNames",
        );
        let power_method = |method| {
            dbus(
                deadline,
                "--system",
                "org.freedesktop.login1",
                "/org/freedesktop/login1",
                method,
            )
        };
        let power = json!({
            "canPowerOff": power_method("org.freedesktop.login1.Manager.CanPowerOff"),
            "canReboot": power_method("org.freedesktop.login1.Manager.CanReboot"),
            "canSuspend": power_method("org.freedesktop.login1.Manager.CanSuspend"),
        });
        let info = command(deadline, "pactl", &["info"]);
        let volume = command(deadline, "pactl", &["get-sink-volume", "@DEFAULT_SINK@"]);
        let audio = json!({
            "server": info.as_deref().and_then(|text| line_value(text, "Server Name:")),
            "sink": info.as_deref().and_then(|text| line_value(text, "Default Sink:")),
            "volume": volume.as_deref().and_then(|text| text.lines().next()),
        });
        let x11 = bounded_x11(deadline);
        let backlight = backlight(deadline);
        let libreoffice = if available(deadline) {
            std::fs::read_to_string("/usr/lib/libreoffice/program/versionrc")
                .ok()
                .map(|text| version_info(&text))
        } else {
            None
        };
        let mut result = json!({
            "session": session, "defaults": defaults, "apps": apps, "tools": tools,
            "notifications": notifications, "busNames": names.as_deref().map(bus_names),
            "power": power, "audio": audio, "x11": x11, "backlight": backlight,
            "libreoffice": libreoffice, "elapsedMs": start.elapsed().as_millis(),
        });
        limit_size(&mut result)?;
        result["elapsedMs"] = json!(start.elapsed().as_millis());
        limit_size(&mut result)?;
        Ok(result)
    }
}

#[cfg(unix)]
pub fn collect() -> Result<Value, &'static str> {
    desktop::collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bus_names_filter_and_sort() {
        assert_eq!(
            bus_names(
                "(['org.other', ':1.2', 'org.mpris.MediaPlayer2.vlc', 'org.cinnamon', 'org.freedesktop.Notifications'],)"
            ),
            [
                "org.cinnamon",
                "org.freedesktop.Notifications",
                "org.mpris.MediaPlayer2.vlc"
            ]
        );
    }

    #[test]
    fn parses_audio_values() {
        let info =
            "Server String: socket\nServer Name: PulseAudio (on PipeWire)\nDefault Sink: output\n";
        assert_eq!(
            line_value(info, "Server Name:"),
            Some("PulseAudio (on PipeWire)")
        );
        assert_eq!(line_value(info, "Default Sink:"), Some("output"));
        assert_eq!(line_value(info, "Missing:"), None);
    }

    #[test]
    fn parses_libreoffice_version() {
        assert_eq!(
            version_info("[Version]\nProductVersion=25.8\nbuildid=abc\n"),
            json!({"version": "25.8", "build": "abc"})
        );
        assert_eq!(version_info(""), json!({"version": null, "build": null}));
    }

    #[cfg(unix)]
    #[test]
    fn path_requires_regular_executable_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("tp-probe-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("program");
        std::fs::write(&file, "").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!executable_on_path("program", dir.as_os_str()));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(executable_on_path("program", dir.as_os_str()));
        assert!(!executable_on_path("missing", dir.as_os_str()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn result_limits_apps_and_json_size() {
        let apps: Vec<_> = (0..500).map(|i| format!("{i:03}.desktop")).collect();
        let mut data = json!({"apps": apps});
        limit_size(&mut data).unwrap();
        assert_eq!(data["apps"].as_array().unwrap().len(), 400);
        assert!(serde_json::to_vec(&data).unwrap().len() < 48 * 1024);
        let apps: Vec<_> = (0..500)
            .map(|i| format!("{i:03}{}.desktop", "x".repeat(200)))
            .collect();
        let mut data = json!({"apps": apps});
        limit_size(&mut data).unwrap();
        assert!(serde_json::to_vec(&data).unwrap().len() < 48 * 1024);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn command_times_out() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        assert_eq!(run("sleep", &["5"], Duration::from_secs(2)), None);
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
