//! Форма волны трека для полосы прокрутки. Пока сервер не посчитал настоящую, форма строится по
//! типичной структуре песни от id трека — та же, что на сайте (`apps/ui/app/utils/peaks.ts`).

pub const BARS: usize = 120;

fn random(seed: &str) -> impl FnMut() -> f64 {
    let mut a = seed.encode_utf16().fold(2_166_136_261_u32, |h, c| {
        (h ^ u32::from(c)).wrapping_mul(16_777_619)
    });
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Сжать огибающую до нужного числа столбиков, беря максимум в каждом окне.
pub fn resample(src: &[f32], bars: usize) -> Vec<f32> {
    if src.is_empty() {
        return vec![0.1; bars];
    }
    (0..bars)
        .map(|i| {
            let a = (i * src.len() / bars).min(src.len() - 1);
            let b = ((i + 1) * src.len() / bars).clamp(a + 1, src.len());
            src[a..b]
                .iter()
                .copied()
                .fold(0.0, f32::max)
                .clamp(0.08, 1.0)
        })
        .collect()
}

/// Вступление, куплеты, припевы, бридж и концовка — с шумом от id трека.
pub fn synthetic(id: &str, bars: usize) -> Vec<f32> {
    const SECTIONS: [(f64, f64); 9] = [
        (0.0, 0.3),
        (0.08, 0.56),
        (0.24, 0.88),
        (0.37, 0.6),
        (0.5, 0.92),
        (0.64, 0.46),
        (0.74, 0.96),
        (0.9, 0.34),
        (0.97, 0.16),
    ];
    let mut r = random(id);
    let raw: Vec<f64> = (0..bars)
        .map(|i| {
            let x = i as f64 / bars.saturating_sub(1).max(1) as f64;
            let level = SECTIONS
                .iter()
                .rev()
                .find(|(start, _)| x >= *start)
                .map_or(0.3, |s| s.1);
            let wide = level * (0.7 + 0.3 * r());
            (wide + (r() - 0.5) * 0.1).clamp(0.08, 1.0)
        })
        .collect();
    (0..bars)
        .map(|i| {
            let v = raw[i];
            let before = if i > 0 { raw[i - 1] } else { v };
            let after = raw.get(i + 1).copied().unwrap_or(v);
            ((v * 2.0 + before + after) / 4.0) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_are_stable_and_bounded() {
        let a = synthetic("0198c0de-0000-7000-8000-000000000001", BARS);
        assert_eq!(a, synthetic("0198c0de-0000-7000-8000-000000000001", BARS));
        assert_ne!(a, synthetic("0198c0de-0000-7000-8000-000000000002", BARS));
        assert!(a.iter().all(|v| (0.08..=1.0).contains(v)));
        assert_eq!(resample(&[0.2, 0.9, 0.4, 0.0], 2), vec![0.9, 0.4]);
        assert_eq!(resample(&[0.5], 3), vec![0.5; 3]);
    }
}
