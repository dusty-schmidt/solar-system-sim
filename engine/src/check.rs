//! Checks the books (energy.rs) while the run goes on. Adding up the pulls between all pairs of 50,000 bodies keeps every processor thread busy for
//! half a second, and on screen everything would stand still meanwhile. So one extra thread does it, with a copy of the bodies.
use crate::sim::Sim;
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);
/// With many bodies a check takes seconds. Then rest this many times as long as it took.
const REST: u32 = 10;

pub struct Check {
    helper: ThreadPool, // of one thread
    under_way: Option<(Instant, Receiver<(f64, f64)>)>,
    next: Instant,
    hurried: bool,                 // not to wait for that
    checked: Option<usize>,        // the step that the last check was about
    pub found: Option<(f64, f64)>, // energy and spin that changed without a reason; None until the first check of a run is done
}

impl Check {
    pub fn new() -> Check {
        let helper = ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        Check { helper, under_way: None, next: Instant::now(), hurried: false, checked: None, found: None }
    }

    /// Another run: what was found no longer counts, nor does what is under way.
    pub fn forget(&mut self) {
        (self.under_way, self.checked, self.found) = (None, None, None);
        self.hurry();
    }

    /// Do the next check without a rest.
    pub fn hurry(&mut self) {
        self.hurried = true;
    }

    /// Starts a check when it is time for one, and says whether an earlier one has just been completed.
    pub fn update(&mut self, sim: &Sim) -> bool {
        if let Some((started, answer)) = &self.under_way {
            let Ok(found) = answer.try_recv() else { return false };
            self.next = Instant::now() + (REST * started.elapsed()).max(EVERY);
            self.found = Some(found);
            self.under_way = None;
            return true;
        }
        if (self.hurried || Instant::now() >= self.next) && self.checked != Some(sim.steps) {
            self.hurried = false;
            self.checked = Some(sim.steps);
            let (tell, answer) = channel();
            let copy = sim.copy_for_books();
            self.helper.spawn(move || {
                let _ = tell.send(copy.unexplained()); // nobody listens any more if another run has begun
            });
            self.under_way = Some((Instant::now(), answer));
        }
        false
    }
}
