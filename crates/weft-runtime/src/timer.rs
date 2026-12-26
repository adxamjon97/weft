//! The `Timer` element's runtime: fire `onTick` on a fixed interval while `running` is true.
//! Driven by `pump`, which the window loop calls each iteration; it returns the earliest deadline
//! so the loop can sleep until the next tick instead of spinning.

use crate::clock::Instant;
use crate::node::NodeRc;
use crate::value::Value;
use std::time::Duration;

/// Advance every running `Timer`, firing `tick` for those whose interval has elapsed, and return
/// the soonest next deadline (if any timer is running).
pub fn pump(root: &NodeRc) -> Option<Instant> {
    let now = Instant::now();
    let mut next: Option<Instant> = None;
    // Timers that are due this pass: emit their signal after the walk, never during it, so a
    // handler that changes the tree cannot disturb the walk in progress.
    let mut due: Vec<(NodeRc, i64)> = Vec::new();

    root.walk_kinds(&["Timer"], &mut |n| {
        if !n.get("running").as_bool() {
            // A stopped timer forgets its baseline, so resuming starts a fresh interval.
            n.state.borrow_mut().timer_at = None;
            return;
        }
        let period = Duration::from_millis(n.get("interval").as_int().max(1) as u64);
        let base = n.state.borrow().timer_at;
        let base = match base {
            Some(t) => t,
            None => {
                // First time we see it running: start counting from now.
                n.state.borrow_mut().timer_at = Some(now);
                bump(&mut next, now + period);
                return;
            }
        };
        if now.duration_since(base) >= period {
            let count = n.get("ticks").as_int() + 1;
            n.set_internal("ticks", Value::Int(count));
            n.state.borrow_mut().timer_at = Some(now);
            due.push((n.clone(), count));
            bump(&mut next, now + period);
        } else {
            bump(&mut next, base + period);
        }
    });

    for (n, count) in due {
        n.emit("tick", &[Value::Int(count)]);
    }
    next
}

fn bump(next: &mut Option<Instant>, t: Instant) {
    *next = Some(next.map_or(t, |x| x.min(t)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_after_its_interval() {
        let n = crate::node::Node::new(weft_schema::element("Timer").unwrap(), "Timer");
        n.set_internal("interval", Value::Int(10));
        n.set_internal("running", Value::Bool(true));
        // First pump just starts the clock; nothing is due yet.
        assert!(pump(&n).is_some());
        assert_eq!(n.get("ticks").as_int(), 0);
        std::thread::sleep(Duration::from_millis(15));
        pump(&n);
        assert_eq!(n.get("ticks").as_int(), 1, "one interval elapsed => one tick");
    }

    #[test]
    fn stopped_timer_does_not_fire() {
        let n = crate::node::Node::new(weft_schema::element("Timer").unwrap(), "Timer");
        n.set_internal("interval", Value::Int(1));
        n.set_internal("running", Value::Bool(false));
        pump(&n);
        std::thread::sleep(Duration::from_millis(5));
        pump(&n);
        assert_eq!(n.get("ticks").as_int(), 0);
    }
}
