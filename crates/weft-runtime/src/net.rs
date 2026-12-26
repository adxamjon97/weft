//! The `Http` element's runtime: start a fetch when a node's `url` is set, run it on a background
//! thread, and deliver the result back to the node on the main thread (where the reactive tree
//! lives). Driven by `pump`, which the window loop calls each iteration.
//!
//! Without the `net` feature there is no HTTP client, so `pump` does nothing and an `Http` element
//! simply stays idle.

use crate::node::NodeRc;
#[cfg(feature = "net")]
use crate::value::Value;

/// A finished request, carried from the worker thread back to the main thread.
#[cfg(feature = "net")]
struct Done {
    id: u64,
    status: i64,
    body: String,
    ok: bool,
    error: Option<String>,
}

#[cfg(feature = "net")]
static QUEUE: std::sync::Mutex<Vec<Done>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "net")]
thread_local! {
    /// Requests started but not yet delivered: id -> the Http node waiting for it.
    static PENDING: std::cell::RefCell<std::collections::HashMap<u64, std::rc::Weak<crate::node::Node>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static NEXT_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// Start fetches for any `Http` node with a new `url`, and apply any finished responses. Returns
/// true while a request is still in flight, so the caller keeps polling.
#[cfg(feature = "net")]
pub fn pump(root: &NodeRc) -> bool {
    // Start fetches for Http nodes whose url changed.
    root.walk_kinds(&["Http"], &mut |n| {
        let url = n.text("url");
        if url.is_empty() {
            return;
        }
        let already = n.state.borrow().http_sent.as_deref() == Some(url.as_str());
        if already {
            return;
        }
        n.state.borrow_mut().http_sent = Some(url.clone());
        let method = {
            let m = n.text("method");
            if m.is_empty() { "GET".to_string() } else { m.to_uppercase() }
        };
        let body = n.text("body");
        // `headers` is a list of "Key: value" lines; split each on the first colon.
        let headers: Vec<(String, String)> = n
            .get("headers")
            .as_list()
            .iter()
            .filter_map(|h| {
                let line = h.as_str();
                line.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            })
            .collect();
        n.set_internal("loading", Value::Bool(true));
        let id = NEXT_ID.with(|c| {
            let v = c.get();
            c.set(v + 1);
            v
        });
        PENDING.with(|p| p.borrow_mut().insert(id, std::rc::Rc::downgrade(n)));
        spawn(id, method, url, body, headers);
    });

    // Apply finished responses.
    let done: Vec<Done> = std::mem::take(&mut QUEUE.lock().unwrap());
    for d in done {
        let Some(n) = PENDING.with(|p| p.borrow_mut().remove(&d.id)).and_then(|n| n.upgrade()) else { continue };
        n.set_internal("loading", Value::Bool(false));
        n.set_internal("status", Value::Int(d.status));
        n.set_internal("ok", Value::Bool(d.ok));
        n.set_internal("response", Value::str(&d.body));
        if let Some(err) = d.error {
            n.emit("failed", &[Value::str(&err)]);
        } else {
            n.emit("loaded", &[Value::str(&d.body)]);
        }
    }

    PENDING.with(|p| !p.borrow().is_empty())
}

#[cfg(all(feature = "net", browser))]
fn spawn(id: u64, method: String, url: String, body: String, headers: Vec<(String, String)>) {
    let headers: Vec<String> = headers.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    let body = (!body.is_empty()).then_some(body.as_str());
    crate::window::request(&method, &url, &headers.join("\n"), body, move |answer| {
        let done = match answer {
            Ok((status, body)) => {
                Done { id, status: status as i64, ok: (200..300).contains(&status), body, error: None }
            }
            Err(e) => Done { id, status: 0, body: String::new(), ok: false, error: Some(e) },
        };
        QUEUE.lock().unwrap().push(done);
    });
}

#[cfg(all(feature = "net", not(browser)))]
fn spawn(id: u64, method: String, url: String, body: String, headers: Vec<(String, String)>) {
    std::thread::spawn(move || {
        let done = match run_request(&method, &url, &body, &headers) {
            Ok((status, body)) => Done { id, status, ok: (200..300).contains(&status), body, error: None },
            Err(e) => Done { id, status: 0, body: String::new(), ok: false, error: Some(e) },
        };
        QUEUE.lock().unwrap().push(done);
    });
}

#[cfg(all(feature = "net", not(browser)))]
fn run_request(method: &str, url: &str, body: &str, headers: &[(String, String)]) -> Result<(i64, String), String> {
    let mut req = ureq::request(method, url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let resp = if body.is_empty() { req.call() } else { req.send_string(body) };
    match resp {
        Ok(r) => {
            let status = r.status() as i64;
            let text = r.into_string().map_err(|e| e.to_string())?;
            Ok((status, text))
        }
        // A non-2xx response is still a response: report its status and body, not a transport error.
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            Ok((code as i64, text))
        }
        Err(e) => Err(e.to_string()),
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

    #[test]
    fn delivers_response_to_node() {
        let node = Node::new(weft_schema::element("Http").unwrap(), "Http");
        // Register a pending request and hand back a finished response, as the worker thread would.
        PENDING.with(|p| p.borrow_mut().insert(7, std::rc::Rc::downgrade(&node)));
        QUEUE.lock().unwrap().push(Done {
            id: 7,
            status: 200,
            body: "{\"ok\":true}".to_string(),
            ok: true,
            error: None,
        });
        // The node has no `url`, so pump starts nothing new; it only applies the finished response.
        let pending = pump(&node);
        assert!(!pending, "no requests left in flight");
        assert_eq!(node.get("response").as_str(), "{\"ok\":true}");
        assert_eq!(node.get("status").as_int(), 200);
        assert!(node.get("ok").as_bool());
        assert!(!node.get("loading").as_bool());
    }
}
