//! The values of a message as [`text!`](crate::text!) takes them.
use super::{Param, Text};
use std::fmt;

/// How [`text!`](crate::text!) tells a message from a plain value, without asking for
/// either: a [`Text`] or an [`Error`](crate::Error) becomes a translated message, anything
/// else that displays becomes its text.
#[doc(hidden)]
pub struct Wrap<'a, T: ?Sized>(pub &'a T);
#[doc(hidden)]
pub trait MessageParam {
    fn param(&self) -> Param;
}
#[doc(hidden)]
pub trait ValueParam {
    fn param(&self) -> Param;
}
impl MessageParam for &Wrap<'_, Text> {
    fn param(&self) -> Param {
        Param::Text(self.0.clone())
    }
}
impl MessageParam for &Wrap<'_, &Text> {
    fn param(&self) -> Param {
        Param::Text((*self.0).clone())
    }
}
impl MessageParam for &Wrap<'_, crate::Error> {
    fn param(&self) -> Param {
        Param::Text(self.0.text())
    }
}
impl MessageParam for &Wrap<'_, &crate::Error> {
    fn param(&self) -> Param {
        Param::Text(self.0.text())
    }
}
impl<T: fmt::Display + ?Sized> ValueParam for Wrap<'_, T> {
    fn param(&self) -> Param {
        Param::Value(self.0.to_string())
    }
}
