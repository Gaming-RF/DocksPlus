//! dp-widgets: what each desktop widget shows (a Face: kind, text, bars, cells, palette) from plain inputs. Shells only draw faces.

pub mod calc;
mod faces_agenda;
mod faces_day;
mod faces_dev;
mod faces_devtools;
mod faces_focus;
mod faces_hardware;
mod faces_screen;
mod faces_system;
mod faces_tasks;
mod faces_time;
pub mod jobs;
pub mod quick;
mod quick_text;
pub mod quick_words;
pub mod screen;
pub mod time;

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A desktop widget from catalog/widgets.toml (entries with "desk").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Def {
    pub id: String,
    pub name: String,
    pub group: String,
    #[serde(default)]
    pub sizes: Vec<String>,
    #[serde(default)]
    pub surfaces: Vec<String>,
    #[serde(default)]
    pub os: Vec<String>,
    /// From catalog/widget-options.toml (filled after loading).
    #[serde(default)]
    pub options: Vec<OptionDef>,
}

/// Matches `type.WidgetOptionDef`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionDef {
    pub key: String,
    pub label: String,
    pub hint: String,
    pub kind: String,
}

#[derive(Deserialize)]
struct OptionRow {
    widgets: Vec<String>,
    #[serde(flatten)]
    def: OptionDef,
}

#[derive(Deserialize)]
struct OptionsFile {
    option: Vec<OptionRow>,
}

#[derive(Deserialize)]
struct Catalog {
    widget: Vec<Def>,
}

/// Desktop widgets for an os ("linux" | "mac").
pub fn desk(os: &str) -> Vec<&'static Def> {
    static C: OnceLock<Catalog> = OnceLock::new();
    let c = C.get_or_init(|| {
        let mut c: Catalog =
            toml::from_str(include_str!("../../../catalog/widgets.toml")).expect("widgets.toml");
        let opts: OptionsFile =
            toml::from_str(include_str!("../../../catalog/widget-options.toml"))
                .expect("widget-options.toml");
        for w in &mut c.widget {
            w.options = opts
                .option
                .iter()
                .filter(|o| o.widgets.contains(&w.id))
                .map(|o| o.def.clone())
                .collect();
        }
        c
    });
    c.widget
        .iter()
        .filter(|w| {
            w.surfaces.iter().any(|s| s == "desk")
                && (w.os.is_empty() || w.os.iter().any(|o| o == os))
        })
        .collect()
}

pub const APPEARANCES: &[&str] = &["light", "dark", "clear", "tinted"];

/// Matches `type.WidgetPalette`; colours are CSS strings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub bg: String,
    pub fg: String,
    pub dim: String,
    pub accent: String,
    /// Clear / Tinted: blur what is behind (shells that cannot blur draw bg as is).
    pub blur: bool,
}

pub fn palette(appearance: &str) -> Palette {
    let p = |bg: &str, fg: &str, dim: &str, accent: &str, blur| Palette {
        bg: bg.into(),
        fg: fg.into(),
        dim: dim.into(),
        accent: accent.into(),
        blur,
    };
    match appearance {
        "light" => p(
            "rgba(246,246,248,0.94)",
            "#1c1c1e",
            "#5f5f66",
            "#0a63d1",
            false,
        ),
        "clear" => p(
            "rgba(20,20,24,0.30)",
            "#ffffff",
            "rgba(255,255,255,0.78)",
            "#ffffff",
            true,
        ),
        "tinted" => p(
            "rgba(10,70,160,0.55)",
            "#ffffff",
            "rgba(255,255,255,0.80)",
            "#9fd0ff",
            true,
        ),
        _ => p(
            "rgba(30,30,32,0.92)",
            "#f5f5f7",
            "#a1a1a8",
            "#0A84FF",
            false,
        ),
    }
}

/// One cell of a grid (calendar day, year dot). mark: 0 normal, 1 dim, 2 today/accent, 3 filled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub label: String,
    pub mark: u32,
}

/// Matches `type.WidgetFace` (id is the instance's, filled in by the core).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Face {
    pub id: String,
    pub widget: String,
    pub size: String,
    /// clock | figure | ring | bars | list | grid | image | text | unavailable
    pub kind: String,
    pub title: String,
    pub value: String,
    pub detail: String,
    pub progress: Option<f64>,
    pub lines: Vec<String>,
    pub bars: Vec<f64>,
    pub cells: Vec<Cell>,
    pub cols: u32,
    /// clock: analog | digital | flip | minimal | numerals | modular | sky | day_night
    pub style: String,
    /// Local file to show (photo frame).
    pub image: Option<String>,
    /// Redraw every couple of seconds (live data); else once a minute.
    pub live: bool,
    /// Providers the shell must watch for this face.
    pub needs: Vec<String>,
    pub palette: Option<Palette>,
    /// Click runs the first; the card menu lists all.
    pub actions: Vec<Action>,
}

/// Matches `type.WidgetAction`: an API command the shell runs. Args holding "{text}" ask for text first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Action {
    pub label: String,
    pub method: String,
    pub args: String,
}

pub fn action(label: &str, method: &str, args: Value) -> Action {
    Action {
        label: label.into(),
        method: method.into(),
        // Keys sorted, whatever serde_json's map order is in this build.
        args: match args {
            Value::Object(m) => {
                serde_json::to_string(&m.into_iter().collect::<std::collections::BTreeMap<_, _>>())
                    .unwrap_or_default()
            }
            v => v.to_string(),
        },
    }
}

/// Everything a face may read. Samples are the API's JSON (BatterySample, CpuSample…).
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    pub now_ms: i64,
    pub offset_min: i64,
    pub samples: std::collections::BTreeMap<String, Value>,
    pub timers: Vec<Value>,
    pub notes: Vec<Value>,
    pub media: Option<Value>,
    /// Image files of a photo frame's folder (the core lists them).
    pub photos: Vec<String>,
    /// Upcoming calendar events (`CalEvent` JSON), soonest first.
    pub calendar: Vec<Value>,
    /// `Lyrics` of the current track, when something asked for them.
    pub lyrics: Option<Value>,
    /// (image path, modified ms) of an On This Day folder.
    pub photo_dates: Vec<(String, i64)>,
    /// The shared `Stopwatch`.
    pub stopwatch: Option<Value>,
    /// `TodoItem`s, open first.
    pub todos: Vec<Value>,
    /// Focus stretches of the last 7 local days (the open one ends now).
    pub usage: Vec<screen::Use>,
    /// The instance being drawn (actions name it).
    pub instance: String,
    /// Cached job results by `jobs::key` (absent until the first answer).
    pub jobs: std::collections::BTreeMap<String, Value>,
}

impl Inputs {
    pub fn sample(&self, id: &str) -> Option<&Value> {
        self.samples.get(id)
    }
}

/// Instance options (city offset, countdown date, folder…).
pub type Options = [(String, String)];

pub fn opt<'a>(o: &'a Options, key: &str) -> Option<&'a str> {
    o.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

/// How many rows / bars a size has room for.
pub fn rows(size: &str) -> usize {
    match size {
        "S" => 3,
        "M" => 4,
        "L" => 9,
        _ => 12,
    }
}

/// The face of one widget instance. Unknown widgets give None.
pub fn face(widget: &str, size: &str, appearance: &str, o: &Options, i: &Inputs) -> Option<Face> {
    let def = desk("linux")
        .into_iter()
        .chain(desk("mac"))
        .find(|d| d.id == widget)?;
    // A catalog widget with no face yet says so instead of vanishing.
    let mut f = faces_time::face(widget, size, o, i)
        .or_else(|| faces_day::face(widget, size, o, i))
        .or_else(|| faces_focus::face(widget, size, o, i))
        .or_else(|| faces_system::face(widget, size, o, i))
        .or_else(|| faces_agenda::face(widget, size, o, i))
        .or_else(|| faces_hardware::face(widget, size, o, i))
        .or_else(|| faces_dev::face(widget, size, o, i))
        .or_else(|| faces_tasks::face(widget, size, o, i))
        .or_else(|| faces_screen::face(widget, size, o, i))
        .or_else(|| faces_devtools::face(widget, size, o, i))
        .unwrap_or_else(|| Face {
            kind: "unavailable".into(),
            detail: "Not available yet".into(),
            ..Face::default()
        });
    if f.title.is_empty() {
        f.title = opt(o, "label").unwrap_or(&def.name).to_string();
    }
    f.widget = widget.into();
    f.size = size.into();
    f.palette = Some(palette(appearance));
    // Clocks count seconds from progress; everything else shows it as a ring or bar, where 0.1 % steps are invisible.
    // Rounding keeps an unchanged face unchanged between fetches, so shells don't rebuild it (moon, year, daylight…).
    if f.kind != "clock" {
        f.progress = f.progress.map(|p| (p * 1000.0).round() / 1000.0);
    }
    Some(f)
}

pub(crate) fn pct(v: f64) -> String {
    format!("{:.0}%", v)
}

pub(crate) fn bytes(b: f64) -> String {
    match b {
        b if b >= 1e12 => format!("{:.1} TB", b / 1e12),
        b if b >= 1e9 => format!("{:.0} GB", b / 1e9),
        b if b >= 1e6 => format!("{:.0} MB", b / 1e6),
        b => format!("{:.0} kB", b / 1e3),
    }
}

pub(crate) fn rate(bps: f64) -> String {
    format!("{}/s", bytes(bps))
}
