use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::{App, Context, IntoElement, ParentElement as _, Styled as _, Window, div};

use crate::track_column::TrackColumn;

/// Rows for the track table, in the order the user sorted them.
#[derive(Default)]
pub struct TrackTable {
    tracks: Arc<Vec<ListedTrack>>,
    /// Indexes into `tracks`, in display order.
    order: Vec<usize>,
    sort: Option<(TrackColumn, ColumnSort)>,
}

impl TrackTable {
    /// Whether `tracks` is the list already shown, so it need not be reloaded.
    pub fn is_showing(&self, tracks: &Arc<Vec<ListedTrack>>) -> bool {
        Arc::ptr_eq(&self.tracks, tracks)
    }

    /// Show a new list, keeping the user's sort.
    pub fn show(&mut self, tracks: Arc<Vec<ListedTrack>>) {
        self.tracks = tracks;
        self.apply_sort();
    }

    fn apply_sort(&mut self) {
        self.order = (0..self.tracks.len()).collect();
        let Some((column, sort)) = self.sort else { return };
        let tracks = &self.tracks;
        match sort {
            ColumnSort::Ascending => self.order.sort_by(|&a, &b| column.compare(&tracks[a], &tracks[b])),
            ColumnSort::Descending => self.order.sort_by(|&a, &b| column.compare(&tracks[b], &tracks[a])),
            ColumnSort::Default => {}
        }
    }

    /// The track shown at `row_ix`, if the row still exists.
    pub fn track_id(&self, row_ix: usize) -> Option<TrackId> {
        let index = *self.order.get(row_ix)?;
        Some(self.tracks[index].track.id())
    }

    fn row(&self, row_ix: usize) -> &ListedTrack {
        &self.tracks[self.order[row_ix]]
    }
}

impl TableDelegate for TrackTable {
    fn columns_count(&self, _: &App) -> usize {
        TrackColumn::ALL.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.order.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let column = TrackColumn::ALL[col_ix];
        Column::new(column.key(), column.name()).sortable().width(column_width(column))
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        self.sort = Some((TrackColumn::ALL[col_ix], sort));
        self.apply_sort();
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().truncate().child(TrackColumn::ALL[col_ix].text(self.row(row_ix)))
    }
}

fn column_width(column: TrackColumn) -> f32 {
    match column {
        TrackColumn::Title => 320.,
        TrackColumn::Artist => 200.,
        TrackColumn::Bpm => 70.,
        TrackColumn::Labels => 220.,
        TrackColumn::TopPrediction => 160.,
    }
}
