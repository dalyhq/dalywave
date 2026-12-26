//! Порядок очереди: перемешивание, повтор, «Умное перемешивание». Чистые функции — те же правила, что
//! у сайта (`apps/ui/app/utils/queue-order.ts`); общие примеры проверяют обе стороны.

use std::collections::HashSet;

use dalywave_protocol::{
    catalog::Track,
    connect::{QueueItem, QueueSource, RepeatMode},
};
use serde::Serialize;
use uuid::Uuid;

/// Элемент очереди.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub uid: String,
    pub track: Track,
    pub source: QueueSource,
    /// «Почему этот трек» у волны.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Повтор всей очереди: какой это круг списка (первый — 0).
    pub round: u32,
    /// «Подобрано» умным перемешиванием: не из списка, можно убрать или добавить в плейлист.
    pub suggested: bool,
}

impl Entry {
    pub fn new(track: Track, source: QueueSource, reason: Option<String>) -> Self {
        Self {
            uid: Uuid::new_v4().to_string(),
            track,
            source,
            reason,
            round: 0,
            suggested: false,
        }
    }

    pub fn item(&self) -> QueueItem {
        QueueItem {
            uid: self.uid.clone(),
            track: self.track.clone(),
            source: self.source,
            reason: self.reason.clone(),
        }
    }
}

impl From<QueueItem> for Entry {
    fn from(q: QueueItem) -> Self {
        Self {
            uid: q.uid,
            track: q.track,
            source: q.source,
            reason: q.reason,
            round: 0,
            suggested: false,
        }
    }
}

/// Что важно порядку очереди в элементе (в проверках — короткая запись вместо трека).
pub trait Item: Clone {
    fn uid(&self) -> &str;
    fn suggested(&self) -> bool {
        false
    }
}

impl Item for Entry {
    fn uid(&self) -> &str {
        &self.uid
    }
    fn suggested(&self) -> bool {
        self.suggested
    }
}

/// Случайное число 0…1 (без единицы).
pub fn random() -> f64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        return 0.5;
    }
    (u64::from_le_bytes(b) >> 11) as f64 / (1u64 << 53) as f64
}

/// Перемешать (Фишер — Йейтс).
pub fn shuffled<T>(mut list: Vec<T>, rand: &mut dyn FnMut() -> f64) -> Vec<T> {
    for i in (1..list.len()).rev() {
        let j = (rand() * (i + 1) as f64) as usize;
        list.swap(i, j.min(i));
    }
    list
}

/// Перемешивание выключили: после текущего трека — исходный порядок с его места (несыгранное до него
/// не возвращается). Текущего в исходном нет — несыгранное в исходном порядке. Что добавилось уже после
/// перемешивания, идёт следом как было.
pub fn restore<T: Item>(current: Option<&T>, upcoming: &[T], original: &[T]) -> Vec<T> {
    let left: HashSet<&str> = upcoming.iter().map(Item::uid).collect();
    let known: HashSet<&str> = original.iter().map(Item::uid).collect();
    let at = current.and_then(|c| original.iter().position(|e| e.uid() == c.uid()));
    let from = at.map_or(0, |i| i + 1);
    original[from..]
        .iter()
        .filter(|e| left.contains(e.uid()))
        .chain(upcoming.iter().filter(|e| !known.contains(e.uid())))
        .cloned()
        .collect()
}

/// Кнопка повтора по кругу: выключен → вся очередь → один трек → выключен.
pub fn next_repeat(mode: RepeatMode) -> RepeatMode {
    match mode {
        RepeatMode::Off => RepeatMode::All,
        RepeatMode::All => RepeatMode::One,
        RepeatMode::One => RepeatMode::Off,
    }
}

/// Сколько новых кругов списка дописать, чтобы впереди было не меньше `ahead` треков.
pub fn rounds_needed(upcoming: usize, list: usize, ahead: usize) -> usize {
    if list == 0 || upcoming >= ahead {
        return 0;
    }
    (ahead - upcoming).div_ceil(list)
}

/// «Назад»: дальше 3 с от начала (или истории нет) — трек сначала.
pub fn back_restarts(position_ms: u64, has_history: bool) -> bool {
    position_ms > 3000 || !has_history
}

/// «Умное перемешивание»: подобранное — после каждых `every` треков списка, где его ещё нет.
/// Уже подмешанное начинает отсчёт заново; лишнее подобранное не вставляется.
pub fn mix_in<T: Item>(upcoming: &[T], picks: Vec<T>, every: usize) -> Vec<T> {
    let mut out = Vec::with_capacity(upcoming.len() + picks.len());
    let mut left = picks.into_iter();
    let mut run = 0;
    for e in upcoming {
        out.push(e.clone());
        if e.suggested() {
            run = 0;
            continue;
        }
        run += 1;
        if run >= every
            && let Some(p) = left.next()
        {
            out.push(p);
            run = 0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct E(&'static str, bool);
    impl Item for E {
        fn uid(&self) -> &str {
            self.0
        }
        fn suggested(&self) -> bool {
            self.1
        }
    }
    fn list(s: &'static str) -> Vec<E> {
        s.split(' ')
            .filter(|x| !x.is_empty())
            .map(|x| E(x, x.starts_with('+')))
            .collect()
    }
    fn text(l: &[E]) -> String {
        l.iter().map(|e| e.0).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn shuffle_keeps_every_track() {
        let mut r = random;
        let mut out = shuffled((0..50).collect(), &mut r);
        assert_ne!(out, (0..50).collect::<Vec<_>>());
        out.sort_unstable();
        assert_eq!(out, (0..50).collect::<Vec<_>>());
        // Крайние значения не выходят за список
        assert_eq!(shuffled(vec![1, 2, 3], &mut || 0.0), vec![2, 3, 1]);
        assert_eq!(shuffled(vec![1, 2, 3], &mut || 0.999_999), vec![1, 2, 3]);
    }

    #[test]
    fn restore_goes_on_from_the_current_track() {
        let original = list("a b c d e");
        assert_eq!(
            text(&restore(Some(&E("c", false)), &list("e a d"), &original)),
            "d e",
            "несыгранное до текущего не возвращается"
        );
        assert_eq!(
            text(&restore(Some(&E("x", false)), &list("e a d"), &original)),
            "a d e",
            "играет добавленное вручную"
        );
        assert_eq!(
            text(&restore(None, &list("e n a"), &original)),
            "a e n",
            "добавленное после перемешивания — следом"
        );
    }

    #[test]
    fn repeat_cycle_and_rounds() {
        assert_eq!(next_repeat(RepeatMode::Off), RepeatMode::All);
        assert_eq!(next_repeat(RepeatMode::All), RepeatMode::One);
        assert_eq!(next_repeat(RepeatMode::One), RepeatMode::Off);
        assert_eq!(rounds_needed(3, 4, 10), 2);
        assert_eq!(rounds_needed(10, 4, 10), 0);
        assert_eq!(rounds_needed(0, 0, 10), 0);
    }

    #[test]
    fn back_restarts_after_three_seconds() {
        assert!(back_restarts(3001, true));
        assert!(!back_restarts(3000, true));
        assert!(back_restarts(100, false));
    }

    #[test]
    fn suggestions_go_after_every_third() {
        assert_eq!(
            text(&mix_in(&list("a b c d e f g"), list("+1 +2 +3"), 3)),
            "a b c +1 d e f +2 g"
        );
        assert_eq!(
            text(&mix_in(&list("a +0 b c d"), list("+1"), 3)),
            "a +0 b c d +1",
            "уже подмешанное начинает отсчёт заново"
        );
    }
}
