//! Client of the GDB remote protocol, limited to what BlastEm 0.6.2 implements (`-D`, on stdin/stdout): breakpoints,
//! continue, memory reads and writes. One packet at a time: BlastEm mishandles split or queued packets.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Largest read per packet (BlastEm answers at most 255 bytes).
const CHUNK: usize = 128;
/// Answers to everything but `continue` are immediate.
const REPLY: Duration = Duration::from_secs(20);

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Nothing received before the deadline.
    Timeout,
    /// The emulator is gone, or its answer makes no sense.
    Broken(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Timeout => write!(f, "no answer from the emulator"),
            Error::Broken(s) => write!(f, "{s}"),
        }
    }
}

pub struct Gdb {
    out: Box<dyn Write>,
    rx: Receiver<u8>,
}

impl Gdb {
    pub fn new(out: impl Write + 'static, input: impl Read + Send + 'static) -> Self {
        let (tx, rx) = channel();
        // Reads in a thread, for the timeouts; it ends with the stream or with the client.
        std::thread::spawn(move || {
            for b in std::io::BufReader::new(input).bytes() {
                match b {
                    Ok(b) if tx.send(b).is_ok() => {}
                    _ => break,
                }
            }
        });
        Gdb {
            out: Box::new(out),
            rx,
        }
    }

    fn send(&mut self, command: &str) -> Result<(), Error> {
        let packet = format!("${command}#{:02x}", checksum(command.as_bytes()));
        self.out
            .write_all(packet.as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(|e| Error::Broken(format!("emulator stopped: {e}")))
    }

    fn byte(&self, deadline: Instant) -> Result<u8, Error> {
        let left = deadline.saturating_duration_since(Instant::now());
        self.rx.recv_timeout(left).map_err(|e| match e {
            RecvTimeoutError::Timeout => Error::Timeout,
            RecvTimeoutError::Disconnected => Error::Broken("emulator stopped".into()),
        })
    }

    /// Next packet; acknowledgements (`+`) are skipped.
    fn receive(&self, deadline: Instant) -> Result<String, Error> {
        while self.byte(deadline)? != b'$' {}
        let mut data = Vec::new();
        loop {
            match self.byte(deadline)? {
                b'#' => break,
                b => data.push(b),
            }
        }
        let sum = [self.byte(deadline)?, self.byte(deadline)?];
        let text = String::from_utf8_lossy(&data).into_owned();
        let sum = std::str::from_utf8(&sum)
            .ok()
            .and_then(|s| u8::from_str_radix(s, 16).ok());
        if sum != Some(checksum(&data)) {
            return Err(Error::Broken(format!("bad checksum on packet {text:?}")));
        }
        Ok(text)
    }

    fn expect_ok(&mut self, command: &str) -> Result<(), Error> {
        self.send(command)?;
        match self.receive(Instant::now() + REPLY)?.as_str() {
            "OK" => Ok(()),
            other => Err(Error::Broken(format!("{command}: answer {other:?}"))),
        }
    }

    pub fn breakpoint(&mut self, address: u32) -> Result<(), Error> {
        self.expect_ok(&format!("Z0,{address:x},2"))
    }

    /// Runs until the next breakpoint.
    pub fn resume(&mut self, deadline: Instant) -> Result<(), Error> {
        self.send("c")?;
        match self.receive(deadline)?.as_str() {
            "S05" => Ok(()),
            other => Err(Error::Broken(format!("continue: answer {other:?}"))),
        }
    }

    pub fn pc(&mut self) -> Result<u32, Error> {
        // Register 0x11 is the program counter.
        Ok(self.register(0x11)? & 0xFF_FFFF)
    }

    /// Register by its GDB number (0x0f: the stack pointer).
    pub fn register(&mut self, number: u8) -> Result<u32, Error> {
        self.send(&format!("p{number:x}"))?;
        let answer = self.receive(Instant::now() + REPLY)?;
        u32::from_str_radix(&answer, 16)
            .map_err(|_| Error::Broken(format!("register {number:#x}: answer {answer:?}")))
    }

    pub fn write(&mut self, address: u32, bytes: &[u8]) -> Result<(), Error> {
        for (i, chunk) in bytes.chunks(CHUNK / 2).enumerate() {
            let at = address + (i * (CHUNK / 2)) as u32;
            let data: String = chunk.iter().map(|b| format!("{b:02x}")).collect();
            self.expect_ok(&format!("M{at:x},{:x}:{data}", chunk.len()))?;
        }
        Ok(())
    }

    pub fn write_u16(&mut self, address: u32, value: u16) -> Result<(), Error> {
        self.expect_ok(&format!("M{address:x},2:{value:04x}"))
    }

    pub fn read(&mut self, address: u32, len: usize) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::with_capacity(len);
        while bytes.len() < len {
            let n = CHUNK.min(len - bytes.len());
            self.send(&format!("m{:x},{n:x}", address + bytes.len() as u32))?;
            let answer = self.receive(Instant::now() + REPLY)?;
            let chunk: Option<Vec<u8>> = answer
                .as_bytes()
                .chunks(2)
                .map(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())
                .collect();
            match chunk {
                Some(c) if c.len() == n => bytes.extend(c),
                _ => return Err(Error::Broken(format!("memory read: answer {answer:?}"))),
            }
        }
        Ok(bytes)
    }
}

fn checksum(data: &[u8]) -> u8 {
    data.iter().fold(0, |sum, b| sum.wrapping_add(*b))
}
