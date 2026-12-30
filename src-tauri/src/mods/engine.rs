//! The process that runs the script of a mod.
//!
//! It is this app once more, started with `ARGUMENT`. It shows no window and only holds a
//! small JavaScript engine, which knows no files, no programs, no network and no browser.
//! All it can do is ask the launcher through its input and output, one line of JSON each.
//!
//! A process of its own, because some functions of the engine cannot be interrupted. A
//! process can always be ended, and if it crashes, the launcher does not.

use std::{
    cell::{Cell, RefCell},
    io::{self, BufRead, BufReader, Write},
    rc::Rc,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Runtime, context::EvalOptions,
    function::Func,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const ARGUMENT: &str = "--mod-engine";
/// The process ends with this if a script does not stop.
pub const TOO_SLOW: i32 = 86;

const PRELUDE: &str = include_str!("prelude.js");
const FILE: &str = "main.js";

const MEMORY: usize = 32 * 1024 * 1024;
const ENGINE_STACK: usize = 512 * 1024;
/// Unoptimised builds need far more for each call.
const THREAD_STACK: usize = 8 * 1024 * 1024;
/// How long one reaction of a script may take.
const BUDGET: Duration = Duration::from_secs(1);
/// After this, not even the engine reacts any more.
const LAST: Duration = Duration::from_secs(2);
/// The error of a script could be as long as its memory.
const MAX_DETAILS: usize = 2000;
/// The longest message from a script to the app.
const MAX_MESSAGE: usize = 256 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub enum ToEngine {
    /// The code, once at the start.
    Script(String),
    /// Name and JSON for the function at the end of `prelude.js`.
    Step(String, String),
    /// JSON for the last call, or why it was refused.
    Answer(Result<String, String>),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum FromEngine {
    /// Name and JSON of something the script wants. Waits for an answer.
    Call(String, String),
    /// Ready for the next step.
    Done,
    Failed(Reason, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    Error,
    TooSlow,
    TooBig,
}

/// The whole life of the process.
pub fn main() {
    let work = || {
        run(
            BufReader::new(io::stdin()),
            io::stdout(),
            // Without cleaning up, because the engine may never come back.
            || std::process::exit(TOO_SLOW),
        );
    };
    let thread = thread::Builder::new().stack_size(THREAD_STACK).spawn(work);
    if thread.is_ok_and(|thread| thread.join().is_ok()) {
        return;
    }
    std::process::exit(1);
}

/// Connection to the launcher. If it is gone, there is nothing left to do.
struct Wire<R, W> {
    input: R,
    output: W,
    guard: Sender<bool>,
}

impl<R: BufRead, W: Write> Wire<R, W> {
    fn send(&mut self, message: &FromEngine) -> io::Result<()> {
        send(&mut self.output, message)
    }

    fn receive(&mut self) -> io::Result<ToEngine> {
        receive(&mut self.input, u64::MAX)
    }

    /// Whether the script is working at the moment.
    fn busy(&self, busy: bool) {
        let _ = self.guard.send(busy);
    }
}

pub fn send(output: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

pub fn receive<T: DeserializeOwned>(input: &mut impl BufRead, limit: u64) -> io::Result<T> {
    let mut line = Vec::new();
    io::Read::take(&mut *input, limit).read_until(b'\n', &mut line)?;
    if line.last() != Some(&b'\n') {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_slice(&line)?)
}

/// Calls `give_up` if the script works for too long. Without a script it only sleeps.
fn guard(give_up: impl FnOnce() + Send + 'static) -> Sender<bool> {
    let (sender, inbox) = mpsc::channel();
    thread::spawn(move || {
        let mut busy = false;
        loop {
            let news = if busy {
                inbox.recv_timeout(LAST)
            } else {
                inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match news {
                Ok(now) => busy = now,
                Err(RecvTimeoutError::Timeout) => return give_up(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    sender
}

/// Runs one script until the launcher closes the connection or the script fails.
pub fn run(
    input: impl BufRead + 'static,
    output: impl Write + 'static,
    give_up: impl FnOnce() + Send + 'static,
) {
    let mut wire = Wire {
        input,
        output,
        guard: guard(give_up),
    };
    let Ok(ToEngine::Script(code)) = wire.receive() else {
        return;
    };
    let wire = Rc::new(RefCell::new(wire));
    if let Err((reason, details)) = work(&code, &wire) {
        let mut wire = wire.borrow_mut();
        wire.busy(false);
        let _ = wire.send(&FromEngine::Failed(reason, shorten(&details)));
    }
}

const OUT_OF_MEMORY: &str = "out of memory";

pub fn shorten(details: &str) -> String {
    details.chars().take(MAX_DETAILS).collect()
}

type Failure = (Reason, String);

fn work<R: BufRead + 'static, W: Write + 'static>(
    code: &str,
    wire: &Rc<RefCell<Wire<R, W>>>,
) -> Result<(), Failure> {
    let problem = |error: rquickjs::Error| (Reason::Error, error.to_string());
    let deadline = Rc::new(Cell::new(Instant::now() + BUDGET));
    let rejected = Rc::new(RefCell::new(None::<String>));

    let runtime = Runtime::new().map_err(problem)?;
    runtime.set_memory_limit(MEMORY);
    runtime.set_max_stack_size(ENGINE_STACK);
    let until = Rc::clone(&deadline);
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > until.get())));
    let note = Rc::clone(&rejected);
    runtime.set_host_promise_rejection_tracker(Some(Box::new(
        move |_ctx, _promise, reason, handled| {
            // Someone may still take care of it before the reaction is over.
            *note.borrow_mut() = (!handled).then(|| describe(&reason));
        },
    )));
    let context = Context::full(&runtime).map_err(problem)?;

    context.with(|ctx| {
        let guarded = |work: &dyn Fn() -> rquickjs::Result<()>| -> Result<(), Failure> {
            deadline.set(Instant::now() + BUDGET);
            wire.borrow().busy(true);
            let mut result = work().catch(&ctx).map_err(|error| explain(&error));
            if result.is_ok() {
                result = ctx.drain_jobs().map_err(|error| {
                    let thrown = error.into_value(&ctx);
                    thrown.map_or_else(|_| error.to_string(), |value| describe(&value))
                });
            }
            wire.borrow().busy(false);
            if result.is_ok()
                && let Some(reason) = rejected.borrow_mut().take()
            {
                result = Err(reason);
            }
            result.map_err(|details| {
                let reason = if Instant::now() > deadline.get() {
                    Reason::TooSlow
                } else if details.contains(OUT_OF_MEMORY) {
                    Reason::TooBig
                } else {
                    Reason::Error
                };
                (reason, details)
            })
        };

        let step = prepare(&ctx, wire, &deadline).map_err(problem)?;
        guarded(&|| ctx.eval_with_options::<(), _>(code.as_bytes(), options(FILE)))?;
        guarded(&|| step.call(("start", "null")))?;
        loop {
            let next = {
                let mut wire = wire.borrow_mut();
                wire.send(&FromEngine::Done).and_then(|()| wire.receive())
            };
            match next {
                Ok(ToEngine::Step(name, value)) => {
                    guarded(&|| step.call((name.as_str(), value.as_str())))?;
                }
                // The launcher was closed or has switched the mod off.
                _ => return Ok(()),
            }
        }
    })
}

fn options(file: &str) -> EvalOptions {
    let mut options = EvalOptions::default();
    options.strict = true;
    options.filename = Some(file.to_owned());
    options
}

/// Hands `launcher` to the script and returns the function that moves it on.
fn prepare<'js, R: BufRead + 'static, W: Write + 'static>(
    ctx: &Ctx<'js>,
    wire: &Rc<RefCell<Wire<R, W>>>,
    deadline: &Rc<Cell<Instant>>,
) -> rquickjs::Result<Function<'js>> {
    let (wire, deadline) = (Rc::clone(wire), Rc::clone(deadline));
    let host = Func::from(move |ctx: Ctx<'_>, name: String, value: String| {
        let answer = if value.len() > MAX_MESSAGE {
            Err("this is too much at once".to_owned())
        } else {
            let mut wire = wire.borrow_mut();
            let before = Instant::now();
            wire.busy(false);
            let answer = wire
                .send(&FromEngine::Call(name, value))
                .and_then(|()| wire.receive());
            wire.busy(true);
            // Waiting for the launcher is not the fault of the script.
            deadline.set(deadline.get() + before.elapsed());
            match answer {
                Ok(ToEngine::Answer(answer)) => answer,
                _ => Err("the launcher is gone".to_owned()),
            }
        };
        answer.map_err(|message| Exception::throw_message(&ctx, &message))
    });
    let prelude: Function = ctx.eval_with_options(PRELUDE, options("launcher"))?;
    prelude.call((host,))
}

fn explain(error: &CaughtError<'_>) -> String {
    match error {
        CaughtError::Value(value) => describe(value),
        other => other.to_string(),
    }
}

/// Never runs code of the script, because `toString` could do anything.
fn describe(value: &rquickjs::Value<'_>) -> String {
    if let Some(exception) = value.as_exception() {
        let message = exception.message().unwrap_or_default();
        let stack = exception.stack().unwrap_or_default();
        return format!("{message}\n{stack}").trim().to_owned();
    }
    // Without memory for an error, the engine throws this instead.
    if value.is_null() {
        return format!("{OUT_OF_MEMORY}, or null was thrown");
    }
    value
        .as_string()
        .and_then(|text| text.to_string().ok())
        .unwrap_or_else(|| format!("something was thrown: {}", value.type_name()))
}
