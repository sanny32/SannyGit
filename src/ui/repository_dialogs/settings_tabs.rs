use crate::repository::{PushSubmodules, Settings};
use crate::ui::controls::icons::{self, Icon};
use eframe::egui::{self, ComboBox, Ui};

const TEXT_ENCODINGS: &[&str] = &[
    "UTF-8",
    "UTF-16",
    "UTF-16BE",
    "UTF-16LE",
    "US-ASCII",
    "ISO-8859-1",
    "ISO-8859-2",
    "ISO-8859-5",
    "ISO-8859-15",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "KOI8-R",
    "GB18030",
    "GBK",
    "Big5",
    "Shift_JIS",
    "EUC-JP",
    "EUC-KR",
];

pub(super) fn show(ui: &mut Ui, ctx: &egui::Context, settings: &mut Settings, tab: usize) {
    match tab {
        0 => user_and_encoding(ui, settings),
        1 => pull(ui, settings),
        2 => push(ui, settings),
        _ => signing(ui, ctx, settings),
    }
}

fn user_and_encoding(ui: &mut Ui, settings: &mut Settings) {
    let labels = ["Name:", "Email:", "Text File Encoding:"];
    let label_width = label_column_width(ui, &labels);
    let gap = 8.0;
    let field_width = (ui.available_width() - label_width - gap).max(80.0);
    let row_height = ui.spacing().interact_size.y;
    egui::Grid::new("repository.settings.identity")
        .num_columns(2)
        .spacing([gap, 8.0])
        .show(ui, |ui| {
            field_label(ui, "Name:", label_width, row_height);
            ui.add_sized(
                [field_width, row_height],
                crate::ui::controls::singleline(&mut settings.name),
            );
            ui.end_row();
            field_label(ui, "Email:", label_width, row_height);
            ui.add_sized(
                [field_width, row_height],
                crate::ui::controls::singleline(&mut settings.email),
            );
            ui.end_row();
            field_label(ui, "Text File Encoding:", label_width, row_height);
            encoding_combo(ui, settings, field_width);
            ui.end_row();
        });
}

fn pull(ui: &mut Ui, settings: &mut Settings) {
    ui.checkbox(
        &mut settings.prune,
        crate::i18n::tr_msg("Prune obsolete remote tracked branches"),
    );
    ui.checkbox(
        &mut settings.fetch_submodules,
        crate::i18n::tr_msg("Always fetch new commits, tags and branches from submodule"),
    );
    ui.checkbox(
        &mut settings.update_submodules,
        crate::i18n::tr_msg("Update registered submodules"),
    );
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.checkbox(
            &mut settings.initialize_submodules,
            crate::i18n::tr_msg("Initialize new submodules"),
        );
    });
}

fn push(ui: &mut Ui, settings: &mut Settings) {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr_msg("Submodule handling*:"));
        let width = ui.available_width();
        ComboBox::from_id_salt("repository.settings.push")
            .width(width)
            .selected_text(crate::i18n::tr_msg(settings.push_submodules.label()))
            .show_ui(ui, |ui| {
                for mode in [
                    PushSubmodules::Ignore,
                    PushSubmodules::Check,
                    PushSubmodules::OnDemand,
                ] {
                    ui.selectable_value(
                        &mut settings.push_submodules,
                        mode,
                        crate::i18n::tr_msg(mode.label()),
                    );
                }
            });
    });
    ui.label(crate::i18n::tr_msg(
        "* if repository commit references non-pushed submodule commit",
    ));
}

fn signing(ui: &mut Ui, ctx: &egui::Context, settings: &mut Settings) {
    // Same three columns as Preferences → External Tools: both fields share one
    // width, and the folder button occupies the last column.
    let label_width = 110.0;
    let column_gap = 12.0;
    let row_height = ui.spacing().interact_size.y;
    let field_width =
        (ui.available_width() - label_width - icons::BUTTON_SIZE - column_gap * 2.0).max(80.0);
    egui::Grid::new("repository.settings.signing")
        .num_columns(3)
        .spacing([column_gap, 6.0])
        .show(ui, |ui| {
            field_label(ui, "GPG Program:", label_width, row_height);
            ui.add_sized(
                [field_width, row_height],
                crate::ui::controls::singleline(&mut settings.gpg_program),
            );
            choose_program(ui, ctx, &mut settings.gpg_program);
            ui.end_row();
            field_label(ui, "Signing Key:", label_width, row_height);
            ui.add_sized(
                [field_width, row_height],
                crate::ui::controls::singleline(&mut settings.signing_key),
            );
            ui.label("");
            ui.end_row();
            ui.label("");
            ui.checkbox(
                &mut settings.sign_commits,
                crate::i18n::tr_msg("Sign all commits"),
            );
            ui.label("");
            ui.end_row();
        });
}

fn label_column_width(ui: &mut Ui, labels: &[&str]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts_mut(|fonts| {
        labels
            .iter()
            .map(|label| {
                fonts
                    .layout_no_wrap(
                        crate::i18n::tr_msg(label),
                        font.clone(),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
    })
    .ceil()
}

fn field_label(ui: &mut Ui, text: &str, width: f32, height: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(crate::i18n::tr_msg(text)).wrap_mode(egui::TextWrapMode::Extend),
            );
        },
    );
}

fn choose_program(ui: &mut Ui, ctx: &egui::Context, value: &mut String) {
    if !icons::button(ui, Icon::Folder, "Choose GPG program").clicked() {
        return;
    }
    let mut picker = rfd::FileDialog::new().set_title(crate::i18n::tr_msg("Choose GPG program"));
    if let Some(parent) = std::path::Path::new(value)
        .parent()
        .filter(|parent| parent.is_dir())
    {
        picker = picker.set_directory(parent);
    }
    if let Some(parent) = eframe::viewport_winit_window(ctx, ctx.viewport_id())
        .or_else(|| eframe::viewport_winit_window(ctx, egui::ViewportId::ROOT))
    {
        picker = picker.set_parent(&*parent);
    }
    if let Some(path) = picker.pick_file() {
        *value = path.to_string_lossy().into_owned();
    }
}

fn encoding_combo(ui: &mut Ui, settings: &mut Settings, width: f32) {
    let system_default = system_default_label();
    let extra = (!settings.encoding.is_empty()
        && !TEXT_ENCODINGS.contains(&settings.encoding.as_str()))
    .then(|| settings.encoding.clone());
    let selected = if settings.encoding.is_empty() {
        system_default.clone()
    } else {
        settings.encoding.clone()
    };
    ComboBox::from_id_salt("repository.settings.encoding")
        .width(width)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut settings.encoding, String::new(), system_default);
            for name in TEXT_ENCODINGS {
                ui.selectable_value(&mut settings.encoding, (*name).to_owned(), *name);
            }
            if let Some(extra) = extra {
                ui.selectable_value(&mut settings.encoding, extra.clone(), extra);
            }
        });
}

fn system_default_label() -> String {
    crate::i18n::tr_args(
        "System Default (%{name})",
        &[("name", &system_encoding_name())],
    )
}

fn system_encoding_name() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetACP() -> u32;
        }
        // SAFETY: GetACP takes no arguments and returns the process ANSI code page.
        let acp = unsafe { GetACP() };
        match acp {
            65001 => "UTF-8".to_owned(),
            932 => "MS932".to_owned(),
            936 => "GBK".to_owned(),
            949 => "MS949".to_owned(),
            950 => "Big5".to_owned(),
            20866 => "KOI8-R".to_owned(),
            _ => format!("Cp{acp}"),
        }
    }
    #[cfg(not(windows))]
    {
        "UTF-8".to_owned()
    }
}
