macro_rules! names {
    ($type:ident { $($variant:ident => $name:literal,)+ }) => {
        impl $type {
            /// The name as it travels, the one serde writes.
            pub fn name(&self) -> &str {
                match self {
                    $(Self::$variant => $name,)+
                    Self::Other(name) => name,
                }
            }

            /// What a name stands for, whatever the case of its letters. A name this launcher does not know is kept as it came.
            pub fn named(name: &str) -> Self {
                $(if name.eq_ignore_ascii_case($name) {
                    return Self::$variant;
                })+
                Self::Other(name.to_owned())
            }

            #[cfg(test)]
            pub(crate) fn known() -> Vec<(Self, &'static str)> {
                vec![$((Self::$variant, $name),)+]
            }
        }
    };
}

pub(crate) use names;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{
        ContentKind, ContentLoader, PackFileSource, PackOrigin, ProjectSource, ReleaseType,
    };

    macro_rules! assert_names_as_serde_does {
        ($($type:ident),+) => {$(
            for (value, name) in $type::known() {
                assert_eq!(serde_json::to_value(&value).unwrap(), json!(name));
                assert_eq!(serde_json::from_value::<$type>(json!(name)).unwrap(), value);
                assert_eq!(value.name(), name);
                assert_eq!($type::named(name), value);
                assert_eq!($type::named(&name.to_ascii_uppercase()), value);
            }
            let unknown = $type::named("Brand-New");
            assert_eq!(unknown, $type::Other("Brand-New".to_owned()));
            assert_eq!(unknown.name(), "Brand-New");
            assert_eq!(serde_json::to_value(&unknown).unwrap(), json!("Brand-New"));
            assert_eq!(serde_json::from_value::<$type>(json!("Brand-New")).unwrap(), unknown);
        )+};
    }

    #[test]
    fn every_enum_that_keeps_an_unknown_name_names_itself_as_serde_does() {
        assert_names_as_serde_does!(
            ContentKind,
            ContentLoader,
            ReleaseType,
            PackFileSource,
            ProjectSource,
            PackOrigin
        );
    }
}
