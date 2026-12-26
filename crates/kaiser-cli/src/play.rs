//! Listening to a stream, to check that it really plays.

use std::error::Error;

use kaiser_api::model::Stream;
use tokio::process::Command;

use crate::output;

pub async fn play(stream: &Stream) -> Result<(), Box<dyn Error>> {
    output::stream_info(stream);
    let mut command = Command::new("ffplay");
    command.args(["-nodisp", "-autoexit", "-loglevel", "warning", "-stats"]);
    command.args(["-reconnect", "1", "-reconnect_streamed", "1"]);
    if let Some(agent) = &stream.user_agent {
        command.args(["-user_agent", agent]);
    }
    let status = command
        .arg(&stream.url)
        .status()
        .await
        .map_err(|e| format!("could not run ffplay: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("ffplay failed ({status})").into())
    }
}
