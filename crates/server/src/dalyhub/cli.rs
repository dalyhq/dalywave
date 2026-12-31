//! `dalywave-api pair` и `unpair`: то же, что страница «DalyHub» в админке, — тому, кто ставит сервер из терминала.

use uuid::Uuid;

use super::link::{self, Ask};
use crate::{dalyhub::people, error::AppError, state::AppState};

pub const HELP: &str = "\
dalywave-api pair <адрес DalyHub> <код> [--internal-url <адрес этого сервера для Хаба>] [--move-from <прежний issuer>]
dalywave-api unpair [--move-back]";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Pair {
        url: String,
        code: String,
        internal_url: Option<String>,
        move_from: Option<String>,
    },
    Unpair {
        move_back: bool,
    },
}

/// Команда и её слова; `None` — это не про DalyHub, `Err` — слова не те.
pub fn parse(args: &[String]) -> Option<Result<Command, ()>> {
    let (name, rest) = args.split_first()?;
    match name.as_str() {
        "pair" => Some(pair(rest).ok_or(())),
        "unpair" => Some(match rest {
            [] => Ok(Command::Unpair { move_back: false }),
            [flag] if flag == "--move-back" => Ok(Command::Unpair { move_back: true }),
            _ => Err(()),
        }),
        _ => None,
    }
}

fn pair(rest: &[String]) -> Option<Command> {
    let (mut plain, mut internal_url, mut move_from) = (Vec::new(), None, None);
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--internal-url" => internal_url = Some(words.next()?.clone()),
            "--move-from" => move_from = Some(words.next()?.clone()),
            flag if flag.starts_with('-') => return None,
            _ => plain.push(word.clone()),
        }
    }
    let [url, code] = <[String; 2]>::try_from(plain).ok()?;
    Some(Command::Pair {
        url,
        code,
        internal_url,
        move_from,
    })
}

/// Работающий сервер узнаёт о перемене сам (`NOTIFY`), перезапускать его не нужно.
pub async fn run(st: &AppState, command: Command) -> Result<(), AppError> {
    const NOBODY: Option<Uuid> = None;
    match command {
        Command::Pair {
            url,
            code,
            internal_url,
            move_from,
        } => {
            let ask = Ask {
                url,
                code,
                internal_url,
            };
            link::pair(st, ask, NOBODY).await?;
            if let Some(link) = st.home.link() {
                println!("Подключено к «{}»: {}", link.name, link.url);
            }
            if let Some(from) = move_from {
                let done = people::relocate(st, &from, NOBODY).await?;
                println!(
                    "Перенесено людей: {}, осталось: {}, пропущено (уже есть второй аккаунт): {}",
                    done.moved, done.left, done.conflicts
                );
            } else if let Some(link) = st.home.link() {
                for f in people::former(&st.db, &link).await? {
                    println!(
                        "Входили через {}: {}. Перенести тех, кого знает DalyHub, можно на странице «DalyHub» в админке",
                        f.issuer, f.people
                    );
                }
            }
        }
        Command::Unpair { move_back } => {
            let back = link::unpair(st, move_back, NOBODY).await?;
            println!("DalyHub отключён");
            if move_back {
                println!("Возвращено на прежний вход: {back}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn commands_are_read() {
        assert_eq!(
            parse(&words(
                "pair https://hub.example.com PAIR-7KQM-4X9T --move-from https://sso.example.com"
            )),
            Some(Ok(Command::Pair {
                url: "https://hub.example.com".into(),
                code: "PAIR-7KQM-4X9T".into(),
                internal_url: None,
                move_from: Some("https://sso.example.com".into()),
            }))
        );
        assert_eq!(
            parse(&words("unpair --move-back")),
            Some(Ok(Command::Unpair { move_back: true }))
        );
        for wrong in [
            "pair",
            "pair one",
            "pair a b c",
            "pair a b --internal-url",
            "unpair now",
        ] {
            assert_eq!(parse(&words(wrong)), Some(Err(())), "{wrong}");
        }
        assert_eq!(parse(&words("openapi")), None);
        assert_eq!(parse(&[]), None);
    }
}
