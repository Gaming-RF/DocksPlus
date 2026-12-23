//! Lyrics rows of the Island page: where lyrics come from, and the user's own Spicy Lyrics key (add, remove).

use std::rc::Rc;

use adw::prelude::*;
use dp_client::LyricsSource;

use crate::settings_core::Ctx;
use crate::settings_rows::{button_row, group, Reload};

pub struct Rows {
    pub group: adw::PreferencesGroup,
    pub reload: Reload,
}

fn status(s: &LyricsSource) -> &str {
    if s.saving {
        return "Saving your key… Your keyring may ask for its password.";
    }
    match (s.problem.as_deref(), s.spicy_lyrics) {
        (Some("no_keyring"), true) => "Your keyring did not answer. Using LRCLIB until it does.",
        (Some("no_keyring"), false) => "The key was not saved: no system keyring answered.",
        (Some("locked"), true) => "Your keyring is locked. Using LRCLIB until you unlock it.",
        (Some("locked"), false) => "The key was not saved: your keyring stayed locked.",
        (Some("missing"), _) => "Your key is no longer in the keyring. Add it again.",
        (Some("refused"), _) => "Spicy Lyrics refused this key. Using LRCLIB for now.",
        (_, true) => "Spicy Lyrics first, LRCLIB when it has nothing",
        (_, false) => "LRCLIB",
    }
}

pub fn rows(ctx: &Ctx) -> Rows {
    let group = group(
        "Lyrics",
        "Looked up when a Lyrics tab or widget shows. The song (artist, title, album, length or Spotify id) is sent to the source.",
    );
    let (source, remove) = button_row("Source", "", "Remove Key");
    let entry = adw::PasswordEntryRow::builder()
        .title("Your Spicy Lyrics secret key (sl_sk_…)")
        .show_apply_button(true)
        .build();
    entry.set_tooltip_text(Some(
        "Optional. From your own Server app at developers.spicylyrics.org; kept in your system keyring.",
    ));
    group.add(&source);
    group.add(&entry);

    let show: Rc<dyn Fn(LyricsSource)> = {
        let (source, remove, entry) = (source.clone(), remove.clone(), entry.clone());
        Rc::new(move |s| {
            source.set_subtitle(status(&s));
            remove.set_visible(s.spicy_lyrics);
            entry.set_sensitive(!s.saving);
        })
    };
    let set = {
        let (ctx, show) = (ctx.clone(), show.clone());
        move |key: String| {
            let show = show.clone();
            ctx.call(
                move |cl| async move { cl.lyrics_set_key(&key).await },
                move |s| show(s),
            );
        }
    };
    {
        let set = set.clone();
        entry.connect_apply(move |e| {
            let key = e.text().trim().to_string();
            if !key.is_empty() {
                set(key);
            }
            e.set_text("");
        });
    }
    remove.connect_clicked(move |_| set(String::new()));
    let reload: Reload = {
        let ctx = ctx.clone();
        Rc::new(move || {
            let show = show.clone();
            ctx.call(
                |cl| async move { cl.lyrics_source().await },
                move |s| show(s),
            );
        })
    };
    Rows { group, reload }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_happens_now() {
        let s = |spicy, problem: Option<&str>| LyricsSource {
            spicy_lyrics: spicy,
            saving: false,
            problem: problem.map(str::to_string),
        };
        assert_eq!(status(&s(false, None)), "LRCLIB");
        assert!(status(&s(true, None)).starts_with("Spicy Lyrics first"));
        assert!(status(&s(false, Some("locked"))).contains("not saved"));
        assert!(status(&s(true, Some("refused"))).contains("refused"));
    }
}
