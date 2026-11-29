use std::{path::PathBuf, time::Duration};

use serde_json::{json, Value};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::timeout,
};

use crate::{activity::Payload, error::PresenceError, pipes};

pub(crate) const HANDSHAKE: u32 = 0;
pub(crate) const FRAME: u32 = 1;
pub(crate) const CLOSE: u32 = 2;
pub(crate) const PING: u32 = 3;
pub(crate) const PONG: u32 = 4;
const VERSION: u32 = 1;
const HEADER_LEN: usize = 8;
const MAX_FRAME_LEN: usize = 64 * 1024;
const REPLY_WAIT: Duration = Duration::from_secs(5);

type Reply = serde_json::Map<String, Value>;

pub(crate) struct Connection {
    stream: pipes::Stream,
    nonce: u64,
}

impl Connection {
    pub(crate) async fn open(pipes: &[PathBuf], client_id: &str) -> Result<Self, PresenceError> {
        let mut connection = Self {
            stream: pipes::connect(pipes).await?,
            nonce: 0,
        };
        let ready = connection
            .exchange(HANDSHAKE, &json!({ "v": VERSION, "client_id": client_id }))
            .await?;
        match ready.get("evt").and_then(Value::as_str) {
            Some("READY") => Ok(connection),
            _ => Err(PresenceError::Malformed(format!(
                "the handshake was answered with {}",
                Value::Object(ready)
            ))),
        }
    }

    /// Answers with what Discord stored.
    pub(crate) async fn set_activity(
        &mut self,
        activity: Option<&Payload>,
    ) -> Result<Value, PresenceError> {
        let activity = activity.map(serde_json::to_value).transpose()?;
        self.set_activity_json(activity).await
    }

    pub(crate) async fn set_activity_json(
        &mut self,
        activity: Option<Value>,
    ) -> Result<Value, PresenceError> {
        self.nonce += 1;
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity;
        }
        let command = json!({
            "cmd": "SET_ACTIVITY",
            "args": args,
            "nonce": self.nonce.to_string(),
        });
        stored_in(self.exchange(FRAME, &command).await?)
    }

    async fn exchange(&mut self, opcode: u32, payload: &Value) -> Result<Reply, PresenceError> {
        exchange_within(&mut self.stream, opcode, payload, REPLY_WAIT).await
    }
}

fn stored_in(mut reply: Reply) -> Result<Value, PresenceError> {
    let data = reply.remove("data").unwrap_or_default();
    match reply.get("evt").and_then(Value::as_str) {
        Some("ERROR") => Err(PresenceError::Refused(
            data["message"]
                .as_str()
                .unwrap_or("no reason given")
                .to_owned(),
        )),
        _ => Ok(data),
    }
}

async fn exchange_within<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    opcode: u32,
    payload: &Value,
    wait: Duration,
) -> Result<Reply, PresenceError> {
    let exchanging = async {
        write_frame(stream, opcode, payload.to_string().as_bytes()).await?;
        loop {
            let (opcode, body) = read_frame(stream).await?;
            match opcode {
                FRAME => return Ok(serde_json::from_slice(&body)?),
                PING => write_frame(stream, PONG, &body).await?,
                CLOSE => {
                    let reason: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    return Err(PresenceError::Closed(
                        reason["message"]
                            .as_str()
                            .map_or_else(|| reason.to_string(), str::to_owned),
                    ));
                }
                other => {
                    return Err(PresenceError::Malformed(format!(
                        "a frame with opcode {other}"
                    )))
                }
            }
        }
    };
    timeout(wait, exchanging)
        .await
        .map_err(|_| PresenceError::Timeout)?
}

pub(crate) fn encode(opcode: u32, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

pub(crate) async fn write_frame<S: AsyncWrite + Unpin>(
    stream: &mut S,
    opcode: u32,
    payload: &[u8],
) -> Result<(), PresenceError> {
    stream.write_all(&encode(opcode, payload)).await?;
    stream.flush().await?;
    Ok(())
}

pub(crate) async fn read_frame<S: AsyncRead + Unpin>(
    stream: &mut S,
) -> Result<(u32, Vec<u8>), PresenceError> {
    let mut header = [0; HEADER_LEN];
    stream.read_exact(&mut header).await?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > MAX_FRAME_LEN {
        return Err(PresenceError::Malformed(format!("a frame of {len} bytes")));
    }
    let mut body = vec![0; len];
    stream.read_exact(&mut body).await?;
    Ok((opcode, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_frame_is_a_little_endian_header_and_the_payload() {
        let frame = encode(FRAME, br#"{"cmd":"SET_ACTIVITY"}"#);
        assert_eq!(&frame[..8], &[1, 0, 0, 0, 22, 0, 0, 0]);

        let mut reader = frame.as_slice();
        let (opcode, body) = read_frame(&mut reader).await.unwrap();
        assert_eq!(opcode, FRAME);
        assert_eq!(body, br#"{"cmd":"SET_ACTIVITY"}"#);
    }

    #[tokio::test]
    async fn an_oversized_or_cut_frame_is_refused() {
        let mut huge = encode(FRAME, b"").as_slice().to_vec();
        huge[4..8].copy_from_slice(&(MAX_FRAME_LEN as u32 + 1).to_le_bytes());
        assert!(matches!(
            read_frame(&mut huge.as_slice()).await,
            Err(PresenceError::Malformed(_))
        ));

        let cut = &encode(FRAME, b"{}")[..9];
        assert!(matches!(
            read_frame(&mut &cut[..]).await,
            Err(PresenceError::Io(_))
        ));
    }

    const SOON: Duration = Duration::from_millis(100);

    fn reply(text: &str) -> Reply {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn what_was_stored_is_read_from_a_reply_of_any_shape() {
        let stored = stored_in(reply(r#"{"evt":null,"data":{"state":"Playing"}}"#));
        assert_eq!(stored.unwrap(), json!({ "state": "Playing" }));

        for odd in [r#"{}"#, r#"{"evt":7}"#, r#"{"evt":["ERROR"],"data":null}"#] {
            assert_eq!(stored_in(reply(odd)).unwrap(), Value::Null, "{odd}");
        }
        assert_eq!(stored_in(reply(r#"{"data":[1]}"#)).unwrap(), json!([1]));
    }

    #[test]
    fn a_refusal_gives_its_reason_or_says_that_none_was_given() {
        let reason = |text: &str| match stored_in(reply(text)) {
            Err(PresenceError::Refused(reason)) => reason,
            other => panic!("{text} was read as {other:?}"),
        };

        assert_eq!(
            reason(r#"{"evt":"ERROR","data":{"code":4000,"message":"Invalid Client ID"}}"#),
            "Invalid Client ID"
        );
        for odd in [
            r#"{"evt":"ERROR"}"#,
            r#"{"evt":"ERROR","data":[]}"#,
            r#"{"evt":"ERROR","data":"no"}"#,
            r#"{"evt":"ERROR","data":{"message":7}}"#,
        ] {
            assert_eq!(reason(odd), "no reason given", "{odd}");
        }
    }

    #[tokio::test]
    async fn a_reply_that_is_no_object_is_unreadable() {
        for body in ["[]", "7", r#""data""#, "true", "null", "{"] {
            let (mut ours, mut theirs) = tokio::io::duplex(1024);
            write_frame(&mut theirs, FRAME, body.as_bytes())
                .await
                .unwrap();

            let answer = exchange_within(&mut ours, FRAME, &json!({}), SOON).await;

            assert!(
                matches!(answer, Err(PresenceError::Malformed(_))),
                "{body} was read as {answer:?}"
            );
        }
    }

    #[tokio::test]
    async fn an_exchange_nobody_takes_the_frame_of_ends_at_its_deadline() {
        let (mut ours, _theirs) = tokio::io::duplex(8);

        let command = json!({ "cmd": "SET_ACTIVITY" });

        let answer = exchange_within(&mut ours, FRAME, &command, SOON).await;

        assert!(matches!(answer, Err(PresenceError::Timeout)), "{answer:?}");
    }

    #[tokio::test]
    async fn an_exchange_answered_with_pings_alone_ends_at_its_deadline() {
        let (mut ours, mut theirs) = tokio::io::duplex(1024);
        let pings = tokio::spawn(async move {
            let mut pongs = 0;
            while let Ok((opcode, _)) = read_frame(&mut theirs).await {
                pongs += u32::from(opcode == PONG);
                if write_frame(&mut theirs, PING, b"{}").await.is_err() {
                    break;
                }
            }
            pongs
        });

        let answer = exchange_within(&mut ours, FRAME, &json!({}), SOON).await;
        drop(ours);

        assert!(matches!(answer, Err(PresenceError::Timeout)), "{answer:?}");
        assert!(pings.await.unwrap() > 1);
    }
}
