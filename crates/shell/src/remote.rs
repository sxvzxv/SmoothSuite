//! One attended session. Only SDP crosses the LAN listener. Input is accepted
//! from the local sharing tab after the user selects an entire monitor.
use std::{
    io::{Read, Write},
    net::*,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::core::HSTRING;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
#[cfg(test)]
mod tests;
static ON: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
pub fn active() -> bool {
    ON.load(SeqCst)
}
pub fn toggle() {
    if ON.swap(true, SeqCst) {
        STOP.store(true, SeqCst);
        return;
    }
    STOP.store(false, SeqCst);
    thread::spawn(|| {
        let result = serve();
        ON.store(false, SeqCst);
        if let Err(e) = result {
            unsafe {
                MessageBoxW(None, &HSTRING::from(e.to_string()), &HSTRING::from("Smooth Remote"), MB_ICONWARNING);
            }
        }
    });
}
pub(crate) fn token() -> String {
    let mut b = [0; 24];
    getrandom::fill(&mut b).unwrap();
    b.iter().map(|v| format!("{v:02x}")).collect()
}
struct Session {
    host: String,
    phone: String,
    qr: String,
    offer: String,
    answer: String,
    peer: Option<IpAddr>,
    dragging: bool,
    control: bool,
    display: Option<[i32; 4]>,
    ended: bool,
    last: Instant,
}
type Res<T> = Result<T, Box<dyn std::error::Error>>;
fn serve() -> Res<()> {
    let route = UdpSocket::bind("0.0.0.0:0")?;
    route.connect("192.0.2.1:9")?; // route lookup only
    let IpAddr::V4(ip) = route.local_addr()?.ip() else { return Err("No IPv4 network".into()) };
    if !ip.is_private() {
        return Err("Connect to a private home network first.".into());
    }
    let local = TcpListener::bind("127.0.0.1:0")?;
    let lan = TcpListener::bind((ip, 0))?;
    let (tls, _) = certificate(ip)?;
    run(local, lan, tls)
}
#[expect(deprecated, reason = "Keep the existing ring backend on Windows GNU and MSVC. It lacks post-quantum key exchange.")]
pub(crate) fn tls_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

pub(crate) fn certificate(ip: Ipv4Addr) -> Res<(Arc<rustls::ServerConfig>, rustls::pki_types::CertificateDer<'static>)> {
    let cert = rcgen::generate_simple_self_signed(vec![ip.to_string()])?;
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der());
    let tls =
        Arc::new(rustls::ServerConfig::builder_with_provider(tls_provider()).with_safe_default_protocol_versions()?.with_no_client_auth().with_single_cert(vec![cert.cert.der().clone()], key.into())?);
    Ok((tls, cert.cert.der().clone()))
}
fn run(local: TcpListener, lan: TcpListener, tls: Arc<rustls::ServerConfig>) -> Res<()> {
    let IpAddr::V4(ip) = lan.local_addr()?.ip() else { return Err("IPv4 required".into()) };
    let host = token();
    let phone = token();
    let link = format!("https://{}/#{phone}", lan.local_addr()?);
    let qr = qrcode::QrCode::new(link.as_bytes())?.render::<qrcode::render::svg::Color>().min_dimensions(250, 250).build();
    let qr = qr[qr.find("<svg").ok_or("QR error")?..].to_owned();
    let url = format!("http://{}/#{host}", local.local_addr()?);
    let state =
        Arc::new(Mutex::new(Session { host, phone, qr, offer: String::new(), answer: String::new(), peer: None, dragging: false, control: false, display: None, ended: false, last: Instant::now() }));
    local.set_nonblocking(true)?;
    lan.set_nonblocking(true)?;
    if !smooth_platform::util::open(&url) {
        return Err("Could not launch your browser".into());
    }
    let start = Instant::now();
    loop {
        {
            let s = state.lock().unwrap();
            if STOP.load(SeqCst)
                || s.ended
                || s.last.elapsed().as_secs() > 35
                || start.elapsed().as_secs() > if s.answer.is_empty() { 180 } else { 3600 }
                || unsafe { GetAsyncKeyState(VK_F8.0 as i32) } < 0
            {
                break;
            }
        }
        for (l, pc) in [(&local, true), (&lan, false)] {
            if Arc::strong_count(&state) > 12 {
                continue;
            }
            if let Ok((stream, peer)) = l.accept() {
                if !pc && !matches!(peer.ip(), IpAddr::V4(a) if a.is_private()&&a.octets()[..3]==ip.octets()[..3]) {
                    continue;
                }
                if prepare_stream(&stream).is_err() {
                    continue;
                }
                let authority = l.local_addr()?.to_string();
                let state = state.clone();
                let tls = tls.clone();
                thread::spawn(move || {
                    if pc {
                        let _ = handle(stream, true, peer.ip(), &authority, state);
                    } else if let Ok(conn) = rustls::ServerConnection::new(tls) {
                        let _ = handle(rustls::StreamOwned::new(conn, stream), false, peer.ip(), &authority, state);
                    }
                });
            }
        }
        thread::sleep(Duration::from_millis(12));
    }
    let mut s = state.lock().unwrap();
    s.ended = true;
    s.release();
    Ok(())
}
// Windows accepted sockets inherit nonblocking mode. Workers must wait for
// fragmented requests and the next TLS flight, with bounded I/O timeouts.
fn prepare_stream(stream: &TcpStream) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(8)))?;
    stream.set_write_timeout(Some(Duration::from_secs(8)))
}
fn handle(mut io: impl Read + Write, pc: bool, ip: IpAddr, authority: &str, state: Arc<Mutex<Session>>) -> Res<()> {
    let mut data = Vec::new();
    let mut buf = [0; 4096];
    let mut read = |data: &mut Vec<u8>| -> Res<()> {
        let n = io.read(&mut buf)?;
        if n == 0 || data.len() > 73728 {
            return Err("invalid request".into());
        }
        data.extend_from_slice(&buf[..n]);
        Ok(())
    };
    while !data.windows(4).any(|x| x == b"\r\n\r\n") {
        read(&mut data)?;
        if data.len() > 16384 {
            return Ok(());
        }
    }
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(n) = req.parse(&data)? else { return Ok(()) };
    let header = |key: &str| req.headers.iter().find(|h| h.name.eq_ignore_ascii_case(key)).map(|h| h.value).unwrap_or_default();
    if header("host") != authority.as_bytes() {
        return Ok(());
    }
    let path = req.path.unwrap_or_default().to_owned();
    let (mime, body) = if req.method == Some("GET") && path == "/" {
        ("text/html", include_str!("remote.html").replace("IS_HOST", if pc { "true" } else { "false" }))
    } else {
        let scheme = if pc { "http" } else { "https" };
        if req.method != Some("POST") || header("origin") != format!("{scheme}://{authority}").as_bytes() {
            return Ok(());
        }
        let auth = header("x-session").to_vec();
        let len = std::str::from_utf8(header("content-length"))?.parse::<usize>()?;
        if len > 65536 {
            return Ok(());
        }
        while data.len() < n + len {
            read(&mut data)?
        }
        let value = std::str::from_utf8(&data[n..n + len])?;
        let mut s = state.lock().unwrap();
        let result = s.request(pc, ip, &auth, &path, value).ok_or("denied")?;
        ("text/plain", result)
    };
    write!(io,"HTTP/1.1 200 OK\r\nContent-Type: {mime}; charset=utf-8\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; media-src blob:; object-src 'none'; frame-ancestors 'none'\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len())?;
    io.flush()?;
    Ok(())
}
impl Session {
    fn release(&mut self) {
        if self.dragging {
            input("release");
            self.dragging = false;
        }
    }
    fn request(&mut self, pc: bool, ip: IpAddr, auth: &[u8], path: &str, value: &str) -> Option<String> {
        if self.ended || auth != if pc { self.host.as_bytes() } else { self.phone.as_bytes() } {
            return None;
        }
        if pc {
            self.last = Instant::now()
        }
        match (pc, path) {
            (true, "/qr") => return Some(self.qr.clone()),
            (true, "/monitors") => {
                return Some(
                    serde_json::to_string(
                        &smooth_platform::util::monitors().into_iter().map(|m| format!("{} · {} × {} ({}, {})", if m.primary { "Primary" } else { "Display" }, m.w, m.h, m.x, m.y)).collect::<Vec<_>>(),
                    )
                    .ok()?,
                )
            }
            (false, "/offer") if self.peer.is_none() && !value.is_empty() => {
                self.peer = Some(ip);
                self.offer = value.into()
            }
            (true, "/poll") => return Some(self.offer.clone()),
            (true, "/answer") if self.peer.is_some() && self.answer.is_empty() => self.answer = value.into(),
            (false, "/poll") if self.peer == Some(ip) => return Some(self.answer.clone()),
            (true, "/control") if !self.answer.is_empty() => {
                self.release();
                self.control = false;
                self.display = None;
                if value != "no" {
                    let index = value.parse::<usize>().ok()?;
                    let monitors = smooth_platform::util::monitors();
                    let m = monitors.get(index)?;
                    self.display = Some([m.x, m.y, m.w, m.h]);
                    self.control = true;
                }
            }
            (true, "/input") if self.control => match value {
                v if v.starts_with("at ") => {
                    let (action, x, y) = target(self.display?, v)?;
                    if unsafe { SetCursorPos(x, y) }.is_err() {
                        self.release();
                        return Some(String::new());
                    }
                    match action {
                        "hold" if !self.dragging => {
                            self.dragging = true;
                            input("hold")
                        }
                        "release" => self.release(),
                        "click" | "right" | "up" | "down" if !self.dragging => input(action),
                        _ => {}
                    }
                }
                "hold" if !self.dragging => {
                    self.dragging = true;
                    input(value)
                }
                "release" => self.release(),
                "hold" => {}
                _ => input(value),
            },
            (true, "/end") => self.ended = true,
            _ => return None,
        }
        Some(String::new())
    }
}
fn target([left, top, w, h]: [i32; 4], v: &str) -> Option<(&str, i32, i32)> {
    let mut words = v.strip_prefix("at ")?.split_ascii_whitespace();
    let action = words.next()?;
    if !matches!(action, "click" | "right" | "hold" | "move" | "release" | "up" | "down") {
        return None;
    }
    let axis = |s: &str, start: i32, len: i32| {
        let n = s.parse::<u16>().ok()?;
        if len < 1 {
            return None;
        }
        start.checked_add(((i64::from(n) * i64::from(len - 1) + 32767) / 65535) as i32)
    };
    let x = axis(words.next()?, left, w)?;
    let y = axis(words.next()?, top, h)?;
    words.next().is_none().then_some((action, x, y))
}
fn input(v: &str) {
    let mut events = Vec::new();
    let mouse = |flags, dx, dy, data| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dx, dy, mouseData: data, ..Default::default() } } };
    let key = |vk, scan, flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, ..Default::default() } } };
    match v {
        "click" | "right" => {
            let (a, b) = if v == "click" { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) } else { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) };
            events.extend([mouse(a, 0, 0, 0), mouse(b, 0, 0, 0)])
        }
        "up" | "down" => events.push(mouse(MOUSEEVENTF_WHEEL, 0, 0, if v == "up" { 120 } else { (-120i32) as u32 })),
        "hold" | "release" => events.push(mouse(if v == "hold" { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }, 0, 0, 0)),
        "quieter" | "louder" | "play" | "next" => {
            let vk = match v {
                "louder" => VK_VOLUME_UP,
                "quieter" => VK_VOLUME_DOWN,
                "play" => VK_MEDIA_PLAY_PAUSE,
                _ => VK_MEDIA_NEXT_TRACK,
            };
            events.extend([key(vk, 0, Default::default()), key(vk, 0, KEYEVENTF_KEYUP)])
        }
        "enter" | "back" => {
            let vk = if v == "enter" { VK_RETURN } else { VK_BACK };
            events.extend([key(vk, 0, Default::default()), key(vk, 0, KEYEVENTF_KEYUP)])
        }
        _ if v.starts_with("text ") => {
            for u in v[5..].chars().filter(|c| !c.is_control()).take(256).flat_map(|c| c.encode_utf16(&mut [0; 2]).to_vec()) {
                events.extend([key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE), key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)])
            }
        }
        _ => {
            if let Some((x, y)) = v.strip_prefix("move ").and_then(|m| m.split_once(' ')) {
                if let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>()) {
                    events.push(mouse(MOUSEEVENTF_MOVE, x.clamp(-100, 100), y.clamp(-100, 100), 0))
                }
            }
        }
    }
    if !events.is_empty() {
        unsafe {
            SendInput(&events, size_of::<INPUT>() as i32);
        }
    }
}
