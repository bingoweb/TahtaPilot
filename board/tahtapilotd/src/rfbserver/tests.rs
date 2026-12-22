use std::sync::{Arc, Mutex};

use tokio::io::DuplexStream;

use super::*;

/// A screen of one colour that tests repaint, and what was done to it.
#[derive(Clone)]
struct Fake {
    state: Arc<Mutex<State>>,
}

struct State {
    w: u16,
    h: u16,
    pixels: Vec<u32>,
    pointers: Vec<(u16, u16, u8)>,
    keys: Vec<(u32, bool)>,
}

impl Fake {
    fn new(w: u16, h: u16) -> Self {
        let pixels = vec![0x0011_2233; usize::from(w) * usize::from(h)];
        Self {
            state: Arc::new(Mutex::new(State {
                w,
                h,
                pixels,
                pointers: Vec::new(),
                keys: Vec::new(),
            })),
        }
    }

    fn paint(&self, x: usize, y: usize, colour: u32) {
        let mut s = self.state.lock().unwrap();
        let w = usize::from(s.w);
        s.pixels[y * w + x] = colour;
    }
}

impl Desktop for Fake {
    fn grab(&mut self) -> io::Result<Frame> {
        let s = self.state.lock().unwrap();
        Ok(Frame {
            w: s.w,
            h: s.h,
            pixels: s.pixels.clone(),
        })
    }

    fn pointer(&mut self, x: u16, y: u16, buttons: u8) {
        self.state.lock().unwrap().pointers.push((x, y, buttons));
    }

    fn key(&mut self, symbol: u32, down: bool) {
        self.state.lock().unwrap().keys.push((symbol, down));
    }
}

/// The client's side of the handshake; returns the screen's size.
async fn connect(client: &mut DuplexStream) -> (u16, u16) {
    let mut version = [0u8; 12];
    client.read_exact(&mut version).await.unwrap();
    assert_eq!(&version, b"RFB 003.008\n");
    client.write_all(b"RFB 003.008\n").await.unwrap();
    let mut types = [0u8; 2];
    client.read_exact(&mut types).await.unwrap();
    assert_eq!(types, [1, 1]);
    client.write_all(&[1]).await.unwrap();
    let mut result = [0u8; 4];
    client.read_exact(&mut result).await.unwrap();
    assert_eq!(result, [0; 4]);
    client.write_all(&[1]).await.unwrap();
    let w = client.read_u16().await.unwrap();
    let h = client.read_u16().await.unwrap();
    let mut format = [0u8; 16];
    client.read_exact(&mut format).await.unwrap();
    assert_eq!(format[..4], [32, 24, 0, 1]);
    let name = client.read_u32().await.unwrap() as usize;
    let mut skip = vec![0u8; name];
    client.read_exact(&mut skip).await.unwrap();
    (w, h)
}

async fn set_encodings(client: &mut DuplexStream, codes: &[i32]) {
    let mut m = vec![2, 0];
    m.extend(u16::try_from(codes.len()).unwrap().to_be_bytes());
    for c in codes {
        m.extend(c.to_be_bytes());
    }
    client.write_all(&m).await.unwrap();
}

async fn request(client: &mut DuplexStream, incremental: bool, w: u16, h: u16) {
    let mut m = vec![3, u8::from(incremental), 0, 0, 0, 0];
    m.extend(w.to_be_bytes());
    m.extend(h.to_be_bytes());
    client.write_all(&m).await.unwrap();
}

/// One update: its rectangles' places, encodings and payload sizes.
async fn update(client: &mut DuplexStream, bytes_per: usize) -> Vec<(u16, u16, u16, u16, i32)> {
    assert_eq!(client.read_u8().await.unwrap(), 0);
    client.read_u8().await.unwrap();
    let count = client.read_u16().await.unwrap();
    let mut rects = Vec::new();
    for _ in 0..count {
        let r = (
            client.read_u16().await.unwrap(),
            client.read_u16().await.unwrap(),
            client.read_u16().await.unwrap(),
            client.read_u16().await.unwrap(),
            client.read_i32().await.unwrap(),
        );
        if r.4 == RAW {
            let mut data = vec![0u8; usize::from(r.2) * usize::from(r.3) * bytes_per];
            client.read_exact(&mut data).await.unwrap();
        }
        rects.push(r);
    }
    rects
}

#[tokio::test]
async fn the_first_request_gets_the_whole_screen_as_raw_pixels() {
    let (mut client, server) = tokio::io::duplex(1 << 20);
    let serving = tokio::spawn(serve(server, Fake::new(100, 50)));
    assert_eq!(connect(&mut client).await, (100, 50));
    set_encodings(&mut client, &[RAW]).await;
    request(&mut client, false, 100, 50).await;
    assert_eq!(update(&mut client, 4).await, [(0, 0, 100, 50, RAW)]);
    drop(client);
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn only_the_changed_squares_are_sent_afterwards_and_nothing_when_nothing_moved() {
    let (mut client, server) = tokio::io::duplex(1 << 20);
    let fake = Fake::new(300, 200);
    let serving = tokio::spawn(serve(server, fake.clone()));
    connect(&mut client).await;
    set_encodings(&mut client, &[RAW, DESKTOP_SIZE]).await;
    request(&mut client, false, 300, 200).await;
    update(&mut client, 4).await;

    request(&mut client, true, 300, 200).await;
    // Nothing changed: no answer within a few looks.
    let silent = tokio::time::timeout(Duration::from_millis(300), client.read_u8()).await;
    assert!(silent.is_err());

    fake.paint(70, 130, 0x00FF_0000);
    // The request is still waiting: the change is answered by itself.
    assert_eq!(update(&mut client, 4).await, [(64, 128, 64, 64, RAW)]);
    drop(client);
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_large_change_goes_as_a_tight_jpeg_when_the_client_takes_it() {
    let (mut client, server) = tokio::io::duplex(1 << 22);
    let serving = tokio::spawn(serve(server, Fake::new(256, 256)));
    connect(&mut client).await;
    set_encodings(&mut client, &[TIGHT, RAW, -32 + 6]).await;
    request(&mut client, false, 256, 256).await;
    assert_eq!(client.read_u8().await.unwrap(), 0);
    client.read_u8().await.unwrap();
    assert_eq!(client.read_u16().await.unwrap(), 1);
    let mut place = [0u8; 8];
    client.read_exact(&mut place).await.unwrap();
    assert_eq!(client.read_i32().await.unwrap(), TIGHT);
    assert_eq!(client.read_u8().await.unwrap(), 0x90);
    // The length (one to three bytes), then a JPEG.
    let mut length = 0usize;
    for shift in [0, 7, 14] {
        let b = client.read_u8().await.unwrap();
        if shift == 14 {
            length |= usize::from(b) << 14;
            break;
        }
        length |= usize::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            break;
        }
    }
    let mut jpeg = vec![0u8; length];
    client.read_exact(&mut jpeg).await.unwrap();
    assert_eq!(jpeg[..2], [0xFF, 0xD8]);
    assert_eq!(jpeg[jpeg.len() - 2..], [0xFF, 0xD9]);
    drop(client);
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn pointer_and_key_events_reach_the_desktop() {
    let (mut client, server) = tokio::io::duplex(1 << 20);
    let fake = Fake::new(100, 50);
    let serving = tokio::spawn(serve(server, fake.clone()));
    connect(&mut client).await;
    client.write_all(&[5, 0b101, 0, 12, 0, 34]).await.unwrap();
    client
        .write_all(&[4, 1, 0, 0, 0, 0, 0, 0x41, 4, 0, 0, 0, 0, 0, 0xFF, 0x0D])
        .await
        .unwrap();
    // A clipboard text is read and set aside.
    client
        .write_all(&[6, 0, 0, 0, 0, 0, 0, 2, b'h', b'i'])
        .await
        .unwrap();
    // Then a request, to know the events before it were all handled.
    request(&mut client, false, 100, 50).await;
    update(&mut client, 4).await;
    {
        let s = fake.state.lock().unwrap();
        assert_eq!(s.pointers, [(12, 34, 0b101)]);
        assert_eq!(s.keys, [(0x41, true), (0xFF0D, false)]);
    }
    drop(client);
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_screen_that_changes_size_is_announced_to_a_client_that_can_follow() {
    let (mut client, server) = tokio::io::duplex(1 << 20);
    let fake = Fake::new(100, 50);
    let serving = tokio::spawn(serve(server, fake.clone()));
    connect(&mut client).await;
    set_encodings(&mut client, &[RAW, DESKTOP_SIZE]).await;
    request(&mut client, false, 100, 50).await;
    update(&mut client, 4).await;
    {
        let mut s = fake.state.lock().unwrap();
        (s.w, s.h) = (80, 40);
        s.pixels = vec![1; 80 * 40];
    }
    request(&mut client, true, 80, 40).await;
    assert_eq!(
        update(&mut client, 4).await,
        [(0, 0, 80, 40, DESKTOP_SIZE), (0, 0, 80, 40, RAW)]
    );
    drop(client);
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_client_that_is_not_rfb_is_turned_away() {
    let (mut client, server) = tokio::io::duplex(1 << 20);
    let serving = tokio::spawn(serve(server, Fake::new(10, 10)));
    let mut version = [0u8; 12];
    client.read_exact(&mut version).await.unwrap();
    client.write_all(b"GET / HTTP/1.1").await.unwrap();
    assert!(serving.await.unwrap().is_err());
}

#[test]
fn the_box_round_the_changed_squares_is_found() {
    let before = Frame {
        w: 200,
        h: 200,
        pixels: vec![0; 200 * 200],
    };
    let mut now = Frame {
        w: 200,
        h: 200,
        pixels: before.pixels.clone(),
    };
    assert_eq!(changed(&before.pixels, &now), None);
    now.pixels[10 * 200 + 5] = 1;
    now.pixels[150 * 200 + 199] = 1;
    assert_eq!(
        changed(&before.pixels, &now),
        Some(Area {
            left: 0,
            top: 0,
            width: 200,
            height: 192
        })
    );
}

#[test]
fn lengths_are_written_as_tight_reads_them() {
    assert_eq!(compact(5), [5]);
    assert_eq!(compact(127), [127]);
    assert_eq!(compact(128), [0x80, 1]);
    assert_eq!(compact(300), [0xAC, 2]);
    assert_eq!(compact(16384), [0x80, 0x80, 1]);
    assert_eq!(compact(100_000), [0xA0, 0x8D, 6]);
}

#[tokio::test(start_paused = true)]
async fn a_client_that_never_finishes_the_handshake_is_let_go() {
    let (client, server) = tokio::io::duplex(1 << 20);
    let ended = serve(server, Fake::new(10, 10)).await;
    assert!(ended.is_err());
    drop(client);
}
