//! More engines for the power heat map. Scoring a passive is one full recalculation of the build
//! in Path of Building (several milliseconds), a pass scores hundreds or thousands of them, and
//! each score is independent of the others: so extra engines, each on its own thread with its own
//! Lua state, score them side by side. Every score is still PoB's own full calculation.
//!
//! The extra engines start the first time the heat map asks for scores, load the build in the
//! background while the caller's engine is already scoring, and are dropped again after a while
//! without work (each holds PoB's game data in memory).

use crate::Engine;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Passive changes handed to an engine at a time: small, so engines that are ready share the
/// work evenly and one that is still loading the build holds nothing up.
const TASK: usize = 4;
/// Extra engines are dropped after this long without a request.
const IDLE: Duration = Duration::from_secs(90);

/// What the extra engines are asked to score: the request's list they split, and the call.
#[derive(Clone, Copy)]
enum Kind {
    /// Passives (`Engine::power`, `entries`).
    Power,
    /// Skills to add (`Engine::skill_power`, `candidates`).
    Skill,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Power => "entries",
            Kind::Skill => "candidates",
        }
    }
    fn call(self, engine: &Engine, xml: &str, req: &Value) -> Result<Value, String> {
        match self {
            Kind::Power => engine.power(xml, req),
            Kind::Skill => engine.skill_power(xml, req),
        }
    }
}

struct Task {
    kind: Kind,
    xml: Arc<str>,
    /// The request without its entries (stat and options).
    options: Value,
    entries: Vec<Value>,
    /// Where these entries sit in the request.
    offset: usize,
    reply: Sender<(usize, Result<Value, String>)>,
}

struct State {
    /// The build being scored; extra engines load it as soon as it changes.
    xml: Option<Arc<str>>,
    queue: VecDeque<Task>,
    last_use: Instant,
    /// The extra engines' threads, once started: dropping the pool waits for them.
    threads: Vec<std::thread::JoinHandle<()>>,
    shutdown: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    upstream: PathBuf,
    /// Held by an extra engine while it starts or loads a build: one at a time, because several
    /// doing it at once slowed the engine that is already scoring to less than half speed.
    loading: Mutex<()>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Extra engines that score passives alongside the caller's own.
pub struct PowerPool {
    shared: Arc<Shared>,
    workers: usize,
}

impl PowerPool {
    /// A pool of `workers` extra engines started from `upstream` when first needed. With 0, the
    /// caller's engine does all the work.
    pub fn new(upstream: &Path, workers: usize) -> PowerPool {
        let state = State { xml: None, queue: VecDeque::new(), last_use: Instant::now(), threads: Vec::new(), shutdown: false };
        PowerPool { shared: Arc::new(Shared { state: Mutex::new(state), wake: Condvar::new(), upstream: upstream.to_owned(), loading: Mutex::new(()) }), workers }
    }

    /// How many extra engines suit this machine: `DORYANI_ENGINE_WORKERS` if set, else one per
    /// four cores, at most 3. Each holds PoB's data in memory (a few hundred megabytes), and on a
    /// 20-core machine a full pass took 34.6 s alone, 11.3 s with 3 and 10.2 s with 7.
    pub fn default_workers() -> usize {
        if let Some(n) = std::env::var("DORYANI_ENGINE_WORKERS").ok().and_then(|v| v.parse().ok()) {
            return n;
        }
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        (cores / 4).clamp(1, 3)
    }

    /// `Engine::power` for `xml`, shared between `main` and the extra engines: same request, same
    /// answer (`{ base, values }`, `values[i]` for `entries[i]`).
    pub fn power(&self, main: &Engine, xml: &str, req: &Value) -> Result<Value, String> {
        self.share(main, xml, req, Kind::Power)
    }

    /// `Engine::skill_power` for `xml`, shared the same way: `values[i]` for `candidates[i]`.
    pub fn skill_power(&self, main: &Engine, xml: &str, req: &Value) -> Result<Value, String> {
        self.share(main, xml, req, Kind::Skill)
    }

    /// Split the request's list (`kind.key()`) into tasks for `main` and the extra engines, and
    /// put the answers back in order.
    fn share(&self, main: &Engine, xml: &str, req: &Value, kind: Kind) -> Result<Value, String> {
        let entries = req[kind.key()].as_array().cloned().unwrap_or_default();
        if self.workers == 0 || entries.len() <= TASK {
            return kind.call(main, xml, req);
        }
        let mut options = req.clone();
        if let Some(o) = options.as_object_mut() {
            o.remove(kind.key());
        }
        let shared_xml: Arc<str> = Arc::from(xml);
        let (reply, answers) = channel();
        let tasks = entries.len().div_ceil(TASK);
        {
            let mut st = self.shared.lock();
            if st.threads.is_empty() {
                for _ in 0..self.workers {
                    let shared = self.shared.clone();
                    st.threads.push(std::thread::spawn(move || worker(&shared)));
                }
            }
            // Anything still queued belongs to a request nobody is waiting for any more.
            st.queue.clear();
            st.xml = Some(shared_xml.clone());
            st.last_use = Instant::now();
            for (i, chunk) in entries.chunks(TASK).enumerate() {
                st.queue.push_back(Task { kind, xml: shared_xml.clone(), options: options.clone(), entries: chunk.to_vec(), offset: i * TASK, reply: reply.clone() });
            }
        }
        self.shared.wake.notify_all();
        drop(reply);

        let mut values = vec![Value::Null; entries.len()];
        let mut base = Value::Null;
        let mut done = 0;
        let mut place = |offset: usize, answer: Result<Value, String>| -> Result<(), String> {
            let answer = answer?;
            base = answer["base"].clone();
            // Lua returns an empty table for no values, which is not an array.
            for (k, v) in answer["values"].as_array().into_iter().flatten().enumerate() {
                if let Some(slot) = values.get_mut(offset + k) {
                    *slot = v.clone();
                }
            }
            Ok(())
        };
        while done < tasks {
            // The caller's engine works too: it has the build loaded already.
            let mine = self.shared.lock().queue.pop_front();
            match mine {
                Some(task) => place(task.offset, run(main, &task))?,
                None => {
                    let (offset, answer) = answers.recv().map_err(|_| "Path of Building's extra engines stopped.".to_string())?;
                    place(offset, answer)?;
                }
            }
            done += 1;
            // Answers the extra engines sent meanwhile.
            while let Ok((offset, answer)) = answers.try_recv() {
                place(offset, answer)?;
                done += 1;
            }
        }
        self.shared.lock().last_use = Instant::now();
        Ok(json!({ "base": base, "values": values }))
    }
}

/// Stops the extra engines and waits for them: one may be starting Path of Building or loading a
/// build, and a process that ends under it, as a finished test or a closed app does, can crash
/// on the way out (#647). The wait is at most the load it is in the middle of.
impl Drop for PowerPool {
    fn drop(&mut self) {
        let threads = {
            let mut st = self.shared.lock();
            st.shutdown = true;
            std::mem::take(&mut st.threads)
        };
        self.shared.wake.notify_all();
        for t in threads {
            let _ = t.join();
        }
    }
}

fn run(engine: &Engine, task: &Task) -> Result<Value, String> {
    let mut req = task.options.clone();
    req[task.kind.key()] = Value::Array(task.entries.clone());
    task.kind.call(engine, &task.xml, &req)
}

/// One extra engine: keeps the build being scored loaded, takes tasks while it has that build,
/// and lets its engine go after a while without work.
fn worker(shared: &Shared) {
    let mut engine: Option<Engine> = None;
    // The engine couldn't start here (the caller's engine still scores everything).
    let mut broken = false;
    // A build this engine couldn't load: not tried again until the build changes.
    let mut unloadable: Option<Arc<str>> = None;
    loop {
        let mut st = shared.lock();
        let task = loop {
            if st.shutdown {
                return;
            }
            if let Some(xml) = st.xml.clone().filter(|x| !broken && unloadable.as_deref() != Some(&**x)) {
                if !engine.as_ref().is_some_and(|e| e.has_loaded(&xml)) {
                    drop(st);
                    let _one_at_a_time = shared.loading.lock().unwrap_or_else(|e| e.into_inner());
                    if engine.is_none() {
                        match Engine::start(&shared.upstream) {
                            Ok(e) => engine = Some(e),
                            Err(e) => {
                                eprintln!("[engine] an extra engine couldn't start: {e}");
                                broken = true;
                            }
                        }
                    }
                    if let Some(e) = &engine {
                        if e.calculate(&xml).is_err() {
                            unloadable = Some(xml);
                        }
                        // This engine stays in memory: drop what loading left behind.
                        e.collect_garbage();
                    }
                    st = shared.lock();
                    continue;
                }
                if let Some(task) = st.queue.pop_front() {
                    break task;
                }
            }
            let (guard, wait) = shared.wake.wait_timeout(st, IDLE).unwrap_or_else(|e| e.into_inner());
            st = guard;
            if wait.timed_out() && st.last_use.elapsed() >= IDLE {
                st.xml = None;
                engine = None;
            }
        };
        drop(st);
        let answer = match &engine {
            Some(e) => run(e, &task),
            None => Err("Path of Building's extra engine is gone.".to_string()),
        };
        let _ = task.reply.send((task.offset, answer));
    }
}
