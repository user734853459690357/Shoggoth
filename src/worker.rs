//! The worker thread: owns the Engine, feeds it events from the main thread,
//! and carries out the actions it returns. Slow work (scoring, `SendInput`,
//! UI Automation) happens here, never in the hook callback.

use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use shoggoth_engine::{Action, Engine, Event};

use crate::ports;

enum Message {
    Event(Event),
    Stop,
}

pub struct Worker {
    tx: Sender<Message>,
    thread: JoinHandle<()>,
}

pub fn spawn() -> Worker {
    let (tx, rx) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            let mut engine = Engine::new(ports::windows_ports());
            for message in rx {
                match message {
                    Message::Event(event) => engine.handle(event).into_iter().for_each(perform),
                    Message::Stop => break,
                }
            }
        })
        .expect("failed to start the worker thread");
    Worker { tx, thread }
}

impl Worker {
    /// Hands an event to the Engine. Never blocks.
    #[allow(dead_code)] // the keyboard hook (issue #13) is the first sender
    pub fn send(&self, event: Event) {
        let _ = self.tx.send(Message::Event(event));
    }

    /// Lets the worker finish what it's doing, then ends it.
    pub fn stop(self) {
        let _ = self.tx.send(Message::Stop);
        let _ = self.thread.join();
    }
}

fn perform(action: Action) {
    match action {}
}
