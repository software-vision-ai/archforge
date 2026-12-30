use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use archforge_control::{Bound, Call, Grant, Handler, ListenerWatch, Role, Server};
use archforge_ui_egui::chat::{EventSink, HostEvent};
use archforge_ui_egui::control::{ControlRequest, SessionGeneration, WAITING, abandon};

const SLICE: Duration = Duration::from_millis(50);

#[derive(Clone)]
pub struct Window {
    requests: Sender<ControlRequest>,
    generation: SessionGeneration,
    context: Arc<Mutex<Option<egui::Context>>>,
}

impl Window {
    pub fn new() -> (Window, Receiver<ControlRequest>) {
        let (requests, receiver) = std::sync::mpsc::channel();
        (Window { requests, generation: SessionGeneration::default(), context: Arc::new(Mutex::new(None)) }, receiver)
    }

    pub fn generation(&self) -> SessionGeneration {
        self.generation.clone()
    }

    pub fn attach(&self, ctx: egui::Context) {
        *self.context.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(ctx);
    }

    fn wake(&self) {
        if let Some(ctx) = self.context.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            ctx.request_repaint();
        }
    }
}

pub fn handler(window: Window) -> Handler {
    Arc::new(move |call: Call<'_>| {
        let (reply, answer) = std::sync::mpsc::channel();
        let state = Arc::new(AtomicU8::new(WAITING));
        let request = ControlRequest {
            method: call.method.to_string(),
            params: call.params,
            origin: call.origin.map(str::to_string),
            conversation: call.conversation.map(str::to_string),
            reply,
            state: state.clone(),
            read_only: call.role == Role::ReadOnly,
            live: call.live.clone(),
            generation: window.generation.load(Ordering::SeqCst),
        };
        window.requests.send(request).map_err(|_| "Archforge is closing".to_string())?;
        window.wake();
        let deadline = Instant::now() + archforge_control::TIMEOUT;
        loop {
            match answer.recv_timeout(SLICE) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Disconnected) => return Err("Archforge is closing".into()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let revoked = !call.live.load(Ordering::SeqCst);
            if revoked || Instant::now() >= deadline {
                if abandon(&state) {
                    return Err(if revoked {
                        archforge_control::REVOKED.to_string()
                    } else {
                        "Archforge did not answer in time (its window may be busy or hidden); the request was not run".into()
                    });
                }
                return answer
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap_or_else(|_| Err("Archforge did not answer in time; the request may have been applied".into()));
            }
        }
    })
}

pub fn start_control(port: u16, settings: &Path, window: &Window) -> Result<Server, String> {
    Server::start(port, settings, handler(window.clone()))
}

pub struct Access {
    settings: PathBuf,
    window: Window,
    quit: bool,
    server: Option<Server>,
    closed: Option<ListenerWatch>,
}

impl Access {
    pub fn new(settings: &Path, window: Window) -> Access {
        Access { settings: settings.to_path_buf(), window, quit: false, server: None, closed: None }
    }

    pub fn grant(&mut self, allow_changes: bool, bound: Bound, sink: Option<&EventSink>) -> Result<Grant, String> {
        if self.quit {
            return Err("Archforge is closing".into());
        }
        let opened = self.server.is_none();
        if opened {
            self.server = Some(Server::open(&self.settings, handler(self.window.clone()))?);
        }
        let server = self.server.as_ref().ok_or("the control channel did not open")?;
        let grant = match server.grant(if allow_changes { Role::Full } else { Role::ReadOnly }, Some(bound)) {
            Ok(g) => g,
            Err(e) => {
                self.released(sink);
                return Err(e);
            }
        };
        if opened && let Some(sink) = sink {
            sink.send(HostEvent::Access { held: true });
        }
        Ok(grant)
    }

    pub fn released(&mut self, sink: Option<&EventSink>) {
        if self.server.as_ref().is_some_and(|s| s.grants() == 0) {
            self.close(sink);
        }
    }

    #[cfg(test)]
    pub fn listening(&self) -> bool {
        self.server.is_some() || self.closed.as_ref().is_some_and(|w| !w.closed())
    }

    pub fn quit(&mut self, sink: Option<&EventSink>) {
        self.quit = true;
        self.close(sink);
    }

    pub fn close(&mut self, sink: Option<&EventSink>) {
        if let Some(server) = self.server.take() {
            let port = server.port();
            let watch = server.listener_watch();
            drop(server);
            if !watch.closed() {
                log::warn!("agent access closed, but its listener on 127.0.0.1:{port} is still open");
            }
            self.closed = Some(watch);
            if let Some(sink) = sink {
                sink.send(HostEvent::Access { held: false });
            }
        }
    }
}
