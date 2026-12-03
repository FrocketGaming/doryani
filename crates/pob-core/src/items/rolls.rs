// ---------------------------------------------------------------------------------------
// Roll ranges and templates
// ---------------------------------------------------------------------------------------

use regex::Regex;
use std::sync::LazyLock;

static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)|(-?\d+(?:\.\d+)?)").unwrap());

/// "+(5-8) to Strength" and "+7 to Strength" both become "+# to Strength".
pub fn template(line: &str) -> String {
    RANGE.replace_all(line, "#").replace("+#", "#").replace("-#", "#")
}

/// Roll ranges of a mod line: fixed numbers come back as (n, n).
pub fn ranges(line: &str) -> Vec<(f64, f64)> {
    RANGE
        .captures_iter(line)
        .filter_map(|c| match (c.get(1), c.get(2), c.get(3)) {
            (Some(a), Some(b), _) => Some((a.as_str().parse().ok()?, b.as_str().parse().ok()?)),
            (_, _, Some(n)) => {
                let v: f64 = n.as_str().parse().ok()?;
                Some((v, v))
            }
            _ => None,
        })
        .collect()
}

/// Numbers in a rolled line.
pub fn values(line: &str) -> Vec<f64> {
    ranges(line).into_iter().map(|(a, _)| a).collect()
}

pub(super) fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Fill a ranged mod line at `t` (0 = min roll, 1 = max roll).
pub fn roll_line(line: &str, t: f64) -> String {
    RANGE
        .replace_all(line, |c: &regex::Captures| match (c.get(1), c.get(2)) {
            (Some(a), Some(b)) => {
                let (a, b): (f64, f64) = (a.as_str().parse().unwrap_or(0.0), b.as_str().parse().unwrap_or(0.0));
                let decimals = c[0].contains('.');
                let v = a + (b - a) * t.clamp(0.0, 1.0);
                if decimals { fmt_num((v * 100.0).round() / 100.0) } else { fmt_num(v.round()) }
            }
            _ => c[0].to_owned(),
        })
        .into_owned()
}
