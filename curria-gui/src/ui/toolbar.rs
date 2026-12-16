use gpui_kit::base::h_flex;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, IndexPath};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};

use crate::state::LibraryState;

/// The label filter's first item, which shows every track.
const ALL_LABELS: &str = "All labels";

/// Search box, search status, and the label filter.
pub struct Toolbar {
    state: Entity<LibraryState>,
    search_input: Entity<InputState>,
    label_filter: Entity<SelectState<Vec<String>>>,
    shown_labels: Vec<String>,
    _subscriptions: Vec<Subscription>,
}

impl Toolbar {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search the library, e.g. \"dark rolling techno\"")
        });
        let label_filter =
            cx.new(|cx| SelectState::new(filter_items(Vec::new()), Some(IndexPath::default()), window, cx));
        let subscriptions = vec![
            cx.subscribe(&search_input, Self::on_search_input),
            cx.subscribe(&label_filter, Self::on_label_filter),
            cx.observe_in(&state, window, Self::on_state_change),
        ];
        Self { state, search_input, label_filter, shown_labels: Vec::new(), _subscriptions: subscriptions }
    }

    fn on_search_input(&mut self, input: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>) {
        if let InputEvent::PressEnter { .. } = event {
            let query = input.read(cx).value().to_string();
            self.state.update(cx, |state, _| state.search_for(query));
        }
    }

    fn on_label_filter(
        &mut self,
        _: Entity<SelectState<Vec<String>>>,
        event: &SelectEvent<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(choice) = event;
        let label = choice.clone().filter(|choice| choice != ALL_LABELS);
        self.state.update(cx, |state, _| state.filter_by_label(label));
    }

    /// Keep the filter's labels in step with the library's.
    fn on_state_change(&mut self, state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) {
        let labels = state.read(cx).tracks().label_names();
        if labels != self.shown_labels {
            self.label_filter
                .update(cx, |select, cx| select.set_items(filter_items(labels.clone()), window, cx));
            self.shown_labels = labels;
        }
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.state.update(cx, |state, _| state.clear_search());
    }

    fn render_search_status(&self, cx: &mut Context<Self>) -> AnyElement {
        let search = self.state.read(cx).search();
        let status = if search.is_pending() {
            Some("Searching…".to_string())
        } else if search.found_no_embeddings() {
            Some("No tracks have embeddings yet. Run Ingest first.".to_string())
        } else {
            search.hits().map(|hits| format!("{} hits for \"{}\"", hits.len(), search.query()))
        };
        let active = search.is_active();

        h_flex()
            .gap_2()
            .text_color(cx.theme().muted_foreground)
            .children(status)
            .children(active.then(|| {
                Button::new("clear-search")
                    .label("Clear")
                    .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
            }))
            .into_any_element()
    }
}

fn filter_items(labels: Vec<String>) -> Vec<String> {
    std::iter::once(ALL_LABELS.to_string()).chain(labels).collect()
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let track_count = self.state.read(cx).tracks().len();
        h_flex()
            .gap_3()
            .p_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().w(px(420.)).child(Input::new(&self.search_input)))
            .child(self.render_search_status(cx))
            .child(div().flex_1())
            .child(div().w(px(200.)).child(Select::new(&self.label_filter)))
            .child(div().text_color(cx.theme().muted_foreground).child(format!("{track_count} tracks")))
    }
}
