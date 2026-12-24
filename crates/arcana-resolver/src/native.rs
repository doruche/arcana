//! The private names shared by the toolchain libraries and the evaluator.

macro_rules! native_units {
    ($($unit:ident => $path:literal),+ $(,)?) => {
        /// A source-free unit exposing a single native function.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum Native {
            $(
                #[doc = $path]
                $unit,
            )+
        }

        impl Native {
            pub(crate) fn lookup(path: &str) -> Option<Self> {
                match path {
                    $($path => Some(Self::$unit),)+
                    _ => None,
                }
            }

            /// Exact suffix after the dependency name and slash.
            pub fn path(self) -> &'static str {
                match self {
                    $(Self::$unit => $path,)+
                }
            }
        }
    }
}

native_units! {
    Type => "type",
    Error => "error",
    ListLength => "list/length",
    ListGenerate => "list/generate",
    ListConcat => "list/concat",
    RecordEntries => "record/entries",
    RecordFromEntries => "record/from_entries",
    RecordHas => "record/has",
    RecordGet => "record/get",
    StringConcat => "string/concat",
    StringToCodePoints => "string/to_code_points",
    StringFromCodePoints => "string/from_code_points",
}
