//! Replays pen movement from JSON into a running Android emulator as stylus input (pressure
//! included), through the emulator's gRPC `streamInputEvent` with `PenEvent`s. Start the emulator
//! with `-grpc 8554` (plain, local). No gRPC library: one HTTP/2 stream is spoken directly.
//!
//! Usage: penreplay STROKES.json [--port 8554] [--speed 1.0]
//!
//! JSON: `{"display"?: 0, "scale"?: 1, "offset"?: [x, y], "gapMs"?: 150,
//!         "strokes": [{"points": [[x, y, pressure 0..1, t ms], ...]}, ...]}`
//! x, y are display pixels (after `scale` and `offset`); t restarts at each stroke; strokes are
//! separated by `gapMs`. Every stroke ends with an explicit lift (pressure 0).
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PATH: &str = "/android.emulation.control.EmulatorController/streamInputEvent";

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
fn field_varint(out: &mut Vec<u8>, field: u32, v: u64) {
    varint(out, u64::from(field << 3));
    varint(out, v);
}
fn field_bytes(out: &mut Vec<u8>, field: u32, bytes: &[u8]) {
    varint(out, u64::from(field << 3 | 2));
    varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

/// `InputEvent { pen_event: PenEvent { events: [Pen { location: Touch {..} }], display } }`.
fn pen_message(x: i32, y: i32, pressure: i32, display: u32) -> Vec<u8> {
    let mut touch = vec![];
    field_varint(&mut touch, 1, x.max(0) as u64);
    field_varint(&mut touch, 2, y.max(0) as u64);
    field_varint(&mut touch, 4, pressure.max(0) as u64);
    field_varint(&mut touch, 7, 1); // NEVER_EXPIRE: held until the explicit lift
    let mut pen = vec![];
    field_bytes(&mut pen, 1, &touch);
    let mut pen_event = vec![];
    field_bytes(&mut pen_event, 1, &pen);
    if display > 0 {
        field_varint(&mut pen_event, 2, u64::from(display));
    }
    let mut input = vec![];
    field_bytes(&mut input, 5, &pen_event);
    // gRPC message framing: uncompressed flag, big-endian length.
    let mut framed = vec![0];
    framed.extend_from_slice(&(input.len() as u32).to_be_bytes());
    framed.extend(input);
    framed
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut f = (payload.len() as u32).to_be_bytes()[1..].to_vec();
    f.extend([kind, flags]);
    f.extend(stream.to_be_bytes());
    f.extend_from_slice(payload);
    f
}

/// HPACK literal header field without indexing, new name, no Huffman.
fn header(out: &mut Vec<u8>, name: &str, value: &str) {
    out.push(0);
    for s in [name, value] {
        assert!(s.len() < 127);
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    }
}

struct Link {
    out: TcpStream,
    /// Send windows: connection and stream 1.
    window: Arc<[AtomicI64; 2]>,
    failed: Arc<AtomicBool>,
}

impl Link {
    fn open(port: u16) -> std::io::Result<Self> {
        let mut out = TcpStream::connect(("127.0.0.1", port))?;
        out.set_nodelay(true)?;
        let mut input = out.try_clone()?;
        let window = Arc::new([AtomicI64::new(65_535), AtomicI64::new(65_535)]);
        let failed = Arc::new(AtomicBool::new(false));
        out.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")?;
        out.write_all(&frame(4, 0, 0, &[]))?;
        let mut h = vec![0x83, 0x86]; // :method POST, :scheme http (static table)
        header(&mut h, ":path", PATH);
        header(&mut h, ":authority", &format!("127.0.0.1:{port}"));
        header(&mut h, "content-type", "application/grpc");
        header(&mut h, "te", "trailers");
        out.write_all(&frame(1, 0x4, 1, &h))?;
        let (w, f) = (window.clone(), failed.clone());
        let mut reply = out.try_clone()?;
        std::thread::spawn(move || {
            let mut head = [0u8; 9];
            while input.read_exact(&mut head).is_ok() {
                let len = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
                let (kind, flags) = (head[3], head[4]);
                let stream = u32::from_be_bytes([head[5], head[6], head[7], head[8]]) & 0x7fff_ffff;
                let mut body = vec![0; len];
                if input.read_exact(&mut body).is_err() {
                    break;
                }
                match kind {
                    4 if flags & 1 == 0 => {
                        for s in body.chunks_exact(6) {
                            if u16::from_be_bytes([s[0], s[1]]) == 4 {
                                let size = u32::from_be_bytes([s[2], s[3], s[4], s[5]]) as i64;
                                w[1].fetch_add(size - 65_535, Ordering::SeqCst);
                            }
                        }
                        let _ = reply.write_all(&frame(4, 1, 0, &[]));
                    }
                    6 if flags & 1 == 0 => {
                        let _ = reply.write_all(&frame(6, 1, 0, &body));
                    }
                    8 if body.len() == 4 => {
                        let inc = (u32::from_be_bytes([body[0], body[1], body[2], body[3]]) & 0x7fff_ffff) as i64;
                        w[usize::from(stream != 0)].fetch_add(inc, Ordering::SeqCst);
                    }
                    1 if stream == 1 => {
                        // Response headers or trailers: report a gRPC error (status text is plain ASCII).
                        let text = String::from_utf8_lossy(&body);
                        if let Some(i) = text.find("grpc-message") {
                            eprintln!("emulator: {}", &text[i..]);
                        }
                    }
                    3 | 7 => {
                        eprintln!("emulator closed the stream (frame type {kind})");
                        f.store(true, Ordering::SeqCst);
                    }
                    _ => {}
                }
            }
        });
        Ok(Self { out, window, failed })
    }

    fn send(&mut self, message: &[u8]) -> std::io::Result<()> {
        let need = message.len() as i64;
        while self.window.iter().any(|w| w.load(Ordering::SeqCst) < need) {
            if self.failed.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("stream closed"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.window.iter().for_each(|w| {
            w.fetch_sub(need, Ordering::SeqCst);
        });
        self.out.write_all(&frame(0, 0, 1, message))
    }

    fn close(mut self) -> std::io::Result<()> {
        self.out.write_all(&frame(0, 1, 1, &[]))?;
        std::thread::sleep(Duration::from_millis(300));
        Ok(())
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.first().expect("usage: penreplay STROKES.json [--port 8554] [--speed 1.0]");
    let opt = |name: &str, default: f64| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map_or(default, |v| v.parse().expect("number"))
    };
    let (port, speed) = (opt("--port", 8554.) as u16, opt("--speed", 1.).max(0.01));
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(file)?).expect("JSON");
    let num = |v: &Value, d: f64| v.as_f64().unwrap_or(d);
    let display = num(&doc["display"], 0.) as u32;
    let scale = num(&doc["scale"], 1.);
    let (ox, oy) = (num(&doc["offset"][0], 0.), num(&doc["offset"][1], 0.));
    let gap = num(&doc["gapMs"], 150.);
    let strokes = doc["strokes"].as_array().expect("strokes array");

    let mut link = Link::open(port)?;
    let start = Instant::now();
    let mut base = 0.;
    for stroke in strokes {
        let points = stroke["points"].as_array().expect("points array");
        let mut last = (0, 0);
        let mut end = base;
        for p in points {
            let (x, y) = (num(&p[0], 0.) * scale + ox, num(&p[1], 0.) * scale + oy);
            let pressure = (num(&p[2], 0.5).clamp(0., 1.) * 1024.).round().max(1.) as i32;
            let at = base + num(&p[3], 0.) / speed;
            if let Some(wait) = Duration::from_secs_f64(at / 1000.).checked_sub(start.elapsed()) {
                std::thread::sleep(wait);
            }
            last = (x.round() as i32, y.round() as i32);
            link.send(&pen_message(last.0, last.1, pressure, display))?;
            end = at;
        }
        link.send(&pen_message(last.0, last.1, 0, display))?;
        base = end + gap / speed;
    }
    link.close()?;
    println!("replayed {} strokes in {:.2} s", strokes.len(), start.elapsed().as_secs_f64());
    Ok(())
}

// GLOSSARY
// PATH: gRPC method for streamed input events.
// varint / field_varint / field_bytes: protobuf wire encoding.
// pen_message: one framed InputEvent carrying a PenEvent at (x, y) with pressure 0..1024.
// frame / header: HTTP/2 frame and HPACK literal header encoding.
// Link: one HTTP/2 connection with stream 1 open; tracks send windows, answers SETTINGS and PING.
// main: reads the JSON strokes and streams them in real time (speed scales time).
