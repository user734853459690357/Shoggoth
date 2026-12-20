//! The worker thread: owns the Engine, feeds it events from the main thread,
//! and carries out the actions it returns. Slow work (rendering, scoring,
//! `SendInput`, UI Automation) happens here, never in the hook callback.

use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use shoggoth_engine::{Engine, Event};

use crate::injector::Injector;
use crate::layouts::Installed;
use crate::ports;

enum Message {
    Event(Event),
    Stop,
}

pub struct Worker {
    tx: Sender<Message>,
    thread: JoinHandle<()>,
}

/// Hands events to the worker's Engine. Never blocks, so the hook may use it.
#[derive(Clone)]
pub struct Events(Sender<Message>);

impl Events {
    pub fn send(&self, event: Event) {
        let _ = self.0.send(Message::Event(event));
    }
}

pub fn spawn() -> Worker {
    let (tx, rx) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            let layouts = Installed::read();
            let mut engine = Engine::new(ports::windows_ports(layouts.clone()));
            let injector = Injector::new(layouts);
            for message in rx {
                match message {
                    Message::Event(event) => engine.handle(event).into_iter().for_each(|action| injector.perform(action)),
                    Message::Stop => break,
                }
            }
        })
        .expect("failed to start the worker thread");
    Worker { tx, thread }
}

impl Worker {
    pub fn events(&self) -> Events {
        Events(self.tx.clone())
    }

    /// Lets the worker finish what it's doing, then ends it.
    pub fn stop(self) {
        let _ = self.tx.send(Message::Stop);
        let _ = self.thread.join();
    }
}
