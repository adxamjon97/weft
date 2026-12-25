//! Lists of a Weft program seen from Rust: `ui.tasks().push("Buy bread")`.

use crate::ops;
use crate::reactive::{Prop, flush};
use crate::value::Value;
use std::marker::PhantomData;
use std::rc::Rc;

/// A Rust type that a Weft value converts to and from. Generated code implements it for every
/// `model` that the root's properties and signals use.
pub trait Item: Sized {
    /// Take it out of a Weft value; a wrong type gives 0 or an empty value.
    fn from_value(v: &Value) -> Self;
    /// Make a Weft value of it.
    fn into_value(self) -> Value;
}

macro_rules! item {
    ($($t:ty: $v:ident => $from:expr, $x:ident => $into:expr;)*) => {$(
        impl Item for $t {
            fn from_value($v: &Value) -> Self {
                $from
            }
            fn into_value(self) -> Value {
                let $x = self;
                $into
            }
        }
    )*};
}

item! {
    i64: v => v.as_int(), x => Value::Int(x);
    f64: v => v.as_real(), x => Value::Real(x);
    bool: v => v.as_bool(), x => Value::Bool(x);
    String: v => v.to_string(), x => Value::str(x);
    u32: v => v.as_color(), x => Value::Color(x);
    Value: v => v.clone(), x => x;
}

impl<T: Item> Item for Vec<T> {
    fn from_value(v: &Value) -> Self {
        v.as_list().iter().map(T::from_value).collect()
    }
    fn into_value(self) -> Value {
        ops::list(self.into_iter().map(T::into_value).collect())
    }
}

/// What a list property can be set to: anything that yields items (`vec!["a", "b"]`, a slice, an
/// iterator), or a ready `Value`.
pub trait IntoList<T> {
    /// As a list value.
    fn into_list(self) -> Value;
}

impl<T: Item, I: IntoIterator<Item: Into<T>>> IntoList<T> for I {
    fn into_list(self) -> Value {
        ops::list(self.into_iter().map(|x| x.into().into_value()).collect())
    }
}

impl<T> IntoList<T> for Value {
    fn into_list(self) -> Value {
        self
    }
}

/// A list property of the UI. Changes show in the window at once. A clone is the same list, so it
/// can be moved into a handler.
///
/// Positions can be `usize` or the `int` that a signal brings; one outside the list changes nothing.
pub struct List<T> {
    prop: Prop<Value>,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        List { prop: self.prop.clone(), of: PhantomData }
    }
}

impl<T: Item> List<T> {
    #[doc(hidden)]
    pub fn new(prop: Prop<Value>) -> Self {
        List { prop, of: PhantomData }
    }

    /// The whole list as a `Value`.
    pub fn value(&self) -> Value {
        self.prop.get_untracked()
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.value().as_list().len()
    }

    /// Is the list empty?
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A copy of the item at `i`.
    pub fn get(&self, i: impl TryInto<usize>) -> Option<T> {
        self.value().as_list().get(i.try_into().ok()?).map(T::from_value)
    }

    /// A copy of the items.
    pub fn to_vec(&self) -> Vec<T> {
        Vec::from_value(&self.value())
    }

    /// Add an item to the end.
    pub fn push(&self, item: impl Into<T>) {
        let v = item.into().into_value();
        self.change(|list| list.push(v));
    }

    /// Add every item to the end.
    pub fn extend(&self, items: impl IntoIterator<Item: Into<T>>) {
        let mut new: Vec<Value> = items.into_iter().map(|x| x.into().into_value()).collect();
        self.change(|list| list.append(&mut new));
    }

    /// Put an item before position `i`; `len()` is the end.
    pub fn insert(&self, i: impl TryInto<usize>, item: impl Into<T>) {
        if let Ok(i) = i.try_into()
            && i <= self.len()
        {
            let v = item.into().into_value();
            self.change(|list| list.insert(i, v));
        }
    }

    /// Replace the item at `i`.
    pub fn set(&self, i: impl TryInto<usize>, item: impl Into<T>) {
        if let Ok(i) = i.try_into()
            && i < self.len()
        {
            let v = item.into().into_value();
            self.change(|list| list[i] = v);
        }
    }

    /// Take the item at `i` out of the list.
    pub fn remove(&self, i: impl TryInto<usize>) -> Option<T> {
        let i = i.try_into().ok().filter(|i| *i < self.len())?;
        let mut old = Value::Void;
        self.change(|list| old = list.remove(i));
        Some(T::from_value(&old))
    }

    /// Remove all items.
    pub fn clear(&self) {
        self.change(Vec::clear);
    }

    /// Change the list in place; it is copied only if somebody else holds it too.
    fn change(&self, f: impl FnOnce(&mut Vec<Value>)) {
        self.prop.update(|v| {
            if !matches!(v, Value::List(_)) {
                *v = ops::list(Vec::new());
            }
            if let Value::List(list) = v {
                f(Rc::make_mut(list));
            }
        });
        flush();
    }
}
