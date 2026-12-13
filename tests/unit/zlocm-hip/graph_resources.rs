use super::{cleanup_sender, enqueue};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn cleanup_worker_continues_after_a_panicking_job() {
    let worker = cleanup_sender().unwrap();
    let (done, finished) = mpsc::channel();
    enqueue(worker, Box::new(|| panic!("testing cleanup failure")));
    enqueue(worker, Box::new(move || done.send(()).unwrap()));
    finished.recv_timeout(Duration::from_secs(5)).unwrap();
}
