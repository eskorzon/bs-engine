// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Each part of a reply is declared once. [`declare!`] makes of one
//! declaration the type, the JSON it is written as, and its entry in
//! `interface.json`, whose text is the declaration's own comments. A name is
//! therefore written in one place, and a reply cannot hold a name that the
//! interface file lacks.

use std::fmt::Write;

/// A value that is written as JSON.
pub(crate) trait Json {
    fn write(&self, out: &mut String);

    /// False for a member that is left out of its object.
    fn present(&self) -> bool {
        true
    }

    fn json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
}

/// A number is written as Rust prints it: the shortest text that reads back
/// as the same number.
macro_rules! number {
    ($($kind:ty),+) => {$(
        impl Json for $kind {
            fn write(&self, out: &mut String) {
                write!(out, "{self:?}").unwrap();
            }
        }
    )+};
}
number!(f64, i32, usize);

impl Json for str {
    fn write(&self, out: &mut String) {
        out.push('"');
        for c in self.chars() {
            match c {
                '"' | '\\' => out.extend(['\\', c]),
                c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
                c => out.push(c),
            }
        }
        out.push('"');
    }
}

impl Json for String {
    fn write(&self, out: &mut String) {
        self.as_str().write(out);
    }
}

/// A list, with its items separated by a comma and a space.
impl<T: Json> Json for [T] {
    fn write(&self, out: &mut String) {
        out.push('[');
        for (i, item) in self.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            item.write(out);
        }
        out.push(']');
    }
}

impl<T: Json, const N: usize> Json for [T; N] {
    fn write(&self, out: &mut String) {
        self.as_slice().write(out);
    }
}

impl<T: Json> Json for Vec<T> {
    fn write(&self, out: &mut String) {
        self.as_slice().write(out);
    }
}

/// A member that may be missing. `None` is left out of its object.
impl<T: Json> Json for Option<T> {
    fn write(&self, out: &mut String) {
        if let Some(value) = self {
            value.write(out);
        }
    }

    fn present(&self) -> bool {
        self.is_some()
    }
}

impl<T: Json + ?Sized> Json for &T {
    fn write(&self, out: &mut String) {
        (**self).write(out);
    }

    fn present(&self) -> bool {
        (**self).present()
    }
}

/// The members of one JSON object, in the order they are given.
pub(crate) struct Object<'a> {
    out: &'a mut String,
    empty: bool,
}

impl<'a> Object<'a> {
    pub fn open(out: &'a mut String) -> Self {
        out.push('{');
        Self { out, empty: true }
    }

    pub fn member(mut self, name: &str, value: &impl Json) -> Self {
        if value.present() {
            if !std::mem::take(&mut self.empty) {
                self.out.push(',');
            }
            name.write(self.out);
            self.out.push(':');
            value.write(self.out);
        }
        self
    }

    pub fn close(self) {
        self.out.push('}');
    }
}

/// Declares a part of the interface: a `struct` that is written as a JSON
/// object, or an `enum` of the names that a member can take. The comment on
/// each field or name is what `interface.json` says about it.
macro_rules! declare {
    (
        $(#[doc = $about:literal])+
        $visible:vis struct $name:ident {
            $($(#[doc = $is:literal])+ $field:ident: $kind:ty,)+
        }
    ) => {
        $(#[doc = $about])+
        $visible struct $name {
            $($(#[doc = $is])+ $field: $kind,)+
        }

        impl $name {
            /// Each member's name and what it holds.
            const MEMBERS: &'static [(&'static str, &'static str)] =
                &[$((stringify!($field), concat!($($is),+)),)+];
        }

        impl $crate::json::Json for $name {
            fn write(&self, out: &mut String) {
                $crate::json::Object::open(out)
                    $(.member(stringify!($field), &self.$field))+
                    .close();
            }
        }
    };
    (
        $(#[doc = $about:literal])+
        $visible:vis enum $name:ident {
            $($(#[doc = $is:literal])+ $variant:ident = $text:literal,)+
        }
    ) => {
        $(#[doc = $about])+
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $visible enum $name {
            $($(#[doc = $is])+ $variant,)+
        }

        impl $name {
            /// Each name and what it means.
            const MEMBERS: &'static [(&'static str, &'static str)] =
                &[$(($text, concat!($($is),+)),)+];
        }

        impl $crate::json::Json for $name {
            fn write(&self, out: &mut String) {
                match self {
                    $(Self::$variant => $text,)+
                }
                .write(out);
            }
        }
    };
}
pub(crate) use declare;

#[cfg(test)]
mod tests {
    use super::*;

    declare! {
        /// A made-up part.
        struct Part {
            /// a number
            size: f64,
            /// a name
            /// on two lines
            kind: Kind,
            /// left out when there is none
            notes: Option<Vec<[f64; 2]>>,
        }
    }

    declare! {
        /// Its kinds.
        enum Kind {
            /// the usual one
            Plain = "plain",
            /// the other
            Odd = "odd",
        }
    }

    #[test]
    fn a_declaration_gives_the_json_and_its_description() {
        let part = Part { size: 2., kind: Kind::Odd, notes: None };
        assert_eq!(part.json(), r#"{"size":2.0,"kind":"odd"}"#);
        let noted = Part { notes: Some(vec![[1., 0.5], [-3e-7, 4.]]), kind: Kind::Plain, ..part };
        assert_eq!(
            noted.json(),
            r#"{"size":2.0,"kind":"plain","notes":[[1.0, 0.5], [-3e-7, 4.0]]}"#
        );
        assert_eq!(
            Part::MEMBERS,
            [
                ("size", " a number"),
                ("kind", " a name on two lines"),
                ("notes", " left out when there is none")
            ]
        );
        assert_eq!(Kind::MEMBERS, [("plain", " the usual one"), ("odd", " the other")]);
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!("a \"b\" \\ c\n".json(), r#""a \"b\" \\ c\u000a""#);
        assert_eq!("h × C / (C + F)".json(), "\"h × C / (C + F)\"");
        assert_eq!(Vec::<usize>::new().json(), "[]");
    }
}
