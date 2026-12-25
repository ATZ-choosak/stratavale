//! One connection: whole messages in and out, each way on a thread of its own
//! so that the game never waits for the network.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::thread;
use std::time::Duration;

/// Messages waiting to go out before the other side counts as lost.
const BACKLOG: usize = 400;

pub struct Link {
    stream: TcpStream,
    out: SyncSender<Vec<u8>>,
    incoming: Receiver<Vec<u8>>,
}

fn read_message(stream: &mut TcpStream, longest: usize) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > longest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Read as it comes, so a false length does not take up memory.
    let mut message = Vec::new();
    stream.take(length as u64).read_to_end(&mut message)?;
    if message.len() < length { Err(io::ErrorKind::UnexpectedEof.into()) } else { Ok(message) }
}

impl Link {
    /// Takes over a connection. Messages longer than `longest` end it.
    pub fn new(stream: TcpStream, longest: usize) -> io::Result<Self> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(20)))?;
        let (mut reader, mut writer) = (stream.try_clone()?, stream.try_clone()?);
        let (out, outgoing) = sync_channel::<Vec<u8>>(BACKLOG);
        let (heard, incoming) = sync_channel(BACKLOG);
        thread::spawn(move || {
            while let Ok(message) = read_message(&mut reader, longest) {
                if heard.send(message).is_err() {
                    break;
                }
            }
            let _ = reader.shutdown(Shutdown::Both);
        });
        thread::spawn(move || {
            while let Ok(message) = outgoing.recv() {
                let length = (message.len() as u32).to_le_bytes();
                // Together, so that they go in one packet.
                let mut whole = Vec::with_capacity(4 + message.len());
                whole.extend_from_slice(&length);
                whole.extend_from_slice(&message);
                if writer.write_all(&whole).is_err() {
                    break;
                }
            }
            let _ = writer.shutdown(Shutdown::Both);
        });
        Ok(Self { stream, out, incoming })
    }

    /// Queues a message. False if the other side is gone or cannot keep up.
    pub fn send(&self, message: Vec<u8>) -> bool {
        self.out.try_send(message).is_ok()
    }

    /// The next message that has come in, or an error once there will be none.
    pub fn receive(&self) -> Result<Option<Vec<u8>>, ()> {
        match self.incoming.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }

    /// Ends the connection at once.
    pub fn close(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
