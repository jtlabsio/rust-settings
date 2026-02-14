use serde::de::DeserializeOwned;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldKind {
    Bool,
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
    F32,
    F64,
    String,
    DateTimeRfc3339,
    VecBool,
    VecI8,
    VecI16,
    VecI32,
    VecI64,
    VecIsize,
    VecU8,
    VecU16,
    VecU32,
    VecU64,
    VecUsize,
    VecF32,
    VecF64,
    VecString,
    Unsupported,
}

impl FieldKind {
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::Isize => "isize",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::Usize => "usize",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::String => "string",
            Self::DateTimeRfc3339 => "datetime",
            Self::VecBool => "[]bool",
            Self::VecI8 => "[]i8",
            Self::VecI16 => "[]i16",
            Self::VecI32 => "[]i32",
            Self::VecI64 => "[]i64",
            Self::VecIsize => "[]isize",
            Self::VecU8 => "[]u8",
            Self::VecU16 => "[]u16",
            Self::VecU32 => "[]u32",
            Self::VecU64 => "[]u64",
            Self::VecUsize => "[]usize",
            Self::VecF32 => "[]f32",
            Self::VecF64 => "[]f64",
            Self::VecString => "[]string",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FieldBinding {
    pub path: String,
    pub arg: Option<String>,
    pub env: Option<String>,
    pub kind: FieldKind,
}

pub trait SettingsSchema: Serialize + DeserializeOwned {
    fn field_bindings() -> Vec<FieldBinding>;
}

macro_rules! impl_empty_schema {
    ($($ty:ty),* $(,)?) => {
        $(
            impl SettingsSchema for $ty {
                fn field_bindings() -> Vec<FieldBinding> {
                    Vec::new()
                }
            }
        )*
    };
}

impl_empty_schema!(
    bool, i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64, String
);

impl<T> SettingsSchema for Vec<T>
where
    T: Serialize + DeserializeOwned,
{
    fn field_bindings() -> Vec<FieldBinding> {
        Vec::new()
    }
}

impl<T> SettingsSchema for Option<T>
where
    T: Serialize + DeserializeOwned,
{
    fn field_bindings() -> Vec<FieldBinding> {
        Vec::new()
    }
}

impl SettingsSchema for chrono::DateTime<chrono::Utc> {
    fn field_bindings() -> Vec<FieldBinding> {
        Vec::new()
    }
}
