//! The micro-framework behind the builder's front-ends.
//!
//! [`options!`] turns one declarative list of settings into everything the
//! application needs:
//!
//! * `Options` — the typed description of a single packaging run, plus the
//!   `run_app` entry point that picks a front-end,
//! * `Cli` — an `argh` command line where every setting is an optional flag that
//!   falls back to the default declared in the list,
//! * `Gui` — a `native-windows-gui` form where every setting is a labelled editor,
//!   laid out by [`GridFlow`] instead of hand-written grid coordinates.
//!
//! A setting is one line. The leading keyword picks the widget, the rest is the
//! rust field and its default. The doc comment is reused three times: rustdoc, the
//! flag help, and the tooltip of the form controls.
//!
//! ```ignore
//! options! {
//!     window: { title: "Conduit Builder", size: (540, 500), columns: 4 },
//!     about: "Package a web application into a single .exe",
//!     action: build,
//!
//!     /// runtime executable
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
//! | `custom` | a [`Component`] of the app    | the component decides |
//!
//! The kind also decides how the value reaches the command line: `check` becomes
//! a switch, everything else an option. A checked setting therefore has to start
//! unchecked, because an argh switch cannot express a default of `true`.
//!
//! A `custom` setting names an application type implementing [`Component`] (an
//! `NwgPartial` struct). The DSL still owns the value, the default and the flag;
//! the component owns every control of the editor.
//!
//! [`helpers`] holds the front-end code the generated entry point calls into, so
//! the application itself is only the setting list and the action.

use std::fmt::Display;
use std::path::PathBuf;
use std::str::FromStr;

use eyre::{Result, eyre};
use native_windows_gui as nwg;

/// Bridges a setting's rust type with the literal written in the DSL, and with the
/// text a front-end shows for it.
///
/// A trait instead of `into()`, because the type of an integer literal that only
/// has to satisfy `Into<u16>` is ambiguous.
pub trait Setting: Sized {
    type Source;

    fn from_source(source: Self::Source) -> Self;

    fn shown(&self) -> String;
}

impl Setting for PathBuf {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        PathBuf::from(source)
    }

    fn shown(&self) -> String {
        self.display().to_string()
    }
}

impl Setting for String {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        source.to_string()
    }

    fn shown(&self) -> String {
        self.clone()
    }
}

impl Setting for bool {
    type Source = bool;

    fn from_source(source: Self::Source) -> Self {
        source
    }

    fn shown(&self) -> String {
        self.to_string()
    }
}

impl Setting for u16 {
    type Source = u16;

    fn from_source(source: Self::Source) -> Self {
        source
    }

    fn shown(&self) -> String {
        self.to_string()
    }
}

impl Setting for u32 {
    type Source = u32;

    fn from_source(source: Self::Source) -> Self {
        source
    }

    fn shown(&self) -> String {
        self.to_string()
    }
}

pub trait Component {
    type Value;

    // An NwgPartial never sees the parent form, so init hands it the window
    // (for dialog ownership), the caption and the declared default.
    fn init(&self, window: &nwg::Window, label: &str, default: &Self::Value);
    fn layout(&self, flow: &mut GridFlow);
    fn read(&self, label: &str) -> Result<Self::Value>;
    fn tips(&self, tooltip: &nwg::Tooltip, text: &str);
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
        $crate::options!(@field_list $title $size $columns $about $action [] [] [] $($fields)*);
    };

    // ------------------------------------------------------------------
    // Parsing. Every kind collapses into one canonical tuple, so the
    // generating rules never see the kind keyword again:
    //
    //   ( docs... label name type default widget span editor picker tooltip )
    //
    // Attributes are peeled one at a time because `#[doc = $text]` cannot live in
    // the same repetition as `#[$attr:meta]`, and the doc comment has to be read
    // twice: once as an attribute for rustdoc and argh, once as the tooltip text.
    // ------------------------------------------------------------------

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*] #[doc = $tip:literal] $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action [$($done)*]
            [$($docs)* $tip] [$($others)*] $($rest)*);
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*] #[$attr:meta] $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action [$($done)*]
            [$($docs)*] [$($others)* $attr] $($rest)*);
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        text $label:literal $name:ident : $ty:tt = $default:literal ; $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                entry 4 3 [none] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        number $label:literal $name:ident : $ty:tt = $default:literal ; $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                num 2 1 [none] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        file $label:literal $name:ident : $ty:tt = $default:literal $filter:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                entry 4 2 [picker Open "Pick " $filter] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        save $label:literal $name:ident : $ty:tt = $default:literal $filter:literal ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                entry 4 2 [picker Save "Save " $filter] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    // nwg splits filters on '|' and requires "Name(pattern)" per chunk, so the
    // directory picker carries a placeholder the parser accepts.
    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        dir $label:literal $name:ident : $ty:tt = $default:literal ; $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                entry 4 2 [picker OpenDirectory "Pick " "Folder (*)"] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        custom $label:literal $name:ident : $ty:tt = $default:literal $component:path ;
        $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name $ty $default
                custom 4 0 [component $component] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]
        check $label:literal $name:ident : bool = false ; $($rest:tt)*) =>
    {
        $crate::options!(@field_list $title $size $columns $about $action
            [$($done)* ( $(#[$others])* $(#[doc = $docs])* $label $name bool false
                toggle 1 1 [none] [ $($docs)* ] )]
            [] [] $($rest)*
        );
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*] check $label:literal $name:ident : bool = true ;
        $($rest:tt)*) =>
    {
        $crate::options!(@switch_cannot_default_to_true);
    };

    (@field_list $title:tt $size:tt $columns:tt $about:tt $action:tt [$($done:tt)*]
        [$($docs:tt)*] [$($others:tt)*]) =>
    {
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
        $crate::options!(@cli_command $action self options lines [] $($fields)*);
        $crate::options!(@gui_fields $title $size [] $($fields)*);
        $crate::options!(@gui_init self [] $($fields)*);
        $crate::options!(@gui_layout $columns self flow [] $($fields)*);
        $crate::options!(@gui_read self [] $($fields)*);
        $crate::options!(@gui_pick [] $($fields)*);
        $crate::options!(@gui_tips self [] $($fields)*);

        impl Options {
            /// Runs the form when there is nothing to parse, the command line
            /// otherwise.
            pub fn run_app() -> ::std::process::ExitCode {
                if $crate::dsl::helpers::is_gui() {
                    Gui::run();
                    ::std::process::ExitCode::SUCCESS
                } else {
                    $crate::dsl::helpers::cli::run::<Cli>()
                }
            }
        }

        impl Gui {
            /// Shows the form and blocks until its window is closed.
            pub fn run() {
                nwg::init().expect("Failed to init Native Windows GUI");
                nwg::Font::set_global_family("Segoe UI").expect("Failed to set the default font");

                let _form = Gui::build_ui(Gui::default()).expect("Failed to build the UI");
                _form.init();
                _form.layout();
                _form.tips();

                nwg::dispatch_thread_events();
            }

            fn build(&self) {
                $crate::dsl::helpers::gui::report(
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
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            toggle $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_struct $about
            [$($acc)* $(#[$attr])* #[argh(switch)] pub $name: bool,]
            $($rest)*
        );
    };

    (@cli_struct $about:literal [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            toggle $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_impl $self $options
            [$($acc)* $options.$name = $self.$name;]
            $($rest)*
        );
    };

    (@cli_impl $self:tt $options:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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

    (@cli_command $action:tt $self:tt $options:tt $lines:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@cli_command $action $self $options $lines
            [
                $($acc)*
                $lines.push(format!("{}: {}", $label, <$ty as $crate::dsl::Setting>::shown(&$options.$name)));
            ]
            $($rest)*
        );
    };

    (@cli_command $action:tt $self:ident $options:ident $lines:ident [$($acc:tt)*]) => {
        impl $crate::dsl::helpers::cli::Command for Cli {
            fn plan(&$self) -> ::std::string::String {
                let $options = $self.options();
                let mut $lines = Vec::new();
                $($acc)*
                $lines.join("\n")
            }

            fn call(&$self) -> ::eyre::Result<::std::path::PathBuf> {
                ($action)(&$self.options())
            }
        }
    };

    // ---- Gui ----

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            $span:literal $editor:literal [none] $tip:tt) $($rest:tt)*) =>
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
            $span:literal $editor:literal [picker $action:ident $prefix:literal $filter:literal]
            $tip:tt) $($rest:tt)*) =>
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

    (@gui_fields $title:literal $size:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            custom $span:literal $editor:literal [component $component:path] $tip:tt)
        $($rest:tt)*) =>
    {
        $crate::options!(@gui_fields $title $size
            [$($acc)*
                #[nwg_partial(parent: window)]
                [< $name _component >]: $component,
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

                #[nwg_resource]
                tooltip: nwg::Tooltip,
            }
        }
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            toggle $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_layout $columns $self $flow
            [$($acc)* $flow.group(1).cell(1, &$self.[< $name _check >]).end();]
            $($rest)*
        );
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            custom $span:literal $editor:literal [component $component:path] $tip:tt)
        $($rest:tt)*) =>
    {
        $crate::options!(@gui_layout $columns $self $flow
            [$($acc)* $crate::dsl::Component::layout(&$self.[< $name _component >], &mut $flow);]
            $($rest)*
        );
    };

    (@gui_layout $columns:literal $self:tt $flow:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal [none] $tip:tt) $($rest:tt)*) =>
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
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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
            toggle $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_read $self
            [$($acc)* $name: $crate::dsl::flag(&$self.[< $name _check >]),]
            $($rest)*
        );
    };

    (@gui_read $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            custom $span:literal $editor:literal [component $component:path] $tip:tt)
        $($rest:tt)*) =>
    {
        $crate::options!(@gui_read $self
            [$($acc)* $name: $crate::dsl::Component::read(&$self.[< $name _component >], $label)?,]
            $($rest)*
        );
    };

    (@gui_read $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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

    (@gui_init $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            custom $span:literal $editor:literal [component $component:path] $tip:tt)
        $($rest:tt)*) =>
    {
        $crate::options!(@gui_init $self
            [$($acc)*
                $crate::dsl::Component::init(
                    &$self.[< $name _component >],
                    &$self.window,
                    $label,
                    &<$ty as $crate::dsl::Setting>::from_source($default),
                );
            ]
            $($rest)*
        );
    };

    (@gui_init $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_init $self [$($acc)*] $($rest)*);
    };

    (@gui_init $self:ident [$($acc:tt)*]) => {
        ::paste::paste! {
            impl Gui {
                fn init(&$self) {
                    $($acc)*
                }
            }
        }
    };

    (@gui_pick [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal [picker $action:ident $prefix:literal $filter:literal]
            $tip:tt) $($rest:tt)*) =>
    {
        $crate::options!(@gui_pick
            [$($acc)*
                fn [< pick_ $name >](&self) {
                    $crate::dsl::helpers::gui::pick(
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
            $span:literal $editor:literal $browse:tt $tip:tt) $($rest:tt)*) =>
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

    // The doc comment doubles as the form tooltip, which a control only learns
    // after it exists, so it happens in the same pass as the layout.

    (@gui_tips $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt toggle
            $span:literal $editor:literal $browse:tt [$($tip:literal)+]) $($rest:tt)*) =>
    {
        $crate::options!(@gui_tips $self
            [$($acc)* $self.tooltip.register(&$self.[< $name _check >], concat!($($tip),*).trim());]
            $($rest)*
        );
    };

    (@gui_tips $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt
            custom $span:literal $editor:literal [component $component:path] [$($tip:literal)+])
        $($rest:tt)*) =>
    {
        $crate::options!(@gui_tips $self
            [$($acc)*
                $crate::dsl::Component::tips(
                    &$self.[< $name _component >],
                    &$self.tooltip,
                    concat!($($tip),*).trim(),
                );
            ]
            $($rest)*
        );
    };

    (@gui_tips $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt [$($tip:literal)+]) $($rest:tt)*) =>
    {
        $crate::options!(@gui_tips $self
            [$($acc)*
                $self.tooltip.register(&$self.[< $name _label >], concat!($($tip),*).trim());
                $self.tooltip.register(&$self.[< $name _input >], concat!($($tip),*).trim());
            ]
            $($rest)*
        );
    };

    (@gui_tips $self:tt [$($acc:tt)*]
        ($(#[$attr:meta])* $label:literal $name:ident $ty:tt $default:tt $widget:ident
            $span:literal $editor:literal $browse:tt []) $($rest:tt)*) =>
    {
        $crate::options!(@gui_tips $self [$($acc)*] $($rest)*);
    };

    (@gui_tips $self:ident [$($acc:tt)*]) => {
        ::paste::paste! {
            impl Gui {
                /// Hands every doc comment to the control it describes.
                fn tips(&$self) {
                    $($acc)*
                }
            }
        }
    };
}

/// Front-end code the generated entry point and forms call into.
pub mod helpers {
    pub fn is_gui() -> bool {
        std::env::args_os().nth(1).is_none()
    }

    pub mod cli {
        use std::path::{Path, PathBuf};
        use std::process::ExitCode;

        use argh::{EarlyExit, TopLevelCommand};
        use eyre::Result;

        /// A parsed command line that knows how to become a build.
        pub trait Command: Sized + TopLevelCommand {
            /// What is about to happen, echoed before the work starts.
            fn plan(&self) -> String;

            /// Does what the flags asked for.
            fn call(&self) -> Result<PathBuf>;
        }

        /// Parses the command line, echoes the plan and runs the build.
        pub fn run<C: Command>() -> ExitCode {
            attach_console();

            let cli = match parse::<C>() {
                Ok(cli) => cli,
                Err(code) => return code,
            };

            let plan = cli.plan();
            if !plan.is_empty() {
                println!("{plan}");
            }

            report(cli.call())
        }

        fn attach_console() {
            use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

            unsafe {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }

        fn parse<C: TopLevelCommand>() -> Result<C, ExitCode> {
            let mut argv = std::env::args_os();
            let program = argv
                .next()
                .map(|arg| arg.to_string_lossy().into_owned())
                .unwrap_or_default();
            let program = Path::new(&program)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("conduit-builder");

            // Paths with invalid encoding still bundle: the asset format is UTF-8 only.
            let args: Vec<String> = argv.map(|arg| arg.to_string_lossy().into_owned()).collect();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();

            C::from_args(&[program], &args).map_err(|early| early_exit(early, program))
        }

        /// Turns argh's early exit, which is either `--help` or a parsing error,
        /// into a process status.
        fn early_exit(early: EarlyExit, program: &str) -> ExitCode {
            match early.status {
                Ok(()) => {
                    println!("{}", early.output);
                    ExitCode::SUCCESS
                }
                Err(()) => {
                    eprintln!(
                        "{}\nRun {program} --help for more information.",
                        early.output
                    );
                    ExitCode::FAILURE
                }
            }
        }

        fn report(outcome: Result<PathBuf>) -> ExitCode {
            match outcome {
                Ok(target) => {
                    println!("Built {}", target.display());
                    ExitCode::SUCCESS
                }
                Err(report) => {
                    eprintln!("{report:?}");
                    ExitCode::FAILURE
                }
            }
        }
    }

    pub mod gui {
        use std::path::PathBuf;

        use eyre::Result;
        use native_windows_gui as nwg;

        pub fn pick(
            window: impl Into<nwg::ControlHandle>,
            dialog: &nwg::FileDialog,
            input: &nwg::TextInput,
        ) {
            if !dialog.run(Some(window)) {
                return;
            }

            if let Ok(path) = dialog.get_selected_item() {
                input.set_text(&path.to_string_lossy());
            }
        }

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
}
