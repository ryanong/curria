/// Where a sloping edge crosses one column of pixels, from its highest to its
/// lowest point. Positions count pixels downwards, and the shape is below it.
#[derive(Debug, Clone, Copy)]
pub struct SoftEdge {
    highest: f32,
    lowest: f32,
}

impl SoftEdge {
    pub fn between(left: f32, right: f32) -> Self {
        Self {
            highest: left.min(right),
            lowest: left.max(right),
        }
    }

    /// The first row that the shape covers whole.
    pub fn solid_from(&self) -> f32 {
        self.lowest.ceil()
    }

    /// The rows the edge runs through, each with how much of it is covered.
    pub fn partly_covered(self) -> impl Iterator<Item = (f32, f32)> {
        let (first, end) = (self.highest.floor() as i32, self.solid_from() as i32);
        (first..end).map(move |row| {
            let row = row as f32;
            (row, self.covered_above(row + 1.0) - self.covered_above(row))
        })
    }

    /// How much of the column the shape covers above a position.
    fn covered_above(&self, position: f32) -> f32 {
        if position <= self.highest {
            0.0
        } else if position < self.lowest {
            (position - self.highest).powi(2) / (2.0 * (self.lowest - self.highest))
        } else {
            position - (self.highest + self.lowest) / 2.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(left: f32, right: f32) -> Vec<(f32, f32)> {
        SoftEdge::between(left, right).partly_covered().collect()
    }

    #[test]
    fn a_level_edge_covers_its_row_in_part() {
        assert_eq!(rows(3.25, 3.25), [(3.0, 0.75)]);
    }

    #[test]
    fn a_level_edge_between_two_rows_needs_no_softening() {
        assert_eq!(rows(3.0, 3.0), []);
    }

    #[test]
    fn a_steep_edge_covers_more_of_each_row_further_down() {
        assert_eq!(rows(4.0, 2.0), [(2.0, 0.25), (3.0, 0.75)]);
    }

    #[test]
    fn the_shape_is_solid_below_the_lowest_point() {
        assert_eq!(SoftEdge::between(2.5, 4.5).solid_from(), 5.0);
    }
}
