//! Explicit one-file HTTPS handoff. No remote desktop or input session.
use smooth_platform::util;
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, UdpSocket},
    sync::atomic::{AtomicBool, Ordering::SeqCst},
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::UI::WindowsAndMessaging::*,
};
static RUN: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
const LIMIT: usize = 64 * 1024 * 1024;
type R<T> = Result<T, Box<dyn std::error::Error>>;
pub fn active() -> bool {
    RUN.load(SeqCst)
}
pub fn stop() {
    STOP.store(true, SeqCst)
}
pub fn begin(send: bool) {
    if RUN.swap(true, SeqCst) {
        return;
    }
    STOP.store(false, SeqCst);
    util::thread("Smooth Transfer", move || {
        if let Err(e) = serve(send) {
            alert(&e.to_string());
        }
        RUN.store(false, SeqCst);
    });
}
fn alert(t: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(t), w!("Smooth Transfer"), MB_OK);
    }
}
fn reply(io: &mut impl Write, mime: &str, data: &[u8], name: Option<&str>) -> R<()> {
    response(io, "200 OK", mime, data, name)
}

fn response(io: &mut impl Write, status: &str, mime: &str, data: &[u8], name: Option<&str>) -> R<()> {
    let extra = name.map(|n| format!("Content-Disposition: attachment; filename=\"{n}\"\r\n")).unwrap_or_default();
    write!(
        io,
        "HTTP/1.1 {status}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'\r\nConnection: close\r\nContent-Type: {mime}\r\n{extra}Content-Length: {}\r\n\r\n",
        data.len()
    )?;
    for buf in data.chunks(65536) {
        if STOP.load(SeqCst) {
            return Err("Transfer stopped".into());
        }
        io.write_all(buf)?
    }
    io.flush()?;
    Ok(())
}
type Phone = rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>;

fn phone_reply(io: &mut Phone, status: &str, mime: &str, data: &[u8], name: Option<&str>) -> R<()> {
    response(io, status, mime, data, name)?;
    io.conn.send_close_notify();
    let _ = io.flush();
    Ok(())
}

fn phone_message(io: &mut Phone, status: &str, message: &str) {
    let _ = phone_reply(io, status, "text/plain; charset=utf-8", message.as_bytes(), None);
}

fn safe(s: &str) -> String {
    let name: String = s.rsplit(['/', '\\']).next().unwrap_or("").chars().take(120).map(|c| if c.is_ascii_alphanumeric() || " .-_".contains(c) { c } else { '_' }).collect();
    let n = name.trim_matches(['.', ' ']);
    if n.is_empty() {
        "item.bin".into()
    } else {
        n.into()
    }
}
fn part<'a>(buf: &'a [u8], boundary: &str) -> Option<(String, &'a [u8])> {
    let b = buf.strip_prefix(format!("--{boundary}\r\n").as_bytes())?;
    let i = b.windows(4).position(|s| s == b"\r\n\r\n")?;
    let name = safe(std::str::from_utf8(&b[..i]).ok()?.split_once("filename=\"")?.1.split('"').next()?);
    let data = b[i + 4..].strip_suffix(b"\r\n").unwrap_or(&b[i + 4..]).strip_suffix(format!("\r\n--{boundary}--").as_bytes())?;
    Some((name, data))
}
fn serve(send: bool) -> R<()> {
    let selected = if send {
        let Some(p) = crate::pick::select(9) else { return Ok(()) };
        let f = std::fs::File::open(&p)?;
        if !f.metadata()?.is_file() || f.metadata()?.len() > LIMIT as u64 {
            return Err("Choose one file up to 64 MB.".into());
        }
        let mut bytes = Vec::new();
        f.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT {
            return Err("File too large".into());
        }
        Some((safe(&p), bytes))
    } else {
        None
    };
    let route = UdpSocket::bind("0.0.0.0:0")?;
    route.connect("192.0.2.1:9")?;
    let IpAddr::V4(ip) = route.local_addr()?.ip() else { return Err("IPv4 required".into()) };
    if !ip.is_private() {
        return Err("Join a private home network first.".into());
    }
    let lan = TcpListener::bind((ip, 0))?;
    let local = TcpListener::bind("127.0.0.1:0")?;
    let (tls, cert) = crate::remote::certificate(ip)?;
    exchange(lan, local, tls, cert.as_ref(), selected, |page, _| util::open(page), save_received)
}

fn exchange(
    lan: TcpListener,
    local: TcpListener,
    tls: std::sync::Arc<rustls::ServerConfig>,
    cert: &[u8],
    selected: Option<(String, Vec<u8>)>,
    open: impl FnOnce(&str, &str) -> bool,
    receive: impl FnOnce(String, &[u8], IpAddr) -> R<()>,
) -> R<()> {
    let key = format!("/{}", crate::remote::token());
    let pc = format!("/{}", crate::remote::token());
    let addr = lan.local_addr()?;
    let url = format!("https://{addr}{key}");
    let qr = qrcode::QrCode::new(url.as_bytes())?.render::<qrcode::render::svg::Color>().min_dimensions(280, 280).build();
    let css = "<meta name=viewport content='width=device-width, initial-scale=1'><style>body{font:17px system-ui;background:#111318;color:#fafafa;text-align:center;margin:10vh auto;max-width:520px;padding:18px}button,input{max-width:95%;padding:14px;border-radius:12px;border:0;margin:14px;background:#a5e4ce;color:#10221e}small{overflow-wrap:anywhere;color:#aaa}svg{max-width:100%;height:auto}</style><h1>Smooth Transfer</h1>";
    let task = selected.as_ref().map_or("Send one file from your phone".into(), |(name, _)| format!("Download {name} on your phone"));
    let html = format!(
        "{css}<p>{task}</p>{}<p>Private link · 5 minutes · one transfer</p><small>Local HTTPS · self-signed certificate<br>SHA-256 {}</small>",
        &qr[qr.find("<svg").ok_or("QR failed")?..],
        fingerprint(cert.as_ref())
    );
    let form = if let Some((n, b)) = &selected {
        format!("{css}<form method=post><button>Download {n} · {} KB</button></form>", b.len().div_ceil(1024))
    } else {
        format!("{css}<p>Up to 64 MB. Approve on your PC.</p><form method=post enctype='multipart/form-data'><input type=file name=file required><button>Send to PC</button></form>")
    };
    lan.set_nonblocking(true)?;
    local.set_nonblocking(true)?;
    if !open(&format!("http://{}{pc}", local.local_addr()?), &url) {
        return Err("Could not open the pairing page".into());
    }
    let start = Instant::now();
    while !STOP.load(SeqCst) && start.elapsed() < Duration::from_secs(300) {
        if let Ok((mut s, _)) = local.accept() {
            s.set_nonblocking(false)?;
            s.set_read_timeout(Some(Duration::from_secs(2)))?;
            let mut b = [0; 2048];
            let n = s.read(&mut b).unwrap_or(0);
            if b[..n].starts_with(format!("GET {pc} HTTP/").as_bytes()) {
                let _ = reply(&mut s, "text/html; charset=utf-8", html.as_bytes(), None);
            }
        }
        if let Ok((s, peer)) = lan.accept() {
            if !matches!(peer.ip(),IpAddr::V4(a) if a.is_private() || (cfg!(test) && a.is_loopback())) {
                continue;
            }
            s.set_nonblocking(false)?;
            s.set_read_timeout(Some(Duration::from_secs(20)))?;
            s.set_write_timeout(Some(Duration::from_secs(10)))?;
            let mut io = rustls::StreamOwned::new(rustls::ServerConnection::new(tls.clone())?, s);
            let mut data = vec![];
            let mut buf = [0u8; 8192];
            let header = loop {
                if STOP.load(SeqCst) || start.elapsed() > Duration::from_secs(300) || data.len() > 16384 {
                    break None;
                }
                let n = io.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break None;
                }
                data.extend_from_slice(&buf[..n]);
                if let Some(i) = data.windows(4).position(|s| s == b"\r\n\r\n") {
                    break Some(i + 4);
                }
            };
            let Some(i) = header else { continue };
            let mut headers = [httparse::EMPTY_HEADER; 64];
            let mut req = httparse::Request::new(&mut headers);
            if !matches!(req.parse(&data), Ok(httparse::Status::Complete(_))) || req.path != Some(key.as_str()) {
                continue;
            }
            let get = |k: &str| req.headers.iter().find(|h| h.name.eq_ignore_ascii_case(k)).and_then(|h| std::str::from_utf8(h.value).ok()).unwrap_or("");
            if get("host") != addr.to_string() {
                continue;
            }
            if req.method == Some("GET") {
                let _ = phone_reply(&mut io, "200 OK", "text/html; charset=utf-8", form.as_bytes(), None);
                continue;
            }
            let origin = get("origin");
            let site = get("sec-fetch-site");
            // The private link is required. Some mobile form submissions omit Origin
            // or send an opaque origin after accepting the local certificate.
            let same_page = origin == format!("https://{addr}") || matches!(origin, "" | "null") && matches!(site, "" | "same-origin" | "none");
            if req.method != Some("POST") || !same_page || site == "cross-site" {
                phone_message(&mut io, "403 Forbidden", "Open the Smooth Transfer link directly and submit the form on that page.");
                continue;
            }
            if let Some((name, b)) = &selected {
                phone_reply(&mut io, "200 OK", "application/octet-stream", b, Some(name))?;
                crate::suite::notice("File sent".into());
                return Ok(());
            }
            let len = get("content-length").parse::<usize>().unwrap_or(0);
            if len == 0 || len > LIMIT + 4096 {
                phone_message(&mut io, "413 Content Too Large", "Choose one file up to 64 MB.");
                continue;
            }
            let Some((_, boundary)) = get("content-type").split_once("boundary=") else {
                phone_message(&mut io, "400 Bad Request", "Select one file and try again.");
                continue;
            };
            if get("expect").eq_ignore_ascii_case("100-continue") && io.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").and_then(|_| io.flush()).is_err() {
                continue;
            }
            let upload_started = Instant::now();
            let boundary = boundary.trim_matches('"').to_string();
            while data.len() < i + len {
                if STOP.load(SeqCst) {
                    return Ok(());
                }
                if upload_started.elapsed() > Duration::from_secs(180) {
                    break;
                }
                let remaining = (i + len - data.len()).min(buf.len());
                match io.read(&mut buf[..remaining]) {
                    Ok(n) if n > 0 => data.extend_from_slice(&buf[..n]),
                    _ => break,
                }
            }
            if data.len() < i + len {
                phone_message(&mut io, "408 Request Timeout", "Upload interrupted. Go back and retry while the link is active.");
                continue;
            }
            let Some((name, bytes)) = part(&data[i..i + len], &boundary) else {
                phone_message(&mut io, "400 Bad Request", "The upload could not be read. Select one file and try again.");
                continue;
            };
            if bytes.len() > LIMIT {
                phone_message(&mut io, "413 Content Too Large", "Choose one file up to 64 MB.");
                continue;
            }
            phone_message(&mut io, "202 Accepted", "Upload received. Approve it on your PC to save the file.");
            drop(io);
            return receive(name, bytes, peer.ip());
        }
        std::thread::sleep(Duration::from_millis(45));
    }
    Ok(())
}
fn save_received(name: String, bytes: &[u8], peer: IpAddr) -> R<()> {
    let dir = smooth_platform::apps::known_dir(&windows::Win32::UI::Shell::FOLDERID_Downloads).ok_or("Could not find your Downloads folder.")?;
    let ask = format!("Save {name} ({} KB) from {} in Downloads? Only accept files you trust.", bytes.len().div_ceil(1024), peer);
    if unsafe { MessageBoxW(None, &HSTRING::from(ask), w!("Smooth Transfer"), MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND) } == IDYES && !STOP.load(SeqCst) {
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}-{name}", util::now()));
        let mut out = std::fs::File::create_new(&path)?;
        out.write_all(bytes)?;
        out.sync_all()?;
        drop(out);
        let _ = std::fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
        util::reveal(&path.to_string_lossy());
        crate::suite::notice("File saved".into());
    }
    Ok(())
}

fn fingerprint(bytes: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut digest = [0u8; 32];
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut digest) }.is_err() {
        return "Unavailable".into();
    }
    digest.iter().map(|v| format!("{v:02X}")).collect::<Vec<_>>().join(":")
}
#[test]
fn file_over_tls() {
    use std::{
        net::{Ipv4Addr, TcpStream},
        sync::Arc,
        thread,
    };
    let ip = Ipv4Addr::LOCALHOST;
    let (tls, cert) = crate::remote::certificate(ip).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.clone()).unwrap();
    let client =
        Arc::new(rustls::ClientConfig::builder_with_provider(crate::remote::tls_provider()).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth());
    let lan = TcpListener::bind((ip, 0)).unwrap();
    let addr = lan.local_addr().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let task = thread::spawn(move || {
        exchange(lan, TcpListener::bind((ip, 0)).unwrap(), tls, cert.as_ref(), Some(("test.bin".into(), vec![69; 123456])), |_, url| tx.send(url.to_owned()).is_ok(), |_, _, _| unreachable!()).unwrap()
    });
    let url = rx.recv_timeout(Duration::from_secs(4)).unwrap();
    let path = url.strip_prefix(&format!("https://{addr}")).unwrap();
    for method in ["GET", "POST"] {
        let sock = TcpStream::connect(addr).unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        let mut io = rustls::StreamOwned::new(rustls::ClientConnection::new(client.clone(), addr.ip().into()).unwrap(), sock);
        write!(io, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: https://{addr}\r\nContent-Length: 0\r\n\r\n").unwrap();
        let mut reader = std::io::BufReader::new(io);
        use std::io::BufRead;
        let mut n = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(v) = line.strip_prefix("Content-Length: ") {
                n = v.trim().parse::<usize>().unwrap()
            }
        }
        let mut data = vec![0; n];
        reader.read_exact(&mut data).unwrap();
        if method == "POST" {
            assert_eq!(data, vec![69; 123456])
        } else {
            assert!(String::from_utf8(data).unwrap().contains("test.bin"))
        }
    }
    task.join().unwrap();
}
#[test]
fn phone_upload_is_acknowledged_before_pc_approval() {
    use std::{
        io::BufRead,
        net::{Ipv4Addr, TcpStream},
        sync::{mpsc, Arc},
        thread,
    };
    let ip = Ipv4Addr::LOCALHOST;
    let (tls, cert) = crate::remote::certificate(ip).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.clone()).unwrap();
    let client =
        Arc::new(rustls::ClientConfig::builder_with_provider(crate::remote::tls_provider()).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth());
    let lan = TcpListener::bind((ip, 0)).unwrap();
    let addr = lan.local_addr().unwrap();
    let (link_tx, link_rx) = mpsc::channel();
    let (permit_tx, permit_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        exchange(
            lan,
            TcpListener::bind((ip, 0)).unwrap(),
            tls,
            cert.as_ref(),
            None,
            |_, link| link_tx.send(link.to_owned()).is_ok(),
            |name, bytes, _| {
                assert_eq!(name, "phone.txt");
                assert_eq!(bytes, b"from phone");
                permit_rx.recv_timeout(Duration::from_secs(5))?;
                Ok(())
            },
        )
        .unwrap();
    });
    let link = link_rx.recv_timeout(Duration::from_secs(4)).unwrap();
    let path = link.strip_prefix(&format!("https://{addr}")).unwrap();
    let socket = TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    let tls = rustls::StreamOwned::new(rustls::ClientConnection::new(client, addr.ip().into()).unwrap(), socket);
    let mut reader = std::io::BufReader::new(tls);
    let body = b"--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"phone.txt\"\r\n\r\nfrom phone\r\n--x--\r\n";
    write!(
        reader.get_mut(),
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nSec-Fetch-Site: same-origin\r\nExpect: 100-continue\r\nContent-Type: multipart/form-data; boundary=x\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line, "HTTP/1.1 100 Continue\r\n");
    line.clear();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line, "\r\n");
    reader.get_mut().write_all(body).unwrap();
    let mut response = String::new();
    reader.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 202 Accepted\r\n"));
    assert!(response.ends_with("Approve it on your PC to save the file."));
    permit_tx.send(()).unwrap();
    server.join().unwrap();
}

#[test]
fn uploads() {
    let (name, b) = part(b"--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"../test.txt\"\r\n\r\na\0b\r\n--x--\r\n", "x").unwrap();
    assert_eq!(name, "test.txt");
    assert_eq!(b, b"a\0b");
}
