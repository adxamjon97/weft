//! The `WebSocket` element's runtime: open a ws:// or wss:// connection when a node's `url` is
//! set, run it on a background thread (a page has the browser's own `WebSocket`), send text when `send` changes, and deliver incoming
//! messages and connection events back to the node on the main thread. Driven by `pump`, which
//! the window loop calls each iteration.
//!
//! Without the `net` feature there is no client, so `pump` does nothing and a `WebSocket` element
//! simply stays idle.

use crate::node::NodeRc;
#[cfg(feature = "net")]
use crate::value::Value;

/// An event carried from a connection's worker thread back to the main thread.
#[cfg(feature = "net")]
struct Event {
    id: u64,
    kind: Kind,
}

#[cfg(feature = "net")]
enum Kind {
    Open,
    Message(String),
    Closed,
    Error(String),
}

#[cfg(feature = "net")]
static QUEUE: std::sync::Mutex<Vec<Event>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "net")]
struct Conn {
    /// A connection does not keep its element alive; it closes when the element is gone.
    node: std::rc::Weak<crate::node::Node>,
    /// Outgoing text; dropping it closes the connection.
    tx: Line,
}

#[cfg(feature = "net")]
thread_local! {
    /// Live connections by id (the id is also stored on the node's state).
    static CONNS: std::cell::RefCell<std::collections::HashMap<u64, Conn>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// Open connections for `WebSocket` nodes whose `url` changed, send any new `send` value, and
/// apply incoming events. Returns true while any connection is open, so the caller keeps polling.
#[cfg(feature = "net")]
pub fn pump(root: &NodeRc) -> bool {
    CONNS.with(|c| c.borrow_mut().retain(|_, conn| conn.node.strong_count() > 0));
    root.walk_kinds(&["WebSocket"], &mut |n| {
        // (Re)connect when the url changes.
        let url = n.text("url");
        let connected_url = n.state.borrow().ws_url.clone();
        if !url.is_empty() && connected_url.as_deref() != Some(url.as_str()) {
            // Drop any previous connection for this node.
            if let Some(old) = n.state.borrow().ws_id {
                CONNS.with(|c| c.borrow_mut().remove(&old));
            }
            let id = NEXT_ID.with(|c| {
                let v = c.get();
                c.set(v + 1);
                v
            });
            let tx = open(id, url.clone());
            CONNS.with(|c| c.borrow_mut().insert(id, Conn { node: std::rc::Rc::downgrade(n), tx }));
            {
                let mut st = n.state.borrow_mut();
                st.ws_url = Some(url.clone());
                st.ws_id = Some(id);
                st.ws_sent = None;
            }
            n.set_internal("connected", Value::Bool(false));
        }
        // Send when `send` changes to a new value.
        let send = n.text("send");
        let last = n.state.borrow().ws_sent.clone();
        if !send.is_empty() && last.as_deref() != Some(send.as_str()) {
            n.state.borrow_mut().ws_sent = Some(send.clone());
            if let Some(id) = n.state.borrow().ws_id {
                CONNS.with(|c| {
                    if let Some(conn) = c.borrow().get(&id) {
                        let _ = conn.tx.send(send.clone());
                    }
                });
            }
        }
    });

    // Apply incoming events.
    let events: Vec<Event> = std::mem::take(&mut QUEUE.lock().unwrap());
    for ev in events {
        let node = CONNS.with(|c| c.borrow().get(&ev.id).and_then(|conn| conn.node.upgrade()));
        let Some(node) = node else { continue };
        match ev.kind {
            Kind::Open => {
                node.set_internal("connected", Value::Bool(true));
                node.emit("opened", &[]);
            }
            Kind::Message(text) => {
                node.set_internal("message", Value::str(&text));
                node.emit("message", &[Value::str(&text)]);
            }
            Kind::Closed => {
                node.set_internal("connected", Value::Bool(false));
                node.emit("closed", &[]);
                CONNS.with(|c| c.borrow_mut().remove(&ev.id));
            }
            Kind::Error(e) => {
                node.set_internal("connected", Value::Bool(false));
                node.emit("error", &[Value::str(&e)]);
                CONNS.with(|c| c.borrow_mut().remove(&ev.id));
            }
        }
    }

    CONNS.with(|c| !c.borrow().is_empty())
}

#[cfg(all(feature = "net", not(browser)))]
type Line = std::sync::mpsc::Sender<String>;

#[cfg(all(feature = "net", not(browser)))]
fn open(id: u64, url: String) -> Line {
    let (tx, rx) = std::sync::mpsc::channel();
    spawn(id, url, rx);
    tx
}

/// A connection that the page holds.
#[cfg(all(feature = "net", browser))]
struct Line(u64);

#[cfg(all(feature = "net", browser))]
impl Line {
    fn send(&self, text: String) -> Result<(), ()> {
        crate::window::tell(self.0, &text);
        Ok(())
    }
}

#[cfg(all(feature = "net", browser))]
impl Drop for Line {
    fn drop(&mut self) {
        crate::window::disconnect(self.0);
    }
}

#[cfg(all(feature = "net", browser))]
fn open(id: u64, url: String) -> Line {
    crate::window::connect(id, &url);
    Line(id)
}

/// What the page tells of connection `id`.
#[cfg(browser)]
pub(crate) fn news(id: u64, what: u32, text: String) {
    #[cfg(feature = "net")]
    {
        let kind = match what {
            0 => Kind::Open,
            1 => Kind::Message(text),
            2 => Kind::Closed,
            _ => Kind::Error(text),
        };
        QUEUE.lock().unwrap().push(Event { id, kind });
    }
    #[cfg(not(feature = "net"))]
    let _ = (id, what, text);
}

#[cfg(all(feature = "net", not(browser)))]
fn spawn(id: u64, url: String, rx: std::sync::mpsc::Receiver<String>) {
    use std::sync::mpsc::TryRecvError;
    use tungstenite::Message;
    std::thread::spawn(move || {
        let mut socket = match tungstenite::connect(&url) {
            Ok((s, _resp)) => s,
            Err(e) => {
                QUEUE.lock().unwrap().push(Event { id, kind: Kind::Error(e.to_string()) });
                return;
            }
        };
        // Poll both directions on one thread: make reads non-blocking.
        set_nonblocking(&mut socket);
        QUEUE.lock().unwrap().push(Event { id, kind: Kind::Open });
        loop {
            // Outgoing: send everything queued. A disconnected channel means the node is gone.
            let mut gone = false;
            loop {
                match rx.try_recv() {
                    Ok(text) => {
                        if socket.send(Message::Text(text)).is_err() {
                            gone = true;
                            break;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        gone = true;
                        break;
                    }
                }
            }
            if gone {
                let _ = socket.close(None);
                break;
            }
            // Incoming.
            match socket.read() {
                Ok(Message::Text(t)) => {
                    QUEUE.lock().unwrap().push(Event { id, kind: Kind::Message(t) });
                }
                Ok(Message::Binary(b)) => {
                    let text = String::from_utf8_lossy(&b).into_owned();
                    QUEUE.lock().unwrap().push(Event { id, kind: Kind::Message(text) });
                }
                Ok(Message::Close(_)) => {
                    QUEUE.lock().unwrap().push(Event { id, kind: Kind::Closed });
                    break;
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => {
                    QUEUE.lock().unwrap().push(Event { id, kind: Kind::Error(e.to_string()) });
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
}

/// Make the connection's reads non-blocking so one thread can both send and receive.
#[cfg(all(feature = "net", not(browser)))]
fn set_nonblocking(socket: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>) {
    use tungstenite::stream::MaybeTlsStream;
    match socket.get_mut() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_nonblocking(true);
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.get_ref().set_nonblocking(true);
        }
        _ => {}
    }
}

#[cfg(not(feature = "net"))]
pub fn pump(_root: &NodeRc) -> bool {
    false
}

#[cfg(all(test, feature = "net"))]
mod tests {
    use super::*;
    use crate::node::Node;
    use std::io::Write;
    use std::time::{Duration, Instant};

    // A one-shot ws:// echo server: accept one client, echo text frames until it closes.
    fn echo_server() -> (u16, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut ws = tungstenite::accept(stream).unwrap();
                loop {
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let _ = ws.send(tungstenite::Message::Text(t));
                        }
                        Ok(tungstenite::Message::Close(_)) | Err(_) => break,
                        _ => {}
                    }
                }
            }
        });
        (port, served)
    }

    fn make_node(url: &str) -> NodeRc {
        let n = Node::new(weft_schema::element("WebSocket").unwrap(), "WebSocket");
        // Ensure the props exist (schema defaults), then set the url.
        n.add_prop("url", Value::str(""));
        n.add_prop("send", Value::str(""));
        n.add_prop("connected", Value::Bool(false));
        n.add_prop("message", Value::str(""));
        n.set("url", Value::str(url));
        n
    }

    // Pump repeatedly (as the window loop would) until `cond` holds or the deadline passes.
    fn pump_until(n: &NodeRc, deadline: Duration, cond: impl Fn(&NodeRc) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < deadline {
            pump(n);
            if cond(n) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        cond(n)
    }

    #[test]
    fn connects_sends_and_receives_echo() {
        let (port, served) = echo_server();
        let n = make_node(&format!("ws://127.0.0.1:{port}"));

        use std::sync::{Arc, Mutex};
        let errbuf = Arc::new(Mutex::new(String::new()));
        let eb = errbuf.clone();
        n.on("error", move |a| {
            *eb.lock().unwrap() = a.first().map(|v| v.as_str().to_string()).unwrap_or_default();
        });
        // Connect.
        let ok = pump_until(&n, Duration::from_secs(5), |n| n.get("connected").as_bool());
        assert!(ok, "did not connect; error = {:?}", errbuf.lock().unwrap());

        // Send a message; the server echoes it back onto `message`.
        n.set("send", Value::str("hello weft"));
        assert!(
            pump_until(&n, Duration::from_secs(5), |n| n.get("message").as_str() == "hello weft"),
            "did not receive echo, message = {:?}",
            n.get("message").as_str()
        );

        // The connection closes with its element, also when nothing else is a WebSocket.
        drop(n);
        let other = Node::new(weft_schema::element("Column").unwrap(), "Column");
        assert!(!pump(&other), "no connection left");
        let start = Instant::now();
        while !served.is_finished() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(served.is_finished(), "the server still waits");

        // Make sure stray stdout from the server thread does not interfere.
        let _ = std::io::stdout().flush();
    }
}
