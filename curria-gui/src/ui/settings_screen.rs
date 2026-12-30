use std::path::Path;
use std::time::SystemTime;

use curria::MODEL_CREDITS;
use curria::backups::Backup;
use curria::infra::config::KeyNotation;
use curria::song_tempo::{BpmKind, BpmOffer};
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{
    self, ACCENT, ON_ACCENT, PAGE_MARGIN, RAISED, SELECTED, SURFACE, TEXT, TEXT_MUTED,
};
use crate::state::{
    Area, BpmOfferLine, Confirming, LibraryState, bpm_offer_lines, counted, roughly, size,
    with_thousands,
};
use crate::ui::controls::{filled_button, outlined_button, plain_button};
use crate::ui::readiness_fields::ReadinessFields;
use crate::ui::words::{headline, section};

const WARNING: look::Rgb = 0xffb59c;

/// About, Sound, Song keys, Readiness bar, Library and Models, top to bottom.
pub struct SettingsScreen {
    state: Entity<LibraryState>,
    readiness: Entity<ReadinessFields>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let readiness = cx.new(|cx| ReadinessFields::new(state.clone(), window, cx));
        let opened = state.read(cx).navigation().is_open(&Area::Settings);
        let mut was_open = opened;
        let subscriptions = vec![
            cx.observe_in(&state, window, move |this, state, window, cx| {
                let open = state.read(cx).navigation().is_open(&Area::Settings);
                if open && !was_open {
                    this.readiness
                        .update(cx, |fields, cx| fields.show_saved(window, cx));
                }
                was_open = open;
                cx.notify();
            }),
        ];
        Self {
            state,
            readiness,
            _subscriptions: subscriptions,
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_about(&self) -> impl IntoElement + use<> {
        let credits = MODEL_CREDITS.iter().map(|credit| {
            muted(format!(
                "{} ({}): {}, {}",
                credit.name, credit.used_for, credit.source, credit.licence
            ))
        });
        card()
            .child(
                div()
                    .text_size(px(look::size::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(version_words()),
            )
            .child(muted(
                "Free software under the GNU General Public License, version 3 or later.",
            ))
            .children(credits)
    }

    fn render_sound(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings = self.state.read(cx).settings();
        let stand_in = settings.stand_in().map(str::to_string);
        let choices = settings
            .output_choices()
            .into_iter()
            .enumerate()
            .map(|(index, listed)| {
                let words = listed.words().to_string();
                choice(("output", index), words, listed.is_chosen).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let output = listed.output.clone();
                        this.change(cx, |state| state.choose_output(output));
                    },
                ))
            })
            .collect::<Vec<_>>();
        card()
            .gap(px(2.))
            .children(choices)
            .children(stand_in.map(|name| {
                div().text_color(rgb(WARNING)).child(format!(
                    "The chosen output is not connected, so sound plays through {name}."
                ))
            }))
    }

    fn render_song_keys(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.state.read(cx).key_notation();
        let choices = KeyNotation::ALL.map(|notation| {
            let id = SharedString::from(format!("keys-{}", notation.name()));
            choice(id, notation_words(notation).to_string(), notation == chosen).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.change(cx, |state| state.choose_key_notation(notation))
                }),
            )
        });
        card().gap(px(2.)).children(choices)
    }

    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let facts = state.settings().facts().cloned();
        let counts = format!(
            "{}, {}, {}",
            counted(state.tracks().len(), "song"),
            counted(
                state.tag_colours().names().len() + state.saved_sound_tags().len(),
                "tag"
            ),
            counted(state.set_entries().len(), "set"),
        );
        let confirming = state.settings().confirming().cloned();
        // Hidden songs are analyzed and listened to as well.
        let songs = state.tracks().with_hidden().len();
        let hidden = state.tracks().hidden().len();
        let updating = state.running_job().is_some();
        let Some(facts) = facts else {
            return card()
                .child(muted("Reading the library…"))
                .into_any_element();
        };
        let path = facts.library_path.clone();
        let backups = facts
            .backups
            .iter()
            .enumerate()
            .map(|(index, backup)| self.render_backup(index, backup, cx));
        let backups: Vec<AnyElement> = backups.collect();
        card()
            .child(fact_row(
                facts.library_path.display().to_string(),
                size(facts.library_bytes),
            ))
            .child(muted(counts))
            .child(
                h_flex().child(
                    outlined_button(
                        "view-hidden-songs",
                        format!("View hidden songs · {}", with_thousands(hidden)),
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change(cx, |state| state.open_area(Area::HiddenSongs))
                    })),
                ),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .flex_wrap()
                    .child(
                        filled_button("back-up", "Back up now", ACCENT, ON_ACCENT, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, LibraryState::back_up_library)
                            }),
                        ),
                    )
                    .child(
                        outlined_button("analyze-again", "Analyze all songs again…", cx)
                            .disabled(updating)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change(cx, |state| {
                                    state.ask_to(Confirming::AnalyzeAgain { songs })
                                })
                            })),
                    )
                    .child(
                        outlined_button("listen-again", "Listen to all songs again…", cx)
                            .disabled(updating)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change(cx, |state| {
                                    state.ask_to(Confirming::ListenAgain { songs })
                                })
                            })),
                    )
                    .child(show_in_finder("library-in-finder", path, cx))
                    .child(
                        plain_button("delete-library", "Delete library…", WARNING, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, |state| state.ask_to(Confirming::DeleteLibrary))
                            }),
                        ),
                    ),
            )
            .children(confirming.and_then(|action| self.render_confirming(&action, false, cx)))
            .child(self.render_bpm_offer(&facts.bpm_offer, cx))
            .child(
                div()
                    .pt(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(match backups.len() {
                        0 => "No backups yet".to_string(),
                        count => format!("Backups ({count}, newest first)"),
                    }),
            )
            .children(backups)
            .into_any_element()
    }

    /// Offer to write measured BPMs to Music, or say why it cannot.
    fn render_bpm_offer(&self, offer: &BpmOffer, cx: &mut Context<Self>) -> AnyElement {
        match offer {
            BpmOffer::Ready {
                sure: 0,
                estimated: 0,
            } => muted("Every song with a measured BPM has one in Music.").into_any_element(),
            BpmOffer::Ready { sure, estimated } => v_flex()
                .gap(px(8.))
                .children(
                    bpm_offer_lines(*sure, *estimated)
                        .into_iter()
                        .map(|line| self.render_bpm_offer_line(line, cx)),
                )
                .into_any_element(),
            BpmOffer::HomeCannot => {
                muted("Measured BPMs can only be written to Music.").into_any_element()
            }
            BpmOffer::NotReliable => {
                muted("Measured BPMs are not yet reliable enough to write.").into_any_element()
            }
        }
    }

    fn render_bpm_offer_line(&self, line: BpmOfferLine, cx: &mut Context<Self>) -> AnyElement {
        let kind = line.kind;
        let id = match kind {
            BpmKind::Sure => "write-bpms",
            BpmKind::Estimated => "write-estimated-bpms",
        };
        h_flex()
            .gap(px(10.))
            .items_center()
            .flex_wrap()
            .child(outlined_button(id, line.action, cx).on_click(cx.listener(
                move |this, _, _, cx| this.change(cx, |state| state.queue_bpm_writes(kind)),
            )))
            .child(muted(line.words))
            .into_any_element()
    }

    fn render_backup(&self, index: usize, backup: &Backup, cx: &mut Context<Self>) -> AnyElement {
        let chosen = backup.clone();
        h_flex()
            .gap(px(12.))
            .py(px(6.))
            .border_t_1()
            .border_color(rgb(RAISED))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(made_at(backup.made_at)),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(rgb(TEXT_MUTED))
                    .child(size(backup.size_bytes)),
            )
            .child(
                outlined_button(("restore", index), "Restore…", cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let backup = chosen.clone();
                        this.change(cx, |state| state.ask_to(Confirming::Restore(backup)))
                    },
                )),
            )
            .into_any_element()
    }

    fn render_models(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let bytes = state.settings().facts().map(|facts| facts.model_bytes);
        let confirming = state.settings().confirming().cloned();
        let folder = curria::model_files_folder().ok();
        card()
            .child(muted(match bytes {
                Some(0) => "The listening model is not downloaded.".to_string(),
                Some(bytes) => format!("The listening model uses {}.", size(bytes)),
                None => "Reading the model…".to_string(),
            }))
            .child(
                h_flex()
                    .gap(px(10.))
                    .children(folder.map(|folder| show_in_finder("models-in-finder", folder, cx)))
                    .child(
                        plain_button("delete-models", "Delete model…", WARNING, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, |state| state.ask_to(Confirming::DeleteModels))
                            }),
                        ),
                    ),
            )
            .children(confirming.and_then(|action| self.render_confirming(&action, true, cx)))
    }

    /// The question for `action`, shown in the section it belongs to.
    fn render_confirming(
        &self,
        action: &Confirming,
        in_models: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let estimate = action.estimate().map(roughly).unwrap_or_default();
        let (question, button, fill) = match action {
            Confirming::DeleteModels if in_models => (
                "Delete the listening model? It downloads again, about 2.2 GB, the next time \
                 it is needed."
                    .to_string(),
                "Delete model",
                WARNING,
            ),
            Confirming::DeleteLibrary if !in_models => (
                "Delete the library? Its songs, tags and sets are kept in a backup first. Your \
                 music app and your preferences are not touched."
                    .to_string(),
                "Delete library",
                WARNING,
            ),
            Confirming::Restore(backup) if !in_models => (
                format!(
                    "Restore the backup from {}? The library as it is now is kept in a backup \
                     first.",
                    made_at(backup.made_at)
                ),
                "Restore",
                WARNING,
            ),
            Confirming::AnalyzeAgain { songs } if !in_models => (
                format!(
                    "Measure tempo, key, intensity and the rest again for all {}? It takes \
                     {estimate}. Songs keep what they have until each is redone.",
                    counted(*songs, "song")
                ),
                "Analyze again",
                ACCENT,
            ),
            Confirming::ListenAgain { songs } if !in_models => (
                format!(
                    "Listen to all {} again with the listening model? It takes {estimate}. \
                     You can stop the update and it carries on next time.",
                    counted(*songs, "song")
                ),
                "Listen again",
                ACCENT,
            ),
            _ => return None,
        };
        Some(
            v_flex()
                .gap(px(10.))
                .p(px(16.))
                .rounded(px(12.))
                .bg(rgb(SELECTED))
                .child(question)
                .child(
                    h_flex()
                        .gap(px(10.))
                        .child(
                            filled_button("confirm", button, fill, ON_ACCENT, cx).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.change(cx, LibraryState::confirm)
                                }),
                            ),
                        )
                        .child(plain_button("cancel-confirm", "Cancel", TEXT, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, LibraryState::cancel_confirming)
                            }),
                        )),
                )
                .into_any_element(),
        )
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .max_w(px(760.))
                    .px(px(PAGE_MARGIN))
                    .pt(px(28.))
                    .pb(px(40.))
                    .gap(px(28.))
                    .child(headline("Settings".into(), look::size::TAG))
                    .child(group(
                        section("About", "Which Curria this is."),
                        self.render_about(),
                    ))
                    .child(group(
                        section("Sound", "Where songs play."),
                        self.render_sound(cx),
                    ))
                    .child(group(
                        section("Song keys", "How each song’s key is written."),
                        self.render_song_keys(cx),
                    ))
                    .child(group(
                        section(
                            "Readiness bar",
                            "What a personal tag must reach before Curria trusts its suggestions.",
                        ),
                        card().child(self.readiness.clone()),
                    ))
                    .child(group(
                        section(
                            "Library",
                            "Your songs, tags and sets. Backups never include your music files.",
                        ),
                        self.render_library(cx),
                    ))
                    .child(group(
                        section("Listening model", "What Curria listens with."),
                        self.render_models(cx),
                    )),
            )
    }
}

fn notation_words(notation: KeyNotation) -> &'static str {
    match notation {
        KeyNotation::Camelot => "Camelot, such as 8A",
        KeyNotation::Musical => "Musical, such as Am",
        KeyNotation::Both => "Both, such as 8A Am",
    }
}

/// `Curria 0.2.0`, with `(Dev)` for any build not made for release.
fn version_words() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match option_env!("CURRIA_RELEASE") {
        Some(_) => format!("Curria {version}"),
        None => format!("Curria {version} (Dev)"),
    }
}

/// `2026-12-22 14:05`, in UTC.
fn made_at(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}

/// The calendar date `days` after 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn group(heading: impl IntoElement, body: impl IntoElement) -> impl IntoElement {
    v_flex().gap(px(12.)).child(heading).child(body)
}

fn card() -> gpui_kit::Div {
    v_flex()
        .gap(px(12.))
        .px(px(24.))
        .py(px(18.))
        .rounded(px(18.))
        .bg(rgb(SURFACE))
}

fn muted(words: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(rgb(TEXT_MUTED)).child(words.into())
}

fn fact_row(left: String, right: String) -> impl IntoElement {
    h_flex()
        .gap(px(12.))
        .child(div().flex_1().min_w_0().truncate().child(left))
        .child(div().flex_none().text_color(rgb(TEXT_MUTED)).child(right))
}

/// One of several to choose, marked when it is the one chosen.
fn choice(
    id: impl Into<gpui_kit::ElementId>,
    words: String,
    chosen: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let mark = if chosen { "●" } else { "○" };
    h_flex()
        .id(id)
        .gap(px(10.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(10.))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(RAISED)))
        .when(chosen, |row| row.bg(rgb(SELECTED)))
        .child(
            div()
                .text_color(rgb(if chosen { ACCENT } else { TEXT_MUTED }))
                .child(mark),
        )
        .child(words)
}

fn show_in_finder(
    id: &'static str,
    path: impl AsRef<Path> + 'static,
    cx: &mut Context<SettingsScreen>,
) -> gpui_kit::component::button::Button {
    outlined_button(id, "Show in Finder", cx).on_click(move |_, _, _| {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path.as_ref())
            .spawn();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_backup_time_reads_as_a_date_and_time() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_034_700);

        assert_eq!(made_at(time), "2026-12-23 14:05 UTC");
    }

    #[test]
    fn a_development_build_is_marked_dev() {
        assert!(version_words().ends_with("(Dev)"));
    }
}
