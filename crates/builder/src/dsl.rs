//! The micro-framework behind the builder's front-ends.
//!
//! [`options!`] turns one declarative list of settings into everything the
//! application needs:
//!
//! * `Options` — the typed description of a single packaging run,
//! * `Cli` — an `argh` command line where every setting is an optional flag that
//!   falls back to the default declared in the list,
//! * `Gui` — a `native-windows-gui` form where every setting is a labelled editor,
//!   laid out by [`GridFlow`] instead of hand-written grid coordinates.
//!
//! A setting is one line. The leading keyword picks the widget, the rest is the
//! rust field and its default:
//!
//! ```ignore
//! options! {
//!     window: { title: "Conduit Builder", size: (540, 500), columns: 4 },
//!     about: "Package a web application into a single .exe",
//!     action: crate::package::build,
//!
//!     /// Shown as the form label and as the `--runtime` help.
//!     file "Runtime" runtime: PathBuf = "conduit-runtime.exe" "Executable (*.exe)|Any (*.*)";
//!     text "Name" name: String = "My app";
//!     number "Width" width: u16 = 1280;
//!     check "Release" release: bool = false;
//! }
//! ```
//!
//! Kinds:
//!
//! | kind     | editor                        | grid group            |
//! |----------|-------------------------------|-----------------------|
//! | `file`   | text + open file dialog       | label, editor, `...`  |
//! | `save`   | text + save file dialog       | label, editor, `...`  |
//! | `dir`    | text + open directory dialog  | label, editor, `...`  |
//! | `text`   | text                          | label, editor         |
//! | `number` | text, parsed into the type    | two settings per row  |
//! | `check`  | checkbox                      | four settings per row |
//!
//! The kind also decides how the value reaches the command line: `check` becomes
//! a switch, everything else an option. A checked setting therefore has to start
//! unchecked, because an argh switch cannot express a default of `true`.

use std::fmt::Display;
use std::path::PathBuf;
use std::str::FromStr;

use eyre::{Result, eyre};
use native_windows_gui as nwg;

/// Bridges a setting's rust type with the literal written in the DSL.
///
/// A trait instead of `into()`, because the type of an integer literal that only
/// has to satisfy `Into<u16>` is ambiguous.
pub trait Setting: Sized {
    type Source;

    fn from_source(source: Self::Source) -> Self;
}

impl Setting for PathBuf {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        PathBuf::from(source)
    }
}

impl Setting for String {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        source.to_string()
    }
}

impl Setting for bool {
    type Source = bool;

    fn from_source(source: Self::Source) -> Self {
        source
    }
}

impl Setting for u16 {
    type Source = u16;

    fn from_source(source: Self::Source) -> Self {
        source
    }
}

impl Setting for u32 {
    type Source = u32;

    fn from_source(source: Self::Source) -> Self {
        source
    }
}

/// Reads a setting back out of a text editor, naming the one that failed.
pub fn read<T: FromStr>(input: &nwg::TextInput, label: &str) -> Result<T>
where
    T::Err: Display,
{
    let text = input.text().trim().to_string();
    if text.is_empty() {
        return Err(eyre!("{label} is missing"));
    }

    text.parse()
        .map_err(|err: T::Err| eyre!("{label} is invalid: {err}"))
}

/// Reads the state of a checkbox setting.
pub fn flag(check: &nwg::CheckBox) -> bool {
    check.check_state() == nwg::CheckBoxState::Checked
}

/// Places form controls on a grid without spelling out row and column numbers.
///
/// `native-windows-derive` only accepts integer literals inside
/// `#[nwg_layout_item]`, which a declarative macro cannot count. Rows are
/// therefore assigned here, once the controls exist.
pub struct GridFlow<'a> {
    grid: &'a nwg::GridLayout,
    columns: u32,
    row: u32,
    column: u32,
}

impl<'a> GridFlow<'a> {
    pub fn new(grid: &'a nwg::GridLayout, columns: u32) -> Self {
        Self {
            grid,
            columns,
            row: 0,
            column: 0,
        }
    }

    /// Reserves `span` columns for one setting, wrapping to the next row when the
    /// current one has no room left for it.
    pub fn group(&mut self, span: u32) -> &mut Self {
        if self.column + span > self.columns {
            self.row += 1;
            self.column = 0;
        }

        self
    }

    /// Places the next control of the open group.
    pub fn cell<W: Into<nwg::ControlHandle>>(&mut self, span: u32, child: W) -> &mut Self {
        let item = nwg::GridLayoutItem::new(child, self.column, self.row, span, 1);
        self.grid.add_child_item(item);
        self.column += span;

        self
    }

    /// Closes the open group, moving on once the row is full.
    pub fn end(&mut self) -> &mut Self {
        if self.column >= self.columns {
            self.row += 1;
            self.column = 0;
        }

        self
    }
}

/// Declares the settings once and generates `Options`, `Cli` and `Gui` from them.
#[macro_export]
macro_rules! options {
    (
        window: { title: $title:literal, size: $size:tt, columns: $columns:literal },
        about: $about:literal,
        action: $action:path,
        $($fields:tt)*
    ) => {
        $crate::options!(@field_list $title $size $columns $about $action [] $($fields)*);
    };

    // ------------------------------------------------------------------
    // Parsing. Every kind collapses into one canonical tuple, so the
    // generating rules never see the kind keyword again:
    //
    //   ( docs... label name type default widget span editor picker )
    // ------------------------------------------------------------------

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* text $label:literal $name:ident : $ty:tt = $default:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name $ty $default entry 4 3 [none])]
            $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* number $label:literal $name:ident : $ty:tt = $default:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name $ty $default num 2 1 [none])]
            $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* file $label:literal $name:ident : $ty:tt = $default:literal $filter:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name $ty $default entry 4 2 [picker Open "Pick " $filter])]
            $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* save $label:literal $name:ident : $ty:tt = $default:literal $filter:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name $ty $default entry 4 2 [picker Save "Save " $filter])]
            $($rest)*
        );
    };

    // nwg splits filters on '|' and requires "Name(pattern)" per chunk, so the
    // directory picker carries a placeholder the parser accepts.
    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* dir $label:literal $name:ident : $ty:tt = $default:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name $ty $default entry 4 2 [picker OpenDirectory "Pick " "Folder (*)"])]
            $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* check $label:literal $name:ident : bool = false ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ($(#[$attr])* $label $name bool false toggle 1 1 [none])]
            $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        $(#[$attr:meta])* check $label:literal $name:ident : bool = true ;
        $($rest:tt)*) =>
    {
        $crate::options!(@switch_cannot_default_to_true);
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]) => {
        $crate::options!(@emit $title $size $columns $about $action $($done)*);
    };

    (@switch_cannot_default_to_true) => {
        compile_error!("A checked setting is a command line switch, so it cannot default to true");
    };

    // ------------------------------------------------------------------
    // Generation
    // ------------------------------------------------------------------

    // `$action` is a `tt` rather than a `path` here: a path fragment may not be
    // followed by the field list.
    (@emit $title:literal $size:tt $columns:literal $about:literal $action:tt
        $($fields:tt)*) =>
    {
        $crate::options!(@option_fields [] $($fields)*);
        $crate::options!(@option_defaults [] $($fields)*);
        $crate::options!(@cli_struct $about [] $($fields)*);
        $crate::options!(@cli_impl self options [] $($fields)*);
        $crate::options!(@gui_fields $title $size [] $($fields)*);
        $crate::options!(@gui_layout $columns self flow [] $($fields)*);
        $crate::options!(@gui_read self [] $($fields)*);
        $crate::options!(@gui_pick [] $($fields)*);

        impl Gui {
            /// Shows the form and blocks until its window is closed.
            pub fn run() {
                nwg::init().expect("Failed to init Native Windows GUI");
                nwg::Font::set_global_family("Segoe UI").expect("Failed to set the default font");

                let _form = Gui::build_ui(Gui::default()).expect("Failed to build the UI");
                _form.layout();

                nwg::dispatch_thread_events();
            }

            fn build(&self) {
                $crate::dsl::gui::report(
                    &self.window,
                    &self.status,
                    self.read().and_then(|options| ($action)(&options)),
                );
            }
        }
    };

    // ---- Options ----

    (@option_fields [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@option_fields [$($acc)* $(#[$attr])* pub $name: $ty,] $($rest)*);
    };

    (@option_fields [$($acc:tt)*]) => {
        /// Everything one packaging run needs, whichever front-end collected it.
        #[derive(Clone, Debug)]
        pub struct Options {
            $($acc)*
        }
    };

    (@option_defaults [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@option_defaults
            [$($acc)* $name: <$ty as $crate::dsl::Setting>::from_source($default),]
            $($rest)*
        );
    };

    (@option_defaults [$($acc:tt)*]) => {
        impl Default for Options {
            fn default() -> Self {
                Self {
                    $($acc)*
                }
            }
        }
    };

    // ---- Cli ----

    (@cli_struct $about:literal [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_struct $about
            [$($acc)* $(#[$attr])* #[argh(switch)] pub $name: bool,]
            $($rest)*
        );
    };

    (@cli_struct $about:literal [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_struct $about
            [$($acc)* $(#[$attr])* #[argh(option)] pub $name: Option<$ty>,]
            $($rest)*
        );
    };

    (@cli_struct $about:literal [$($acc:tt)*]) => {
        /// Command line view of [`Options`], where a flag the user left out keeps
        /// the default declared next to the setting.
        #[derive(argh::FromArgs)]
        #[argh(description = $about)]
        pub struct Cli {
            $($acc)*
        }
    };

    // `self` and every local the generated statements touch are threaded through
    // as parameters: a binding written in one rule of a recursive macro is not the
    // same binding as the one the rule that declares it writes.

    (@cli_impl $self:tt $options:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_impl $self $options
            [$($acc)* $options.$name = $self.$name;]
            $($rest)*
        );
    };

    (@cli_impl $self:tt $options:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_impl $self $options
            [$($acc)* if let Some(value) = $self.$name.clone() { $options.$name = value; }]
            $($rest)*
        );
    };

    (@cli_impl $self:ident $options:ident [$($acc:tt)*]) => {
        impl Cli {
            /// The declared defaults, with every flag the user gave layered on top.
            pub fn options(&$self) -> Options {
                let mut $options = Options::default();
                $($acc)*
                $options
            }
        }
    };

    // ---- Gui ----

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_fields $title $size
            [$($acc)*
                #[nwg_control(text: $label, parent: window)]
                [< $name _check >]: nwg::CheckBox,
            ]
            $($rest)*
        );
    };

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt num
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_fields $title $size
            [$($acc)*
                #[nwg_control(text: $label, parent: window)]
                [< $name _label >]: nwg::Label,

                #[nwg_control(text: stringify!($default), parent: window)]
                [< $name _input >]: nwg::TextInput,
            ]
            $($rest)*
        );
    };

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:literal entry
            $span:literal $editor:literal [none]) $($rest:tt)*) =>
    {
        $crate::options!(@gui_fields $title $size
            [$($acc)*
                #[nwg_control(text: $label, parent: window)]
                [< $name _label >]: nwg::Label,

                #[nwg_control(text: $default, parent: window)]
                [< $name _input >]: nwg::TextInput,
            ]
            $($rest)*
        );
    };

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:literal entry
            $span:literal $editor:literal [picker $action:ident $prefix:literal $filter:literal])
            $($rest:tt)*) =>
    {
        $crate::options!(@gui_fields $title $size
            [$($acc)*
                #[nwg_control(text: $label, parent: window)]
                [< $name _label >]: nwg::Label,

                #[nwg_control(text: $default, parent: window)]
                [< $name _input >]: nwg::TextInput,

                #[nwg_control(text: "...", parent: window)]
                #[nwg_events(OnButtonClick: [Gui::[< pick_ $name >]])]
                [< $name _browse >]: nwg::Button,

                #[nwg_resource(
                    title: concat!($prefix, $label),
                    action: nwg::FileDialogAction::$action,
                    filters: $filter,
                )]
                [< $name _dialog >]: nwg::FileDialog,
            ]
            $($rest)*
        );
    };

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]) => {
        ::paste::paste! {
            #[derive(Default, native_windows_derive::NwgUi)]
            pub struct Gui {
                #[nwg_control(size: $size, position: (300, 200), title: $title, flags: "WINDOW|VISIBLE|RESIZABLE")]
                #[nwg_events(OnWindowClose: [nwg::stop_thread_dispatch()])]
                window: nwg::Window,

                #[nwg_layout(parent: window, margin: [10, 10, 10, 10], spacing: 5)]
                grid: nwg::GridLayout,

                $($acc)*

                #[nwg_control(text: "Build", parent: window)]
                #[nwg_events(OnButtonClick: [Gui::build])]
                build_button: nwg::Button,

                #[nwg_control(text: "Ready", parent: window)]
                status: nwg::Label,
            }
        }
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_layout $columns $self $flow
            [$($acc)* $flow.group(1).cell(1, &$self.[< $name _check >]).end();]
            $($rest)*
        );
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal [none]) $($rest:tt)*) =>
    {
        $crate::options!(@gui_layout $columns $self $flow
            [$($acc)* $flow.group($span)
                .cell(1, &$self.[< $name _label >])
                .cell($editor, &$self.[< $name _input >])
                .end();
            ]
            $($rest)*
        );
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_layout $columns $self $flow
            [$($acc)* $flow.group($span)
                .cell(1, &$self.[< $name _label >])
                .cell($editor, &$self.[< $name _input >])
                .cell(1, &$self.[< $name _browse >])
                .end();
            ]
            $($rest)*
        );
    };

    (@gui_layout $columns:literal $self:ident $flow:ident [$($acc:tt)*]) => {
        ::paste::paste! {
            impl Gui {
                /// Rows the form controls in declaration order.
                fn layout(&$self) {
                    let mut $flow = $crate::dsl::GridFlow::new(&$self.grid, $columns);
                    $($acc)*
                }
            }
        }
    };

    (@gui_read $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_read $self
            [$($acc)* $name: $crate::dsl::flag(&$self.[< $name _check >]),]
            $($rest)*
        );
    };

    (@gui_read $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_read $self
            [$($acc)* $name: $crate::dsl::read::<$ty>(&$self.[< $name _input >], $label)?,]
            $($rest)*
        );
    };

    (@gui_read $self:ident [$($acc:tt)*]) => {
        ::paste::paste! {
            impl Gui {
                /// Collects the form into [`Options`], naming the setting that
                /// cannot be read.
                fn read(&$self) -> ::eyre::Result<Options> {
                    Ok(Options {
                        $($acc)*
                    })
                }
            }
        }
    };

    (@gui_pick [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal [picker $action:ident $prefix:literal $filter:literal])
            $($rest:tt)*) =>
    {
        $crate::options!(@gui_pick
            [$($acc)*
                fn [< pick_ $name >](&self) {
                    $crate::dsl::gui::pick(
                        &self.window,
                        &self.[< $name _dialog >],
                        &self.[< $name _input >],
                    );
                }
            ]
            $($rest)*
        );
    };

    (@gui_pick [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_pick [$($acc)*] $($rest)*);
    };

    (@gui_pick [$($acc:tt)*]) => {
        ::paste::paste! {
            impl Gui {
                $($acc)*
            }
        }
    };
}

pub mod gui {
    use std::path::PathBuf;

    use eyre::Result;
    use native_windows_gui as nwg;

    /// Runs a picker and writes whatever the user chose into the editor.
    pub fn pick(window: &nwg::Window, dialog: &nwg::FileDialog, input: &nwg::TextInput) {
        if !dialog.run(Some(window)) {
            return;
        }

        if let Ok(path) = dialog.get_selected_item() {
            input.set_text(&path.to_string_lossy());
        }
    }

    /// Shows the outcome of a build, both in the status line and as a dialog.
    pub fn report(window: &nwg::Window, status: &nwg::Label, outcome: Result<PathBuf>) {
        match outcome {
            Ok(target) => {
                status.set_text(&format!("Built {}", target.display()));
                nwg::modal_info_message(window, "Built", &target.display().to_string());
            }
            Err(report) => {
                status.set_text("Build failed");
                nwg::modal_error_message(window, "Build failed", &format!("{report:?}"));
            }
        }
    }
}
