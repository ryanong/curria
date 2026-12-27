//! A side menu that finds what it lists by name: a search box over the
//! choices. The arrows and Return work on the choices while the box is typed in.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::actions::{SelectDown, SelectLeft, SelectRight};
use gpui_kit::base::h_flex;
use gpui_kit::base::input::{MoveLeft, MoveRight};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{
    Action, App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    ParentElement as _, SharedString, Styled as _, TestSupportExt as _, Window, div, px, rgb,
};

use crate::look::{self, TEXT_MUTED};

const WIDTH: f32 = 260.0;
const TALLEST: f32 = 380.0;
const ROW_HEIGHT: f32 = 28.0;

type Choose = Rc<dyn Fn(&mut Window, &mut App)>;

/// One thing to choose.
#[derive(Clone)]
pub struct Choice {
    pub name: SharedString,
    /// Smaller words after the name, such as the folder a set is in.
    pub note: Option<SharedString>,
    /// How the song already stands with it.
    pub mark: Option<SharedString>,
    pub choose: Choose,
}

/// What the menu lists for the words typed.
pub struct Choices {
    pub found: Vec<Choice>,
    /// Said when nothing is found.
    pub nothing: SharedString,
}

type Words = [Option<SharedString>; 3];

impl Choices {
    fn words(&self) -> Vec<Words> {
        if self.found.is_empty() {
            return vec![[Some(self.nothing.clone()), None, None]];
        }
        let words = |choice: &Choice| {
            [
                Some(choice.name.clone()),
                choice.note.clone(),
                choice.mark.clone(),
            ]
        };
        self.found.iter().map(words).collect()
    }
}

/// Lists the choices for the words typed; with none typed, a short list.
pub type FindChoices = Rc<dyn Fn(&str, &App) -> Choices>;

/// Build the menu, which lists again when `source` changes. Attach it with
/// [`PopupMenuItem::submenu`].
pub fn search_menu<Source: 'static>(
    hint: &'static str,
    source: &Entity<Source>,
    find: FindChoices,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PopupMenu> {
    let list = SearchList {
        hint,
        search: cx.new(|cx| InputState::new(window, cx).placeholder(hint)),
        find,
        listed: Rc::default(),
    };
    PopupMenu::build(window, cx, |menu, window, cx| {
        type_in_box_once_entered(&list.search, window, cx);
        list.clone().list_again_when_typed(window, cx);
        list.clone().list_again_when_changed(source, window, cx);
        list.fill(menu, cx)
    })
}

/// Entered from the keyboard, the menu takes the focus, not its box.
fn type_in_box_once_entered(
    search: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) {
    let search = search.clone();
    cx.observe_in(&cx.entity(), window, move |menu, _, window, cx| {
        if menu.focus_handle(cx).is_focused(window) {
            type_in(&search, window, cx);
        }
    })
    .detach();
}

/// The box and what is listed under it.
#[derive(Clone)]
struct SearchList {
    hint: &'static str,
    search: Entity<InputState>,
    find: FindChoices,
    /// The words of the choices listed now.
    listed: Rc<RefCell<Vec<Words>>>,
}

impl SearchList {
    fn typed(&self, cx: &App) -> SharedString {
        self.search.read(cx).value()
    }

    fn found(&self, cx: &App) -> Choices {
        (self.find)(&self.typed(cx), cx)
    }

    fn list_again_when_typed(self, window: &mut Window, cx: &mut Context<PopupMenu>) {
        let mut listed_for = SharedString::default();
        let search = self.search.clone();
        cx.subscribe_in(&search, window, move |menu, _, event, window, cx| {
            let typed = self.typed(cx);
            // Letters typed at once each say so, all with the same words by then.
            if !matches!(event, InputEvent::Change) || typed == listed_for {
                return;
            }
            listed_for = typed;
            self.list_again(menu, window, cx);
            select_first_choice(window, cx);
        })
        .detach();
    }

    /// The source changes for many reasons, and listing again loses the
    /// choice reached, so only when what is listed would differ.
    fn list_again_when_changed<Source: 'static>(
        self,
        source: &Entity<Source>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) {
        cx.observe_in(source, window, move |menu, _, window, cx| {
            if self.found(cx).words() == *self.listed.borrow() {
                return;
            }
            self.list_again(menu, window, cx);
            if !self.typed(cx).is_empty() {
                select_first_choice(window, cx);
            }
        })
        .detach();
    }

    fn list_again(&self, menu: &mut PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) {
        menu.rebuild(window, cx, |menu, _, cx| self.fill(menu, cx));
    }

    fn fill(&self, menu: PopupMenu, cx: &App) -> PopupMenu {
        let choices = self.found(cx);
        self.listed.replace(choices.words());
        let menu = menu
            .min_w(px(WIDTH))
            .max_w(px(WIDTH))
            .max_h(px(TALLEST))
            .scrollable(true)
            .item(search_row(self.hint, self.search.clone()));
        if choices.found.is_empty() {
            return menu.item(PopupMenuItem::label(choices.nothing));
        }
        choices.found.into_iter().fold(menu, |menu, choice| {
            menu.item(choice_row(choice, self.search.clone()))
        })
    }
}

/// So Return takes the best match.
fn select_first_choice(window: &mut Window, cx: &mut App) {
    window.dispatch_action(SelectDown.boxed_clone(), cx);
}

/// Not a choice itself, so the arrows pass over it.
fn search_row(hint: &'static str, search: Entity<InputState>) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        div()
            .id("menu-search")
            .test_support()
            .w_full()
            .capture_action(leave_when_empty::<MoveLeft>(&search, SelectLeft))
            .capture_action(leave_when_empty::<MoveRight>(&search, SelectRight))
            .on_mouse_move(type_when_pointed_at(&search))
            .child(Input::new(&search).aria_label(hint))
    })
    .disabled(true)
}

fn choice_row(choice: Choice, search: Entity<InputState>) -> PopupMenuItem {
    let spoken = [
        Some(&choice.name),
        choice.note.as_ref(),
        choice.mark.as_ref(),
    ]
    .into_iter()
    .flatten()
    .map(|words| words.as_ref())
    .collect::<Vec<&str>>()
    .join(", ");
    let choose = choice.choose.clone();
    PopupMenuItem::element(move |_, _| {
        h_flex()
            .id("menu-choice")
            .test_support()
            .w_full()
            .h(px(ROW_HEIGHT))
            .gap(px(8.))
            .on_mouse_move(type_when_pointed_at(&search))
            .child(div().min_w_0().truncate().child(choice.name.clone()))
            .child(muted(choice.note.clone()).flex_1().min_w_0().truncate())
            .child(muted(choice.mark.clone()).flex_none())
    })
    .accessibility_label(spoken)
    .on_click(move |_, window, cx| choose(window, cx))
}

fn muted(words: Option<SharedString>) -> gpui_kit::Div {
    div()
        .text_size(px(look::size::CAPTION))
        .text_color(rgb(TEXT_MUTED))
        .children(words)
}

/// With no words to move through, the side arrows go back to the menu beside.
fn leave_when_empty<Move: Action>(
    search: &Entity<InputState>,
    leave: impl Action,
) -> impl Fn(&Move, &mut Window, &mut App) + 'static {
    let search = search.clone();
    move |_, window, cx| {
        if search.read(cx).value().is_empty() {
            cx.stop_propagation();
            window.dispatch_action(leave.boxed_clone(), cx);
        }
    }
}

/// Opened by pointing, the menu beside keeps the keys until the pointer
/// comes in.
fn type_when_pointed_at(
    search: &Entity<InputState>,
) -> impl Fn(&gpui_kit::MouseMoveEvent, &mut Window, &mut App) + 'static {
    let search = search.clone();
    move |_, window, cx| type_in(&search, window, cx)
}

fn type_in(search: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    if !search.focus_handle(cx).is_focused(window) {
        search.update(cx, |search, cx| search.focus(window, cx));
    }
}
