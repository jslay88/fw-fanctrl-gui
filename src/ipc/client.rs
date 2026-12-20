//! Window-side connection to the tray process.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex};

use futures::channel::{mpsc, oneshot};
use futures::future::BoxFuture;
use futures::FutureExt;

use super::{send, ClientMessage, Request, RequestResult, SavedDraft, ServerMessage};
use crate::log::log;

const DISCONNECTED: &str = "lost connection to the tray process";

/// Performs requests on behalf of the UI; replaced by a fake in UI tests.
pub trait Backend {
    fn request(&self, request: Request) -> BoxFuture<'static, RequestResult>;

    /// Hands the unsaved edits to the tray process for the next window.
    fn keep_draft(&self, draft: Option<SavedDraft>);
}

/// In-flight requests by id; `None` once the connection is gone.
type Pending = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<RequestResult>>>>>;

/// [`Backend`] over the tray process's socket.
pub struct SocketBackend {
    connection: Mutex<Connection>,
    pending: Pending,
}

struct Connection {
    stream: UnixStream,
    next_id: u64,
}

/// Connects and subscribes. Messages other than request replies arrive on the
/// returned receiver; a lost connection is reported as [`ServerMessage::Quit`].
pub fn connect(path: &Path) -> io::Result<(SocketBackend, mpsc::UnboundedReceiver<ServerMessage>)> {
    attach(UnixStream::connect(path)?)
}

fn attach(
    mut stream: UnixStream,
) -> io::Result<(SocketBackend, mpsc::UnboundedReceiver<ServerMessage>)> {
    send(&mut stream, &ClientMessage::Attach)?;
    let reader = BufReader::new(stream.try_clone()?);
    let pending: Pending = Arc::new(Mutex::new(Some(HashMap::new())));
    let (events, receiver) = mpsc::unbounded();

    let reader_pending = Arc::clone(&pending);
    std::thread::spawn(move || {
        read_messages(reader, &reader_pending, &events);
        reader_pending.lock().unwrap().take();
        let _ = events.unbounded_send(ServerMessage::Quit);
    });

    let connection = Mutex::new(Connection { stream, next_id: 0 });
    Ok((
        SocketBackend {
            connection,
            pending,
        },
        receiver,
    ))
}

fn read_messages(
    reader: BufReader<UnixStream>,
    pending: &Pending,
    events: &mpsc::UnboundedSender<ServerMessage>,
) {
    for line in reader.lines() {
        let Ok(line) = line else { return };
        match serde_json::from_str(&line) {
            Ok(ServerMessage::Reply { id, result }) => {
                let sender = pending
                    .lock()
                    .unwrap()
                    .as_mut()
                    .and_then(|map| map.remove(&id));
                if let Some(sender) = sender {
                    let _ = sender.send(result);
                }
            }
            Ok(message) => {
                if events.unbounded_send(message).is_err() {
                    return;
                }
            }
            Err(error) => log(format_args!("ignoring malformed message: {error}")),
        }
    }
}

impl SocketBackend {
    /// Reports that the window was raised for [`ServerMessage::Activate`].
    pub fn confirm_activation(&self) {
        self.notify(&ClientMessage::Activated);
    }

    fn notify(&self, message: &ClientMessage) {
        // A failure means the connection is gone, which the reader reports.
        let _ = send(&mut self.connection.lock().unwrap().stream, message);
    }
}

impl Backend for SocketBackend {
    fn request(&self, request: Request) -> BoxFuture<'static, RequestResult> {
        let mut connection = self.connection.lock().unwrap();
        let id = connection.next_id;
        connection.next_id += 1;

        let (sender, receiver) = oneshot::channel();
        if let Some(pending) = self.pending.lock().unwrap().as_mut() {
            pending.insert(id, sender);
        } else {
            return futures::future::ready(Err(DISCONNECTED.to_owned())).boxed();
        }

        let message = ClientMessage::Request { id, request };
        if let Err(error) = send(&mut connection.stream, &message) {
            if let Some(pending) = self.pending.lock().unwrap().as_mut() {
                pending.remove(&id);
            }
            return futures::future::ready(Err(format!("{DISCONNECTED}: {error}"))).boxed();
        }
        receiver
            .map(|result| result.unwrap_or_else(|_| Err(DISCONNECTED.to_owned())))
            .boxed()
    }

    fn keep_draft(&self, draft: Option<SavedDraft>) {
        self.notify(&ClientMessage::KeepDraft(draft.map(Box::new)));
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use futures::StreamExt;

    use super::*;
    use crate::ipc::Reply;

    fn read(stream: &UnixStream, count: usize) -> Vec<ClientMessage> {
        let reader = BufReader::new(stream.try_clone().unwrap());
        reader
            .lines()
            .take(count)
            .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
            .collect()
    }

    #[test]
    fn replies_reach_the_matching_request() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (backend, _messages) = attach(ours).unwrap();
        let pause = backend.request(Request::Pause);
        let resume = backend.request(Request::Resume);
        backend.confirm_activation();
        assert_eq!(
            read(&theirs, 4),
            [
                ClientMessage::Attach,
                ClientMessage::Request {
                    id: 0,
                    request: Request::Pause
                },
                ClientMessage::Request {
                    id: 1,
                    request: Request::Resume
                },
                ClientMessage::Activated,
            ]
        );

        for (id, result) in [(1, Err("no".to_owned())), (0, Ok(Reply::Done))] {
            send(&mut &theirs, &ServerMessage::Reply { id, result }).unwrap();
        }
        assert_eq!(block_on(pause), Ok(Reply::Done));
        assert_eq!(block_on(resume), Err("no".to_owned()));
    }

    #[test]
    fn a_lost_connection_fails_requests_and_ends_the_window() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (backend, mut messages) = attach(ours).unwrap();
        let waiting = backend.request(Request::Pause);
        theirs.shutdown(std::net::Shutdown::Both).unwrap();

        assert_eq!(block_on(waiting), Err(DISCONNECTED.to_owned()));
        assert_eq!(block_on(messages.next()), Some(ServerMessage::Quit));
        let late = block_on(backend.request(Request::Resume)).unwrap_err();
        assert!(late.starts_with(DISCONNECTED), "{late}");
    }
}
