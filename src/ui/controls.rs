use super::*;
use nsh_base::{alert_dialog, button, input, theme};

pub fn action(label: impl Into<SharedString>, press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .on_press(press)
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(move || theme().secondary)
        .hover(|s| s.bg(move || theme().border))
        .active(|s| s.opacity(0.65))
        .child(
            text(label.into())
                .text_sm()
                .text_color(move || theme().secondary_foreground),
        )
}

pub fn primary(label: &'static str, press: impl Fn() + 'static) -> impl IntoElement {
    button()
        .on_press(press)
        .px_4()
        .py_2()
        .rounded_lg()
        .bg(move || theme().primary)
        .hover(|s| s.opacity(0.88))
        .active(|s| s.opacity(0.65))
        .child(
            text(label)
                .text_sm()
                .text_color(move || theme().primary_foreground),
        )
}

pub fn choice(
    label: impl Into<SharedString>,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .on_press(press)
        .selected(selected)
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(move || {
            if selected() {
                theme().primary
            } else {
                theme().muted
            }
        })
        .hover(|s| s.opacity(0.8))
        .child(text(label.into()).text_sm().text_color(move || {
            if selected() {
                theme().primary_foreground
            } else {
                theme().foreground
            }
        }))
}

pub fn field(value: Signal<String>, hint: &'static str) -> impl IntoElement {
    input()
        .value(move || value.get())
        .on_change(move |input: &str| value.set(input.to_string()))
        .placeholder(hint)
        .flex_1()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(move || theme().input)
        .text_color(move || theme().foreground)
}

pub fn heading(label: &'static str) -> impl IntoElement {
    text(label)
        .text_lg()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().foreground)
}

pub fn caption(label: impl Into<SharedString>) -> impl IntoElement {
    text(label.into())
        .text_sm()
        .text_color(move || theme().muted_foreground)
}

pub fn row() -> View {
    view().flex_row().items_center().gap_2()
}

pub fn status(store: Store) -> impl IntoElement {
    when(
        move || store.status.with(|s| !s.is_empty()),
        move || {
            text(move || store.status.get())
                .text_sm()
                .number_of_lines(3)
                .px_4()
                .py_2()
                .bg(move || theme().muted)
                .text_color(move || {
                    if store.busy.get() {
                        theme().foreground
                    } else {
                        theme().destructive
                    }
                })
        },
    )
}

pub fn confirm(title: &str, description: &str, label: &str, yes: impl FnOnce() + 'static) {
    let answer = alert_dialog()
        .title(title.to_owned())
        .description(description.to_owned())
        .cancel("cancel", "取消")
        .destructive("confirm", label.to_owned())
        .show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|r| r.action.as_deref() == Some("confirm"))
        {
            yes();
        }
    });
}
