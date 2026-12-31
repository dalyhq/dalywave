//! Агент рядом с приложением, которое написано не на Rust: оно запускает свой же файл из пакета и говорит с ним строками JSON.
//! Приложение закрылось — вход закрывается, и агент выходит вместе с ним.
//!
//! Первая строка — `{"dir": "…", "app": "DalyCinema"}`, дальше команды [`Order`]. Ответы — [`Word`].

use std::{io::Write, path::PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

use crate::{Agent, Link, Register, Registered, Request, Status};

#[derive(Deserialize)]
struct Start {
    /// Пусто — обычное место: [`crate::folder`]
    #[serde(default)]
    dir: Option<PathBuf>,
    app: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Order {
    /// Что отправить серверу, чтобы привязать компьютер: ответом придёт [`Word::Register`]
    Register {
        name: String,
        os: String,
    },
    /// Ответ сервера как есть
    Link {
        #[serde(flatten)]
        registered: Registered,
        #[serde(default)]
        sub: Option<Uuid>,
    },
    Unlink,
    Set {
        #[serde(default)]
        enabled: Option<bool>,
        #[serde(default)]
        home_network: Option<bool>,
        #[serde(default)]
        this_computer: Option<bool>,
    },
    Join,
    Leave,
    Stop,
    #[serde(other)]
    Other,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Word {
    Status(Status),
    Request(Request),
    Register(Register),
    /// Диск не дал записать настройки
    Failed,
}
/// Приложение уже не слушает — говорить больше не с кем.
fn say(word: &Word) -> Result<()> {
    let mut line = serde_json::to_vec(word)?;
    line.push(b'\n');
    let mut out = std::io::stdout().lock();
    out.write_all(&line)?;
    Ok(out.flush()?)
}

pub async fn stdio() -> Result<()> {
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let first = lines.next_line().await?.context("no settings")?;
    // Текст ошибки разбора не показываем: в строках бывает токен
    let start: Start = serde_json::from_str(&first).ok().context("bad settings")?;
    let dir = start.dir.or_else(crate::folder).context("no folder")?;
    let agent = Agent::start(dir, &start.app)?;
    let (mut status, mut requests) = (agent.status(), agent.requests());
    status.mark_changed();
    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                let done = match serde_json::from_str(&line).unwrap_or(Order::Other) {
                    Order::Register { name, os } => match agent.register(&name, &os) {
                        Ok(r) => {
                            say(&Word::Register(r))?;
                            Ok(())
                        }
                        Err(e) => Err(e),
                    },
                    Order::Link { registered, sub } => agent.link(Link::new(registered, sub)).map(drop),
                    Order::Unlink => agent.unlink().map(drop),
                    Order::Set { enabled, home_network, this_computer } => agent
                        .change(|c| {
                            c.enabled = enabled.unwrap_or(c.enabled);
                            c.home_network = home_network.unwrap_or(c.home_network);
                            c.this_computer = this_computer.unwrap_or(c.this_computer);
                        })
                        .map(drop),
                    Order::Join => agent.join(),
                    Order::Leave => agent.leave(),
                    Order::Stop => break,
                    Order::Other => Ok(()),
                };
                if done.is_err() {
                    say(&Word::Failed)?;
                }
            }
            Ok(()) = status.changed() => {
                let now = status.borrow_and_update().clone();
                say(&Word::Status(now))?;
            }
            Ok(r) = requests.recv() => say(&Word::Request(r))?,
        }
    }
    agent.stop().await;
    Ok(())
}
