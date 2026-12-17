use std::time::{Duration, Instant};

use curria::Check;

/// Something the user did that the model may have to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateSignal {
    /// A rating was saved.
    Rated,
    /// The user is working in the app.
    Active,
    FullCheckRequested,
}

/// How long to wait before updating.
#[derive(Debug, Clone, Copy)]
pub struct UpdateTiming {
    /// From the last rating to the update that follows it.
    pub settle: Duration,
    /// From the user's last action to a full check.
    pub idle: Duration,
}

impl Default for UpdateTiming {
    fn default() -> Self {
        Self {
            settle: Duration::from_secs(2),
            idle: Duration::from_secs(5 * 60),
        }
    }
}

/// Why an update runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    AfterRatings,
    RequestedCheck,
    IdleCheck,
}

impl Update {
    pub fn check(self) -> Check {
        match self {
            Self::AfterRatings => Check::Quick,
            Self::RequestedCheck | Self::IdleCheck => Check::Full,
        }
    }
}

/// Decides which update runs when. Holds no clock: callers pass the time.
pub struct UpdateSchedule {
    timing: UpdateTiming,
    /// The last rating no update has started for.
    unlearned_rating: Option<Instant>,
    full_check_requested: bool,
    last_active: Instant,
    /// Whether an idle check was already started since the user last acted.
    idle_check_started: bool,
}

impl UpdateSchedule {
    pub fn new(timing: UpdateTiming, now: Instant) -> Self {
        Self {
            timing,
            unlearned_rating: None,
            full_check_requested: false,
            last_active: now,
            idle_check_started: false,
        }
    }

    pub fn receive(&mut self, signal: UpdateSignal, now: Instant) {
        self.last_active = now;
        self.idle_check_started = false;
        match signal {
            UpdateSignal::Rated => self.unlearned_rating = Some(now),
            UpdateSignal::FullCheckRequested => self.full_check_requested = true,
            UpdateSignal::Active => {}
        }
    }

    /// The next update and when it may start, if nothing else happens.
    /// Ratings come first, so a full check always measures all of them.
    pub fn next(&self) -> Option<(Update, Instant)> {
        if let Some(rated_at) = self.unlearned_rating {
            return Some((Update::AfterRatings, rated_at + self.timing.settle));
        }
        if self.full_check_requested {
            return Some((Update::RequestedCheck, self.last_active));
        }
        (!self.idle_check_started).then(|| (Update::IdleCheck, self.last_active + self.timing.idle))
    }

    /// The update to start now, if one is due.
    pub fn start_due(&mut self, now: Instant) -> Option<Update> {
        let (update, _) = self.next().filter(|(_, at)| *at <= now)?;
        match update {
            Update::AfterRatings => self.unlearned_rating = None,
            Update::RequestedCheck => self.full_check_requested = false,
            Update::IdleCheck => self.idle_check_started = true,
        }
        Some(update)
    }

    /// Whether what happened since `running` started means it should stop: a
    /// rating it does not include, or the user's return to an idle check.
    pub fn interrupts(&self, running: Update) -> bool {
        let user_returned = running == Update::IdleCheck && !self.idle_check_started;
        self.unlearned_rating.is_some() || user_returned
    }

    /// `update` was stopped early. A requested check is still owed.
    pub fn stopped(&mut self, update: Update) {
        self.full_check_requested |= update == Update::RequestedCheck;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn schedule_at(now: Instant) -> UpdateSchedule {
        UpdateSchedule::new(UpdateTiming::default(), now)
    }

    #[test]
    fn several_quick_ratings_cause_one_update_after_the_last() {
        let start = Instant::now();
        let mut schedule = schedule_at(start);
        schedule.receive(UpdateSignal::Rated, start);
        schedule.receive(UpdateSignal::Rated, start + SECOND);

        assert_eq!(schedule.start_due(start + 2 * SECOND), None);
        assert_eq!(
            schedule.start_due(start + 3 * SECOND),
            Some(Update::AfterRatings)
        );
        assert_eq!(schedule.start_due(start + 10 * SECOND), None);
    }

    #[test]
    fn a_rating_interrupts_every_kind_of_update() {
        for running in [
            Update::AfterRatings,
            Update::RequestedCheck,
            Update::IdleCheck,
        ] {
            let start = Instant::now();
            let mut schedule = schedule_at(start);

            schedule.receive(UpdateSignal::Rated, start);

            assert!(schedule.interrupts(running), "{running:?}");
        }
    }

    #[test]
    fn a_requested_check_starts_at_once_and_outlasts_the_users_activity() {
        let start = Instant::now();
        let mut schedule = schedule_at(start);
        schedule.receive(UpdateSignal::FullCheckRequested, start);

        assert_eq!(schedule.start_due(start), Some(Update::RequestedCheck));
        schedule.receive(UpdateSignal::Active, start + SECOND);
        assert!(!schedule.interrupts(Update::RequestedCheck));
    }

    #[test]
    fn a_requested_check_stopped_by_a_rating_runs_after_the_rating_is_learned() {
        let start = Instant::now();
        let mut schedule = schedule_at(start);
        schedule.receive(UpdateSignal::Rated, start);
        schedule.stopped(Update::RequestedCheck);

        assert_eq!(
            schedule.start_due(start + 2 * SECOND),
            Some(Update::AfterRatings)
        );
        assert_eq!(
            schedule.start_due(start + 2 * SECOND),
            Some(Update::RequestedCheck)
        );
    }

    #[test]
    fn an_idle_check_starts_once_after_five_minutes_without_activity() {
        let start = Instant::now();
        let mut schedule = schedule_at(start);
        schedule.receive(UpdateSignal::Active, start + 60 * SECOND);

        assert_eq!(schedule.start_due(start + 359 * SECOND), None);
        assert_eq!(
            schedule.start_due(start + 360 * SECOND),
            Some(Update::IdleCheck)
        );
        assert_eq!(schedule.start_due(start + 1000 * SECOND), None);
    }

    #[test]
    fn the_users_return_interrupts_an_idle_check() {
        let start = Instant::now();
        let mut schedule = schedule_at(start);
        schedule.start_due(start + 300 * SECOND);
        assert!(!schedule.interrupts(Update::IdleCheck));

        schedule.receive(UpdateSignal::Active, start + 301 * SECOND);

        assert!(schedule.interrupts(Update::IdleCheck));
    }
}
