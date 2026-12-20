//! One connection to the control socket, from a window or a second launch.

use std::io::{self, BufRead, BufReader};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use super::Daemon;
use crate::ipc::{self, ClientMessage, ServerMessage, Welcome};

/// A peer that stops reading is disconnected after blocking a write this long.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

impl Daemon {
    /// Handles one connection until it closes.
    pub(super) fn serve(self: &Arc<Self>, stream: &UnixStream) -> io::Result<()> {
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        let reader = BufReader::new(stream.try_clone()?);
        let writer = stream.try_clone()?;
        let (outbox, messages) = mpsc::channel();
        std::thread::spawn(move || write_messages(writer, &messages));

        let result = self.read_messages(reader, &outbox);
        // Makes the writer fail, which in turn drops the window from the hub.
        let _ = stream.shutdown(Shutdown::Both);
        result
    }

    fn read_messages(
        self: &Arc<Self>,
        reader: BufReader<UnixStream>,
        outbox: &mpsc::Sender<ServerMessage>,
    ) -> io::Result<()> {
        for line in reader.lines() {
            match serde_json::from_str(&line?)? {
                ClientMessage::Open {
                    activation_token,
                    display,
                } => {
                    *self.display.lock().unwrap() = Some(display);
                    self.open_window(activation_token);
                }
                ClientMessage::Attach => self.attach(outbox),
                ClientMessage::Activated => self.window_shown(),
                ClientMessage::KeepDraft(draft) => self.hub.lock().unwrap().draft = draft,
                ClientMessage::Request { id, request } => {
                    let outbox = outbox.clone();
                    self.submit(request, move |result| {
                        let _ = outbox.send(ServerMessage::Reply { id, result });
                    });
                }
            }
        }
        Ok(())
    }

    fn attach(&self, outbox: &mpsc::Sender<ServerMessage>) {
        let settings = self.settings();
        {
            let mut hub = self.hub.lock().unwrap();
            let _ = outbox.send(ServerMessage::Welcome(Box::new(Welcome {
                settings,
                history: hub.history.clone(),
                snapshot: hub.snapshot.clone(),
                draft: hub.draft.clone(),
            })));
            hub.windows.push(outbox.clone());
        }
        self.window_shown();
    }
}

/// Writes queued messages until the connection or the queue closes.
fn write_messages(mut stream: UnixStream, messages: &mpsc::Receiver<ServerMessage>) {
    for message in messages {
        if ipc::send(&mut stream, &message).is_err() {
            // The line may be partly written, so nothing can follow it.
            let _ = stream.shutdown(Shutdown::Both);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;
    use crate::models::fixtures;

    #[test]
    fn a_peer_that_stops_reading_is_disconnected() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        ours.set_write_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let (outbox, messages) = mpsc::channel();
        let writer = std::thread::spawn(move || write_messages(ours, &messages));

        let message = ServerMessage::Telemetry(Box::new(fixtures::snapshot()));
        while outbox.send(message.clone()).is_ok() {}
        writer.join().unwrap();

        let mut received = String::new();
        theirs.read_to_string(&mut received).unwrap();
        let (complete, partial) = received.rsplit_once('\n').unwrap();
        for line in complete.lines() {
            assert_eq!(
                serde_json::from_str::<ServerMessage>(line).unwrap(),
                message
            );
        }
        assert!(serde_json::from_str::<ServerMessage>(partial).is_err());
    }
}
