//! «Подхват на другом устройстве» (сервер — `crates/server/src/handoff.rs`). Приложение сообщает, что
//! видит само: пропали или появились наушники, экран компьютера заблокирован, приложение открыли.
//! Сервер присылает `connect.handoff`: музыка уже перешла или предложение «Продолжить здесь?».
//!
//! Наушники ушли с компьютера, пока играла музыка, — пауза: звук не должен вдруг пойти из динамиков
//! (телефон ставит паузу сам).

use std::time::Duration;

use dalywave_protocol::{
    connect::{ConnectHandoff, ConnectOutput, ConnectSignal, ConnectSignalKind, HandoffReason},
    realtime::ClientMessage,
    settings::HandoffMode,
};
use serde::Deserialize;
use serde_json::json;
use tokio::time::Instant;

use super::{App, Toast};

/// Сколько ждёт предложение «Продолжить здесь?».
const SUGGEST: Duration = Duration::from_secs(60);
/// Музыка играла здесь — если перестала только что (движок уже поставил паузу из-за наушников).
const PLAYED_RECENTLY: Duration = Duration::from_secs(4);

/// Выход звука, каким его видит система.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub id: String,
    pub name: String,
    /// `headphones`, `bluetooth`, `airplay`, `speaker`…
    pub kind: String,
    #[serde(default)]
    pub current: bool,
}

impl Output {
    fn wire(&self) -> ConnectOutput {
        ConnectOutput {
            name: self.name.clone(),
            kind: self.kind.clone(),
        }
    }

    fn same(&self, o: &Output) -> bool {
        self.id == o.id && self.name == o.name
    }
}

#[derive(Default)]
pub(super) struct Handoff {
    outputs: Option<Vec<Output>>,
    /// Когда здесь в последний раз играла музыка.
    pub last_playing: Option<Instant>,
    /// Предложение ждёт до этого времени; номер его уведомления.
    pending: Option<(Instant, u64)>,
    visible: bool,
}

fn personal(list: &[Output]) -> Option<&Output> {
    list.iter().find(|o| o.current && o.wire().personal())
}

impl App {
    fn signal(&self, signal: ConnectSignalKind, output: Option<ConnectOutput>, playing: bool) {
        if self.account().handoff == HandoffMode::Off {
            return;
        }
        self.be().live(ClientMessage::ConnectSignal(ConnectSignal {
            signal,
            output,
            playing,
        }));
    }

    /// Список выходов сменился: что пропало и что появилось.
    pub fn outputs_changed(&self, next: Vec<Output>) {
        let before = self.0.hand.borrow_mut().outputs.replace(next.clone());
        let Some(before) = before else { return };
        let was = personal(&before);
        let now = personal(&next);
        if let Some(was) = was
            && !next.iter().any(|o| o.same(was))
        {
            let recently = {
                let h = self.0.hand.borrow();
                h.last_playing
                    .is_some_and(|at| at.elapsed() < PLAYED_RECENTLY)
            };
            let (playing, mirrored) = {
                let s = self.state();
                (s.playing, s.mirrored)
            };
            let active = self.0.conn.borrow().is_active();
            let here = active && !mirrored && (playing || recently);
            self.signal(ConnectSignalKind::OutputLost, Some(was.wire()), here);
            // Компьютер: поток сам переехал на динамики — останавливаем, пока никто не услышал
            let enabled = self.account().handoff != HandoffMode::Off;
            if !self.0.me.mobile && enabled && playing && !mirrored {
                self.pause();
            }
        }
        if let Some(now) = now
            && !before.iter().any(|o| o.same(now))
        {
            self.signal(ConnectSignalKind::OutputAdded, Some(now.wire()), false);
        }
    }

    /// Приложение на экране или ушло с него.
    pub fn set_visible(&self, on: bool) {
        self.0.hand.borrow_mut().visible = on;
        if on {
            self.foreground();
        }
    }

    /// Телефон: приложение открыли — и с какими наушниками.
    pub(super) fn signal_foreground(&self) {
        if !self.0.me.mobile {
            return;
        }
        let output = {
            let h = self.0.hand.borrow();
            h.outputs.as_deref().and_then(personal).map(Output::wire)
        };
        self.signal(ConnectSignalKind::Foreground, output, false);
    }

    /// Связь появилась, пока приложение на экране: запуск — тоже открытие.
    pub(super) fn signal_hello(&self) {
        if !self.0.hand.borrow().visible {
            return;
        }
        let app = self.clone();
        self.spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            app.signal_foreground();
        });
    }

    /// Экран компьютера заблокирован — человек отошёл.
    pub fn screen_locked(&self, locked: bool) {
        self.signal(
            if locked {
                ConnectSignalKind::Locked
            } else {
                ConnectSignalKind::Unlocked
            },
            None,
            false,
        );
    }

    fn dismiss_handoff(&self) -> bool {
        let Some((until, toast)) = self.0.hand.borrow_mut().pending.take() else {
            return false;
        };
        self.be().emit("toast.dismiss", json!({ "id": toast }));
        Instant::now() <= until
    }

    pub(super) fn on_handoff(&self, e: ConnectHandoff) {
        let (me, from, to) = {
            let c = self.0.conn.borrow();
            (c.device_id.clone(), c.name_of(&e.from), c.name_of(&e.to))
        };
        if e.transferred {
            if e.to == me {
                let (key, args) = match &e.output {
                    Some(o) => ("handoff.movedHereWith", json!({ "output": o })),
                    None => ("handoff.movedHere", json!({})),
                };
                self.toast(Toast::new(key, args, "headphones"));
            } else if e.from == me {
                let args = json!({ "name": to });
                self.toast(Toast::new("handoff.movedTo", args, "speaker-hifi"));
            }
            return;
        }
        if e.to != me {
            return;
        }
        self.dismiss_handoff();
        let (key, args, icon) = match (&e.reason, &e.output) {
            (HandoffReason::Headphones, Some(o)) => (
                "handoff.suggestHeadphones",
                json!({ "output": o }),
                "headphones",
            ),
            _ => (
                "handoff.suggestAway",
                json!({ "name": from }),
                "arrows-left-right",
            ),
        };
        let id = self.toast(Toast::new(key, args, icon).action(
            "handoff.continue",
            json!({}),
            SUGGEST.as_millis() as u64,
            |a| {
                a.take_handoff();
            },
        ));
        self.0.hand.borrow_mut().pending = Some((Instant::now() + SUGGEST, id));
    }

    /// «Играть» с наушников или экрана блокировки, пока ждёт предложение: это «да».
    pub(super) fn take_handoff(&self) -> bool {
        if !self.dismiss_handoff() {
            return false;
        }
        let app = self.clone();
        self.spawn(async move { app.continue_here(Some(true)).await });
        true
    }
}
