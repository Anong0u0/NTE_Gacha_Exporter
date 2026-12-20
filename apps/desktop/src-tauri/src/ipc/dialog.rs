use serde::Deserialize;

use super::{AppHandle, api_error, encode, respond};

#[derive(Deserialize)]
struct Filter {
    name: String,
    extensions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    title: String,
    default_path: Option<String>,
    filters: Vec<Filter>,
}

pub(crate) struct Dialog {
    save: bool,
    options: Options,
    app: AppHandle,
    id: u64,
}

pub(super) fn request(app: &AppHandle, command: &str, body: &str, id: u64) {
    match serde_json::from_str(body) {
        Ok(options) => app.dialog(Dialog {
            save: command == "save_file",
            options,
            app: app.clone(),
            id,
        }),
        Err(error) => respond(app, id, Err(api_error(error))),
    }
}

impl Dialog {
    pub fn show(self, window: &tao::window::Window) {
        let mut dialog = rfd::FileDialog::new()
            .set_parent(window)
            .set_title(self.options.title);
        if let Some(path) = self.options.default_path {
            dialog = dialog.set_file_name(path);
        }
        for filter in self.options.filters {
            dialog = dialog.add_filter(filter.name, &filter.extensions);
        }
        let file = if self.save {
            dialog.save_file()
        } else {
            dialog.pick_file()
        };
        respond(&self.app, self.id, encode(file));
    }
}
