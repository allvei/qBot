use qbot::models::coalesce_batches;
use std::{
  collections::HashSet,
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};
use tokio::sync::mpsc;

fn recording_flush() -> (Arc<Mutex<Vec<(Instant, HashSet<u8>)>>>, impl FnMut(HashSet<u8>) -> std::future::Ready<()>) {
  let flushes = Arc::new(Mutex::new(Vec::new()));
  let sink = flushes.clone();
  (flushes, move |batch| {
    sink.lock().unwrap().push((Instant::now(), batch));
    std::future::ready(())
  })
}

#[tokio::test]
async fn buffered_requests_collapse_into_one_batch() {
  let (tx, rx) = mpsc::unbounded_channel();
  for id in [1, 2, 1, 3, 2] {
    tx.send(id).unwrap();
  }
  drop(tx);
  let (flushes, flush) = recording_flush();
  coalesce_batches(rx, Duration::from_millis(100), flush).await;
  let flushes = flushes.lock().unwrap();
  assert_eq!(flushes.len(), 1);
  assert_eq!(flushes[0].1, HashSet::from([1, 2, 3]));
}

#[tokio::test]
async fn idle_queue_flushes_immediately() {
  let (tx, rx) = mpsc::unbounded_channel();
  let (flushes, flush) = recording_flush();
  let started = Instant::now();
  tx.send(7).unwrap();
  let task = tokio::spawn(coalesce_batches(rx, Duration::from_secs(5), flush));
  tokio::time::sleep(Duration::from_millis(100)).await;
  let (at, batch) = flushes.lock().unwrap().first().cloned().expect("request should flush without waiting for the interval");
  assert_eq!(batch, HashSet::from([7]));
  assert!(at - started < Duration::from_millis(100));
  drop(tx);
  task.await.unwrap();
}

#[tokio::test]
async fn steady_stream_flushes_every_interval_without_waiting_for_quiet() {
  let interval = Duration::from_millis(100);
  let (tx, rx) = mpsc::unbounded_channel();
  let (flushes, flush) = recording_flush();
  let task = tokio::spawn(coalesce_batches(rx, interval, flush));

  let started = Instant::now();
  while started.elapsed() < Duration::from_millis(550) {
    tx.send(1).unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
  }
  let during_stream = flushes.lock().unwrap().len();
  drop(tx);
  task.await.unwrap();

  assert!(during_stream >= 4, "expected a flush per interval during the stream, got {during_stream}");
  let flushes = flushes.lock().unwrap();
  for pair in flushes[..during_stream].windows(2) {
    assert!(pair[1].0 - pair[0].0 >= interval - Duration::from_millis(5), "flushes closer than the interval");
  }
}
