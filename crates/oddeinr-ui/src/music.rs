//! The YouTube / YouTube Music workspace switch.

use super::{Action, View};

fn id() -> egui::Id {
    egui::Id::unique("workspace-music")
}

/// Music stays open until the YouTube side navigates to another view.
pub(super) fn active(ctx: &egui::Context, view: View) -> bool {
    ctx.data(|data| data.get_temp::<Option<View>>(id()))
        .flatten()
        == Some(view)
}

/// The menu under the brand mark.
pub(super) fn menu(response: &egui::Response, view: View, actions: &mut Vec<Action>) {
    egui::Popup::menu(response).show(|ui| {
        ui.set_min_width(180.0);
        let music = active(ui.ctx(), view);
        if ui.selectable_label(!music, "YouTube").clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(id(), None::<View>));
            actions.push(Action::Navigate(View::Home));
        }
        if ui.selectable_label(music, "YouTube Music").clicked() {
            ui.ctx().data_mut(|data| data.insert_temp(id(), Some(view)));
        }
    });
}

pub(super) fn show(ui: &mut egui::Ui, locale: oddeinr_i18n::Locale) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("YouTube Music");
        ui.label(
            oddeinr_i18n::gettext(locale, "Search, queue and lyrics are not connected yet.")
                .as_ref(),
        );
    });
}
