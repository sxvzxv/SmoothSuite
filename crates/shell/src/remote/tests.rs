use super::*;
#[test]
#[ignore]
fn check_interop() {
    let (tls, _) = certificate(Ipv4Addr::LOCALHOST).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let child =
        std::process::Command::new("curl.exe").args(["-ksS", "--max-time", "4", "-o", "NUL", "-w", "%{http_code}", &format!("https://{addr}/")]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let (stream, peer) = loop {
        if let Ok(pair) = listener.accept() {
            break pair;
        }
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(12));
    };
    prepare_stream(&stream).unwrap();
    let conn = rustls::ServerConnection::new(tls).unwrap();
    let result = handle(rustls::StreamOwned::new(conn, stream), false, peer.ip(), &addr.to_string(), Arc::new(Mutex::new(sample())));
    let status = child.wait_with_output().unwrap();
    result.unwrap();
    assert_eq!(status.stdout, b"200");
}
#[test]
fn phone_page_over_tls() {
    let (tls, cert) = certificate(Ipv4Addr::LOCALHOST).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert).unwrap();
    let client = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (stream, peer) = listener.accept().unwrap();
        let conn = rustls::ServerConnection::new(tls).unwrap();
        handle(rustls::StreamOwned::new(conn, stream), false, peer.ip(), &addr.to_string(), Arc::new(Mutex::new(sample()))).unwrap();
    });
    let socket = TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let conn = rustls::ClientConnection::new(Arc::new(client), addr.ip().into()).unwrap();
    let mut stream = rustls::StreamOwned::new(conn, socket);
    write!(stream, "GET / HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    stream.flush().unwrap();
    let mut out = Vec::new();
    let mut buf = [0; 4096];
    while !out.ends_with(b"</html>\n") && !out.ends_with(b"</html>") {
        let n = stream.read(&mut buf).unwrap();
        assert!(n > 0);
        out.extend_from_slice(&buf[..n]);
    }
    assert!(String::from_utf8(out).unwrap().contains("const host=false,"));
    worker.join().unwrap();
}
fn sample() -> Session {
    Session {
        host: "pc".into(),
        phone: "mobile".into(),
        offer: String::new(),
        peer: None,
        answer: String::new(),
        control: false,
        display: None,
        dragging: false,
        qr: "test-qr".into(),
        ended: false,
        last: Instant::now(),
    }
}
#[test]
fn one_phone_and_separate_pc_consent() {
    let mut s = sample();
    let ip = IpAddr::from([192, 168, 2, 3]);
    assert!(s.request(false, ip, b"bad", "/offer", "fake").is_none());
    assert!(s.request(false, ip, b"mobile", "/qr", "").is_none());
    assert!(s.request(true, ip, b"pc", "/control", "yes").is_none());
    assert!(s.request(false, ip, b"mobile", "/offer", "hello").is_some());
    assert!(s.request(false, ip, b"mobile", "/offer", "replay").is_none());
    assert_eq!(s.request(true, ip, b"pc", "/poll", "").unwrap(), "hello");
    assert!(s.request(true, ip, b"pc", "/answer", "answer").is_some());
    assert!(s.request(false, IpAddr::from([192, 168, 2, 4]), b"mobile", "/poll", "").is_none());
    assert!(s.request(true, ip, b"pc", "/input", "noop").is_none());
    assert!(s.request(false, ip, b"mobile", "/control", "yes").is_none());
    assert!(s.request(true, ip, b"pc", "/control", "99999").is_none());
    assert!(s.request(true, ip, b"pc", "/control", "0").is_some());
    assert!(s.request(false, ip, b"mobile", "/input", "noop").is_none());
    assert!(s.request(true, ip, b"pc", "/input", "noop").is_some());
    assert!(s.request(true, ip, b"pc", "/control", "no").is_some());
    assert!(s.request(true, ip, b"pc", "/input", "at click 0 0").is_none());
    assert!(s.request(true, ip, b"pc", "/end", "").is_some());
    assert!(s.request(true, ip, b"pc", "/input", "noop").is_none());
}
#[test]
fn touch_coordinates() {
    let m = [-1920, 100, 1920, 1080];
    assert_eq!(target(m, "at click 0 0"), Some(("click", -1920, 100)));
    assert_eq!(target(m, "at hold 65535 65535"), Some(("hold", -1, 1179)));
    assert_eq!(target(m, "at move 32768 32768"), Some(("move", -960, 640)));
    for v in ["at click -1 0", "at move 65536 1", "at move 1 1 extra", "at bad 0 0"] {
        assert!(target(m, v).is_none());
    }
}
#[test]
fn loopback_http() {
    for origin in ["http://untrusted.invalid", ""] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let (stream, peer) = listener.accept().unwrap();
            handle(stream, true, peer.ip(), &addr.to_string(), Arc::new(Mutex::new(sample()))).unwrap()
        });
        let mut stream = TcpStream::connect(addr).unwrap();
        let source = if origin.is_empty() { format!("http://{addr}") } else { origin.into() };
        write!(stream, "POST /qr HTTP/1.1\r\nHost: {addr}\r\nOrigin: {source}\r\nX-Session: pc\r\nContent-Length: 0\r\n\r\n").unwrap();
        let mut res = String::new();
        stream.read_to_string(&mut res).unwrap();
        worker.join().unwrap();
        assert_eq!(res.ends_with("test-qr"), origin.is_empty());
    }
}
