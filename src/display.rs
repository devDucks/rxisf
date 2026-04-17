use std::collections::HashMap;

/// Per-channel display stretch parameters for an MTF stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStretch {
    pub midtones: f64,
    pub shadows: f64,
    pub highlights: f64,
    pub low_range: f64,
    pub high_range: f64,
}

impl Default for ChannelStretch {
    fn default() -> Self {
        Self {
            midtones: 0.5,
            shadows: 0.0,
            highlights: 1.0,
            low_range: 0.0,
            high_range: 1.0,
        }
    }
}

/// Display stretch function applied to an image for rendering.
///
/// XISF stores multi-channel values as comma-separated lists in each
/// attribute: `m="0.001,0.002,0.003"` encodes three midtones values.
/// Single-value attributes apply to all channels.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayFunction {
    /// Per-channel stretch parameters (1 for grayscale, 3+ for colour).
    pub channels: Vec<ChannelStretch>,
}

impl DisplayFunction {
    pub fn from_attrs(attrs: &HashMap<String, String>) -> Self {
        let m = parse_csv(attrs.get("m").map(String::as_str).unwrap_or("0.5"));
        let s = parse_csv(attrs.get("s").map(String::as_str).unwrap_or("0"));
        let h = parse_csv(attrs.get("h").map(String::as_str).unwrap_or("1"));
        let lr = parse_csv(attrs.get("lr").map(String::as_str).unwrap_or("0"));
        let hr = parse_csv(attrs.get("hr").map(String::as_str).unwrap_or("1"));

        let n = [m.len(), s.len(), h.len(), lr.len(), hr.len()]
            .into_iter()
            .max()
            .unwrap_or(1)
            .max(1);

        let channels = (0..n)
            .map(|i| ChannelStretch {
                midtones: get_or_last(&m, i, 0.5),
                shadows: get_or_last(&s, i, 0.0),
                highlights: get_or_last(&h, i, 1.0),
                low_range: get_or_last(&lr, i, 0.0),
                high_range: get_or_last(&hr, i, 1.0),
            })
            .collect();

        Self { channels }
    }
}

fn parse_csv(s: &str) -> Vec<f64> {
    s.split(',')
        .filter_map(|t| t.trim().parse::<f64>().ok())
        .collect()
}

fn get_or_last(v: &[f64], i: usize, default: f64) -> f64 {
    v.get(i)
        .copied()
        .or_else(|| v.last().copied())
        .unwrap_or(default)
}

/// Color filter array (CFA) / Bayer mosaic pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorFilterArray {
    /// CFA pattern string, e.g. `"RGGB"`, `"BGGR"`.
    pub pattern: String,
    /// Width of the repeating unit cell in pixels.
    pub width: u32,
    /// Height of the repeating unit cell in pixels.
    pub height: u32,
    /// Optional human-readable name.
    pub name: Option<String>,
}

impl ColorFilterArray {
    pub fn from_attrs(attrs: &HashMap<String, String>) -> Self {
        let width = attrs.get("width").and_then(|v| v.parse().ok()).unwrap_or(2);
        let height = attrs
            .get("height")
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);
        Self {
            pattern: attrs.get("pattern").cloned().unwrap_or_default(),
            width,
            height,
            name: attrs.get("name").cloned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn display_function_single_channel() {
        let a = attrs(&[
            ("m", "0.00001"),
            ("s", "-2.8"),
            ("h", "1"),
            ("lr", "0"),
            ("hr", "1"),
        ]);
        let df = DisplayFunction::from_attrs(&a);
        assert_eq!(df.channels.len(), 1);
        assert!((df.channels[0].midtones - 0.00001).abs() < 1e-10);
        assert!((df.channels[0].shadows - (-2.8)).abs() < 1e-10);
        assert!((df.channels[0].highlights - 1.0).abs() < 1e-10);
    }

    #[test]
    fn display_function_multi_channel() {
        let a = attrs(&[
            ("m", "0.001,0.002,0.003"),
            ("s", "0,0,0"),
            ("h", "1,1,1"),
            ("lr", "0,0,0"),
            ("hr", "1,1,1"),
        ]);
        let df = DisplayFunction::from_attrs(&a);
        assert_eq!(df.channels.len(), 3);
        assert!((df.channels[0].midtones - 0.001).abs() < 1e-10);
        assert!((df.channels[2].midtones - 0.003).abs() < 1e-10);
    }

    #[test]
    fn display_function_defaults() {
        let df = DisplayFunction::from_attrs(&HashMap::new());
        assert_eq!(df.channels.len(), 1);
        assert_eq!(df.channels[0], ChannelStretch::default());
    }

    #[test]
    fn display_function_broadcast_last() {
        // Single shadow value should broadcast to all channels derived from m
        let a = attrs(&[("m", "0.1,0.2,0.3"), ("s", "-1.0")]);
        let df = DisplayFunction::from_attrs(&a);
        assert_eq!(df.channels.len(), 3);
        for ch in &df.channels {
            assert!((ch.shadows - (-1.0)).abs() < 1e-10);
        }
    }

    #[test]
    fn cfa_bayer_rggb() {
        let a = attrs(&[
            ("pattern", "RGGB"),
            ("width", "2"),
            ("height", "2"),
            ("name", "Bayer RGGB"),
        ]);
        let cfa = ColorFilterArray::from_attrs(&a);
        assert_eq!(cfa.pattern, "RGGB");
        assert_eq!(cfa.width, 2);
        assert_eq!(cfa.height, 2);
        assert_eq!(cfa.name.as_deref(), Some("Bayer RGGB"));
    }

    #[test]
    fn cfa_defaults() {
        let a = attrs(&[("pattern", "GRBG")]);
        let cfa = ColorFilterArray::from_attrs(&a);
        assert_eq!(cfa.width, 2);
        assert_eq!(cfa.height, 2);
        assert!(cfa.name.is_none());
    }
}
