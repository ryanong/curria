//! The side menu with a search box, opened from a menu in a window of its own.
//! GPUI's macOS platform runs only on the main thread, so these don't use the
//! test harness.

use std::cell::RefCell;
use std::rc::Rc;

use curria_gui::ui::search_menu::{Choice, Choices, FindChoices, search_menu};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, DismissEvent, Entity, Focusable as _,
    HeadlessAppContext, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowBounds,
    WindowOptions, div, point, px, size,
};

const SETS: [&str; 3] = ["Friday", "Saturday", "Sunday"];

type Log = Rc<RefCell<Vec<String>>>;

/// A window showing a menu until it is dismissed.
struct Host {
    menu: Option<Entity<PopupMenu>>,
}

impl Host {
    fn new(chosen: Log, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sets = search_menu(
            "Find a set",
            &cx.entity(),
            sets_logging_to(chosen),
            window,
            cx,
        );
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            menu.item(PopupMenuItem::submenu("Add to set", sets))
        });
        cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        Self { menu: Some(menu) }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().absolute().children(self.menu.clone()))
    }
}

fn sets_logging_to(chosen: Log) -> FindChoices {
    Rc::new(move |typed: &str, _: &App| Choices {
        found: SETS
            .into_iter()
            .filter(|name| name.to_lowercase().contains(typed))
            .map(|name| {
                let chosen = chosen.clone();
                Choice {
                    name: name.into(),
                    note: None,
                    mark: None,
                    choose: Rc::new(move |_, _| chosen.borrow_mut().push(name.into())),
                }
            })
            .collect(),
        nothing: "No sets match".into(),
    })
}

struct MenuUi {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    host: Entity<Host>,
    chosen: Log,
}

impl MenuUi {
    fn open() -> Self {
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            std::sync::Arc::new(curria_gui::ui::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(gpui_kit::init);
        let chosen = Log::default();
        let host: Rc<RefCell<Option<Entity<Host>>>> = Rc::default();
        let (log, built) = (chosen.clone(), host.clone());
        cx.update(|cx| {
            gpui_kit::open_window(window_options(), cx, move |window, cx| {
                let host = cx.new(|cx| Host::new(log, window, cx));
                *built.borrow_mut() = Some(host.clone());
                host
            })
            .detach()
        });
        cx.run_until_parked();
        let window = cx.update(|cx| cx.windows()[0]);
        let host = host.borrow_mut().take().expect("the window did not open");
        Self {
            cx,
            window,
            host,
            chosen,
        }
    }

    fn in_window(&mut self, act: impl FnOnce(&mut Window, &mut App)) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx);
                window.render_frame(cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn press(&mut self, key: &str) {
        self.in_window(|window, cx| window.press(key, cx));
    }

    fn type_words(&mut self, words: &str) {
        self.in_window(|window, cx| window.input(words, cx));
    }

    fn point_at(&mut self, id: &'static str) {
        self.in_window(|window, cx| window.hover(id, cx));
    }

    /// Point at the only item of the first menu.
    fn point_at_add_to_set(&mut self) {
        self.in_window(|window, cx| window.within("items").hover(0usize, cx));
    }

    fn enter_side_menu_by_keyboard(&mut self) {
        self.press("down");
        self.press("right");
    }

    fn chosen(&self) -> Vec<String> {
        self.chosen.borrow().clone()
    }

    fn is_open(&mut self) -> bool {
        self.cx.update(|cx| self.host.read(cx).menu.is_some())
    }
}

fn window_options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(960.), px(600.)),
        })),
        focus: false,
        show: false,
        ..Default::default()
    }
}

fn typing_then_return_chooses_the_best_match() {
    let mut ui = MenuUi::open();
    ui.enter_side_menu_by_keyboard();

    ui.type_words("sat");
    ui.press("enter");

    assert_eq!(ui.chosen(), ["Saturday"]);
    assert!(!ui.is_open());
}

fn the_arrows_move_through_the_results_while_typing() {
    let mut ui = MenuUi::open();
    ui.enter_side_menu_by_keyboard();
    ui.type_words("day");

    ui.press("down");
    ui.press("down");
    ui.press("up");
    ui.press("enter");

    assert_eq!(ui.chosen(), ["Saturday"]);
}

fn typing_goes_on_after_an_arrow() {
    let mut ui = MenuUi::open();
    ui.enter_side_menu_by_keyboard();
    ui.type_words("s");
    ui.press("down");

    ui.type_words("un");
    ui.press("enter");

    assert_eq!(ui.chosen(), ["Sunday"]);
}

fn escape_closes_every_menu_and_chooses_nothing() {
    let mut ui = MenuUi::open();
    ui.enter_side_menu_by_keyboard();
    ui.type_words("sat");

    ui.press("escape");

    assert!(!ui.is_open());
    assert_eq!(ui.chosen(), [""; 0]);
}

fn pointing_into_the_side_menu_types_in_its_box() {
    let mut ui = MenuUi::open();
    ui.point_at_add_to_set();

    ui.point_at("menu-search");
    ui.type_words("sun");
    ui.press("enter");

    assert_eq!(ui.chosen(), ["Sunday"]);
}

fn clicking_the_box_keeps_the_menus_open() {
    let mut ui = MenuUi::open();
    ui.point_at_add_to_set();

    ui.in_window(|window, cx| window.click("menu-search", cx));

    assert!(ui.is_open());
}

fn left_in_an_empty_box_goes_back_to_the_first_menu() {
    let mut ui = MenuUi::open();
    ui.enter_side_menu_by_keyboard();
    ui.press("left");

    ui.press("right");
    ui.type_words("fri");
    ui.press("enter");

    assert_eq!(ui.chosen(), ["Friday"]);
}

macro_rules! run {
    ($($case:ident),* $(,)?) => {
        $(
            $case();
            println!("{} ... ok", stringify!($case));
        )*
    };
}

#[cfg(target_os = "macos")]
fn main() {
    run![
        typing_then_return_chooses_the_best_match,
        the_arrows_move_through_the_results_while_typing,
        typing_goes_on_after_an_arrow,
        escape_closes_every_menu_and_chooses_nothing,
        pointing_into_the_side_menu_types_in_its_box,
        clicking_the_box_keeps_the_menus_open,
        left_in_an_empty_box_goes_back_to_the_first_menu,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}
