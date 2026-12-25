//! Private child mode. No project paths, shell, directory serving or disk access.
use std::{
    io::{self, BufRead, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let size = u32::from_be_bytes(len) as usize;
    if size > 2_000_000 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut page = vec![0; size];
    input.read_exact(&mut page)?;
    drop(input);
    let socket = TcpListener::bind(("127.0.0.1", 0))?;
    let path = format!("/{}.html", lumen_engine::util::random_chars(32));
    println!("http://{}{path}", socket.local_addr()?);
    io::stdout().flush()?;
    std::thread::spawn(|| {
        let _ = io::stdin().read(&mut [0]);
        std::process::exit(0);
    });
    for client in socket.incoming() {
        let _ = respond(client?, &path, &page);
    }
    Ok(())
}

fn respond(mut client: TcpStream, path: &str, page: &[u8]) -> io::Result<()> {
    client.set_read_timeout(Some(Duration::from_secs(2)))?;
    client.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut reader = io::BufReader::new((&client).take(16384));
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(());
    }
    let mut fields = line.split_ascii_whitespace();
    let method = fields.next();
    let allowed = matches!(method, Some("GET" | "HEAD")) && fields.next() == Some(path);
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 {
            return Ok(());
        }
        if header.trim().is_empty() {
            break;
        }
    }
    if !allowed {
        return client.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    write!(
        client,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; base-uri 'none'; form-action 'none'\r\nConnection: close\r\n\r\n",
        page.len()
    )?;
    if method == Some("GET") {
        client.write_all(page)?
    }
    Ok(())
}
