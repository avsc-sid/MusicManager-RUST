use alphanumeric_sort::compare_str;
use audiotags::Tag;
use druid::{commands::*, widget::*, *};
use rayon::{prelude::{
    IndexedParallelIterator, IntoParallelRefIterator, ParallelBridge, ParallelIterator,
}, slice::ParallelSliceMut};
use regex::Regex;

#[derive(Clone, Data, Lens)]
struct AppState {
    folder: String,
    folder_load_progress: f64,
    edits_progress: f64,
    #[data(eq)]
    songs: Vec<Song>,
    view: u8,
}

#[derive(Clone, Data, Lens, PartialEq, Eq, PartialOrd, Ord)]
struct Song {
    file_name: String,
    title: String,
}

impl AppState {
    fn new() -> Self {
        Self {
            folder: String::new(),
            folder_load_progress: 0.0,
            edits_progress: 0.0,
            songs: Vec::new(),
            view: 0,
        }
    }
}

impl Song {
    fn new(file_name: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            file_name: file_name.into(),
            title: title.into(),
        }
    }
}

fn main() {
    let main_window = WindowDesc::new(build_ui())
        .title("Music Manager")
        .resizable(true)
        .set_position((500.0, 500.0))
        .set_window_state(druid::WindowState::Maximized);
    let data = AppState::new();
    AppLauncher::with_window(main_window)
        .delegate(Delegate)
        .launch(data)
        .expect("Failed to launch application");
}

fn build_ui() -> impl Widget<AppState> {
    let view_switcher = ViewSwitcher::new(
        |data: &AppState, _| data.view,
        |selector, data, _| match selector {
            0 => Box::new(startup_view()),
            1 => Box::new(song_view(data)),
            _ => Box::new(Label::new("How did we get here?")),
        },
    );

    Flex::column().with_child(view_switcher)
}

fn startup_view() -> impl Widget<AppState> {
    let dialog_options = FileDialogOptions::new()
        .select_directories()
        .title("Select Music Directory");

    let open_button = Button::from_label(
        Label::new("Open Folder")
            .with_text_size(24.0)
            .with_text_color(Color::from_hex_str("#DCDDDE").unwrap()),
    )
    .padding(20.0)
    .on_click(move |ctx, _data, _env| {
        ctx.submit_command(SHOW_OPEN_PANEL.with(dialog_options.clone()));
    });

    let file_path_box = TextBox::new()
        .lens(AppState::folder)
        .disabled_if(|_, _| true);

    Flex::column()
        .with_spacer(50.0)
        .with_child(open_button)
        .with_child(file_path_box)
}

fn song_view(data: &AppState) -> impl Widget<AppState> {
    let mut column = Flex::column();
    let songs = &data.songs;

    for song in songs {
        let name = Label::new(song.file_name.clone())
            .align_left();

        let fields = Flex::column().with_child(Label::new("Title"));
        let values = Flex::column().with_child(
            TextBox::new().with_placeholder("Song Title").lens(
                AppState::songs
                    .index(songs.par_iter().position_any(|i| i == song).unwrap())
                    .then(Song::title),
            ),
        );

        column.add_child(
            Flex::column()
                .with_child(
                    Flex::row()
                        .with_child(name)
                        .with_default_spacer()
                        .with_child(fields.padding(5.0))
                        .with_child(values)
                )
                .with_spacer(50.0)
        );
        column.add_default_spacer();
    }

    column
}

struct Delegate;

impl AppDelegate<AppState> for Delegate {
    fn command(
        &mut self,
        _ctx: &mut DelegateCtx,
        _target: Target,
        cmd: &Command,
        data: &mut AppState,
        _env: &Env,
    ) -> Handled {
        if let Some(file) = cmd.get(OPEN_FILE) {
            data.folder = file.path().to_string_lossy().to_string();

            let regex = Regex::new(r#"\.([a-zA-Z0-9]+)$"#).unwrap();
            data.songs = std::fs::read_dir(file.path())
                .unwrap()
                .par_bridge()
                .map(|i| {
                    let file = i.unwrap();
                    let file_name = file.file_name();
                    let name = file_name.to_string_lossy();
                    let tags = match regex.captures(&name).unwrap().get(0).unwrap().as_str() {
                        ".mp3" | ".flac" => Some(
                            Tag::new()
                                .read_from_path(file.path().to_string_lossy().to_string())
                                .unwrap(),
                        ),
                        _ => None,
                    };

                    tags.as_ref()?;
                    let tags = tags.unwrap();

                    Some(Song::new(name, tags.unwrap().title().unwrap_or("")))
                })
                .collect::<Vec<Option<Song>>>()
                .par_iter()
                .filter_map(|i| i.clone())
                .collect::<Vec<Song>>();

            data.songs.par_sort_by(|a, b| compare_str(a.file_name.as_str(), b.file_name.as_str()));

            data.view = 1;

            return Handled::Yes;
        }

        Handled::No
    }
}