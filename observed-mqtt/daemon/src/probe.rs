//! `mqttd probe`: one attempt to use a broker, for a program without an MQTT
//! client.
//!
//! It answers on standard output only when there is an answer. Everything else
//! is an exit code of 1 and a message for a person.

use std::fs::File;
use std::io::{self, Read as _, Write as _};

use observed_mqtt::engine::{TRIAL_LIMIT, probe as attempt};
use observed_mqtt::probe::{MAX_PROBE_BYTES, ProbeRequest, ProbeVersion};
use observed_mqtt::{Error, ErrorCode, Violation};
use zeroize::Zeroizing;

use crate::command::Outcome;

pub fn version() -> Outcome {
    answer(&ProbeVersion::CURRENT.encode()?)
}

pub async fn probe() -> Outcome {
    let request = {
        let bytes = read().map_err(|_| Error::new(ErrorCode::RequestInvalid, "cannot read the request"))?;
        if bytes.len() > MAX_PROBE_BYTES {
            return Err(Error::request(None, Violation::FileTooLarge));
        }
        ProbeRequest::decode(&bytes)?
    };
    answer(&attempt(request, TRIAL_LIMIT).await?.encode()?)
}

/// Read standard input without its shared buffer, which would keep a copy of
/// the password, and without ever moving what was read.
fn read() -> io::Result<Zeroizing<Vec<u8>>> {
    #[cfg(unix)]
    let input = std::os::fd::AsFd::as_fd(&io::stdin()).try_clone_to_owned()?;
    #[cfg(windows)]
    let input = std::os::windows::io::AsHandle::as_handle(&io::stdin()).try_clone_to_owned()?;
    let mut input = File::from(input);
    let mut bytes = Zeroizing::new(vec![0; MAX_PROBE_BYTES + 1]);
    let mut length = 0;
    while length < bytes.len() {
        match input.read(&mut bytes[length..]) {
            Ok(0) => break,
            Ok(count) => length += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            // How Windows reports that the other end of a pipe is closed.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => break,
            Err(error) => return Err(error),
        }
    }
    bytes.truncate(length);
    Ok(bytes)
}

/// Print an answer for the program that started this one.
pub fn answer(bytes: &[u8]) -> Outcome {
    let mut output = io::stdout().lock();
    let written = output.write_all(bytes).and_then(|()| output.flush());
    written.map_err(|_| Error::new(ErrorCode::RequestInvalid, "cannot write the answer"))?;
    Ok(true)
}
