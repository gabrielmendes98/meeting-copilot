//! Form controls styled like the original inputs and selects, built on gpui-kit state.
use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::IndexPath;
use gpui_kit::*;

use crate::ui::kit;

/// One `<option>`: value plus label.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    pub value: SharedString,
    pub label: SharedString,
}

impl Opt {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

impl SearchableListItem for Opt {
    type Value = SharedString;
    fn title(&self) -> SharedString {
        self.label.clone()
    }
    fn value(&self) -> &SharedString {
        &self.value
    }
}

pub type SelectBox = Entity<SelectState<Vec<Opt>>>;

pub fn new_select(options: Vec<Opt>, selected: &str, window: &mut Window, cx: &mut App) -> SelectBox {
    let index = options.iter().position(|o| o.value.as_ref() == selected).map(IndexPath::new);
    cx.new(|cx| SelectState::new(options, index, window, cx))
}

pub fn select_value(select: &SelectBox, cx: &App) -> String {
    select.read(cx).selected_value().map(|v| v.to_string()).unwrap_or_default()
}

pub fn set_select(select: &SelectBox, options: Option<Vec<Opt>>, value: &str, window: &mut Window, cx: &mut App) {
    select.update(cx, |s, cx| {
        if let Some(options) = options {
            s.set_items(options, window, cx);
        }
        s.set_selected_value(&SharedString::from(value.to_string()), window, cx);
    });
}

/// A `<select>` styled like the original (`input,select,textarea` in app.css).
pub fn select_el(select: &SelectBox) -> Div {
    select_sized(select, 38., 12.)
}

pub fn select_sized(select: &SelectBox, height: f32, pad_x: f32) -> Div {
    div().w_full().child(
        Select::new(select)
            .appearance(false)
            .w_full()
            .h(px(height))
            .px(px(pad_x))
            .bg(crate::theme::input_bg())
            .border_1()
            .border_color(crate::theme::input_border())
            .rounded(px(8.))
            .text_size(px(12.))
            .font_weight(FontWeight(550.))
            .text_color(crate::theme::input_text()),
    )
}

pub fn new_input(value: &str, placeholder: &str, masked: bool, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let value = value.to_string();
    let placeholder = placeholder.to_string();
    cx.new(|cx| {
        let mut s = InputState::new(window, cx).placeholder(placeholder).masked(masked);
        s.set_value(value, window, cx);
        s
    })
}

pub fn input_el(input: &Entity<InputState>) -> Div {
    kit::input_box().h(px(38.)).px(px(12.)).flex().items_center().child(Input::new(input).appearance(false).px(px(0.)).text_size(px(12.)))
}

pub fn new_textarea(value: &str, placeholder: &str, window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    let value = value.to_string();
    let placeholder = placeholder.to_string();
    cx.new(|cx| {
        let mut s = TextareaState::new(window, cx).placeholder(placeholder);
        s.set_value(value, window, cx);
        s
    })
}

pub fn textarea_el(input: &Entity<TextareaState>, min_height: f32) -> Div {
    kit::input_box()
        .px(px(12.))
        .pt(px(6.))
        .pb(px(14.))
        .min_h(px(min_height + 4.))
        .line_height(relative(1.7))
        .child(gpui_kit::component::input::Textarea::new(input).appearance(false).p(px(0.)).h(px(min_height - 22.)))
}

/// Calls `then` when Enter is pressed in the input (a form's implicit submission).
pub fn on_enter<V: 'static>(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<V>, then: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static) -> Subscription {
    cx.subscribe_in(input, window, move |view, _, event: &gpui_kit::component::input::InputEvent, window, cx| {
        if let gpui_kit::component::input::InputEvent::PressEnter { .. } = event {
            then(view, window, cx);
        }
    })
}

pub fn input_value(input: &Entity<InputState>, cx: &App) -> String {
    input.read(cx).value().to_string()
}

pub fn textarea_value(input: &Entity<TextareaState>, cx: &App) -> String {
    input.read(cx).value().to_string()
}
