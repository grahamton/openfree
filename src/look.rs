//! What OpenFree looks like: its two themes, its logo, and the capsule controls
//! that the pages share.
//!
//! The design names some colors that GPUI Kit has no word for. They live in
//! `assets/theme.json` under the nearest token: canvas is `background`, surface
//! is `popover`, strong foreground is `primary`, strong border is `input`, and
//! the fill under the pointer is `list_hover`.

use crate::motion;
use gpui_kit::base::{Radio, RadioGroup, Switch, Tab, Tabs};
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeSet};
use gpui_kit::{prelude::FluentBuilder, *};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

/// Registers the themes. The next `Theme::change` puts one of them on.
pub fn install(cx: &mut App) {
    let set: ThemeSet = serde_json::from_str(include_str!("../assets/theme.json"))
        .expect("assets/theme.json is a theme");
    Theme::update(cx, |theme| {
        for config in set.themes {
            let config = Rc::new(config);
            if config.mode.is_dark() {
                theme.dark_theme = config;
            } else {
                theme.light_theme = config;
            }
        }
    });
}

fn png(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

/// The logo for the title bar: the bold ring without grain.
pub fn small_logo() -> Img {
    static LOGO: LazyLock<Arc<Image>> =
        LazyLock::new(|| png(include_bytes!("../assets/logo-small.png")));
    img(LOGO.clone())
}

/// The logo at 40 pixels and up, with its grain.
pub fn logo() -> Img {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| png(include_bytes!("../assets/logo.png")));
    img(LOGO.clone())
}

type OnChoose = dyn Fn(usize, &mut Window, &mut App);

/// The capsule around a row of choices.
fn capsule<E: Styled>(element: E, cx: &App) -> E {
    element
        .flex()
        .flex_none()
        .items_center()
        .p_0p5()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
}

/// One choice in a capsule. The chosen one is inverted.
fn choice<E: Styled + StatefulInteractiveElement + ParentElement + FluentBuilder>(
    element: E,
    label: &'static str,
    is_chosen: bool,
    cx: &App,
) -> E {
    let theme = cx.theme();
    let (strong, ring) = (theme.primary, theme.ring);
    element
        .flex()
        .flex_none()
        .items_center()
        .h_6()
        .rounded_full()
        .border_1()
        .border_color(theme.transparent)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .map(|this| {
            if is_chosen {
                this.bg(strong).text_color(theme.primary_foreground)
            } else {
                this.text_color(theme.muted_foreground)
                    .hover(|style| style.text_color(strong))
            }
        })
        // On the chosen one the ring would touch its own fill, so it goes around.
        .focus_visible(|style| {
            if is_chosen {
                style.shadow(vec![gpui_kit::base::box_shadow(
                    px(0.0),
                    px(0.0),
                    px(0.0),
                    px(2.0),
                    ring,
                )])
            } else {
                style.border_color(ring)
            }
        })
        .child(label)
}

/// Every tab is this wide, so the highlight knows where to slide.
const TAB_WIDTH: Rems = rems(5.75);

/// Switches between the pages of the window. The highlight slides to the
/// chosen one.
pub fn page_tabs(
    labels: &[&'static str],
    chosen: usize,
    on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let on_choose: Rc<OnChoose> = Rc::new(on_choose);
    capsule(Tabs::new("pages"), cx)
        .bg(cx.theme().tab_bar)
        .relative()
        .child(
            div()
                .absolute()
                .top_0p5()
                .w(TAB_WIDTH)
                .h_6()
                .rounded_full()
                .bg(cx.theme().primary)
                .with_spring(
                    "highlight",
                    SpringAnimation::new(motion::SLIDE).to(chosen as f32),
                    |highlight, at| highlight.left(rems(0.125) + TAB_WIDTH * at),
                ),
        )
        .children(labels.iter().enumerate().map(|(ix, label)| {
            let on_choose = on_choose.clone();
            let tab = Tab::new(*label)
                .selected(ix == chosen)
                .accessibility_label(*label)
                .set_position(ix + 1, labels.len())
                .on_click(move |_, window, cx| on_choose(ix, window, cx));
            choice(tab, label, ix == chosen, cx)
                .w(TAB_WIDTH)
                .justify_center()
                .bg(cx.theme().transparent)
        }))
}

/// Chooses one of a few settings.
pub fn picker(
    id: &'static str,
    labels: &[&'static str],
    chosen: Option<usize>,
    on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let on_choose: Rc<OnChoose> = Rc::new(on_choose);
    capsule(RadioGroup::new(id).axis(Axis::Horizontal), cx)
        .bg(cx.theme().background)
        .children(labels.iter().enumerate().map(|(ix, label)| {
            let is_chosen = chosen == Some(ix);
            let on_choose = on_choose.clone();
            let radio = Radio::new(*label)
                .checked(is_chosen)
                .accessibility_label(*label)
                .set_position(ix + 1, labels.len())
                .on_change(move |_, _, window, cx| on_choose(ix, window, cx));
            choice(radio, label, is_chosen, cx).px_3()
        }))
}

/// A line of text with a switch at its end. The whole line can be clicked.
pub fn switch_row(
    id: &'static str,
    label: &'static str,
    is_on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let ring = theme.ring;
    Switch::new(id)
        .checked(is_on)
        .accessibility_label(label)
        .on_change(move |on, _, window, cx| on_change(on, window, cx))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.transparent)
        .focus_visible(|style| style.border_color(ring))
        .text_xs()
        .child(label)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .w_10()
                .h(rems(1.375))
                .px_0p5()
                .rounded_full()
                .border_1()
                .map(|track| {
                    if is_on {
                        track
                            .justify_end()
                            .bg(theme.primary)
                            .border_color(theme.primary)
                    } else {
                        track.bg(theme.switch).border_color(theme.input)
                    }
                })
                .child(div().size_4().rounded_full().bg(if is_on {
                    theme.primary_foreground
                } else {
                    theme.switch_thumb
                })),
        )
}
