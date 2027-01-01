//! Keeps the simulation running at the chosen pace, carries out what the page asks for, and makes the pictures that are sent to it.
//! It has a thread of its own. The viewers (server.rs) have theirs, and pick up the newest picture when they are ready for it, so
//! a slow phone cannot hold up the simulation.
use crate::auto::{Auto, CALM, HOLD_SECONDS, Meetings, RACE, settled};
use crate::card::Card;
use crate::check::Check;
use crate::disk::Random;
use crate::draw::{draw, new_seed};
use crate::gallery::Gallery;
use crate::picture::{Body, Look, Picture, Screen, pack};
use crate::save::write_safely;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::length;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

const PICTURE_EVERY: Duration = Duration::from_millis(50);
/// How often the bodies are looked at again to see how far they have cooled.
const LOOKS_EVERY: Duration = Duration::from_secs(1);
/// Slowest and fastest speed to ask for, in simulated years per second. No computer reaches the fastest, so it means: as fast as possible.
const SPEEDS: (f64, f64) = (1e-4, RACE);
const DIAGNOSTICS_EVERY: Duration = Duration::from_secs(1);
const DETAIL_EVERY: Duration = Duration::from_secs(1);
const SAVE_EVERY: Duration = Duration::from_secs(300);

/// What a viewer can ask for. In JSON: { "type": "play", "value": true }.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Request {
    New {
        cfg: Map<String, Value>,
        #[serde(default)]
        draw: bool, // the star and its disk, instead of taking those in cfg
    },
    Load {
        run: String,
    },
    Play {
        value: bool,
    },
    Speed {
        value: f64,
    }, // simulated years per second, at most
    Auto {
        value: bool,
    },
    SavePreset {
        name: String,
        cfg: Map<String, Value>,
    },
    DeletePreset {
        name: String,
    },
    Export,
    Keep, // this system in the gallery, as it is now
    OpenKept {
        id: u64,
    },
    DeleteKept {
        id: u64,
    },
    Select {
        id: Option<u32>,
    }, // a watcher may send this one,
    Arrived, // and this one after every picture. The server takes care of it.
    #[serde(skip)]
    Stop,
}

pub struct Message {
    pub viewer: usize,
    pub request: Request,
    pub answer: Sender<String>, // JSON
}

/// What is remembered besides the run itself.
#[derive(Clone, Serialize, Deserialize)]
struct Memory {
    playing: bool,
    speed: f64,
    auto: Option<Auto>,
    #[serde(default)]
    finished: bool, // whether this system had settled when it was last looked at. It goes into the gallery when that happens
    #[serde(default)]
    presets: Map<String, Value>,
}

/// How fast the run really goes, looked at once a second.
struct Progress {
    since: Instant,
    year: f64,
    late: bool,         // whether it fell behind the chosen speed
    speed: Option<f64>, // simulated years per second; None if it keeps up
}

impl Progress {
    fn update(&mut self, year: f64) {
        let seconds = self.since.elapsed().as_secs_f64();
        if seconds >= 1.0 {
            let speed = self.late.then_some((year - self.year) / seconds);
            *self = Progress { since: Instant::now(), year, late: false, speed };
        }
    }
}

pub struct Show {
    sim: Sim,
    memory: Memory,
    gallery: Gallery,
    folder: PathBuf,
    inbox: Receiver<Message>,
    screen: Arc<Screen>,
    selected: HashMap<usize, (u32, Sender<String>)>, // the body that each viewer looks at
    random: Random,

    owed: f64, // simulated years that should have passed by now, but have not been worked out yet
    settled_since: Option<Instant>,
    meetings: Meetings, // of planets, for the pace of auto mode
    year_takes: f64,    // seconds that this computer now needs for a simulated year
    progress: Progress,
    card: Option<Card>, // while it is not in use, because the processor is faster
    compared_at: usize, // number of bodies when the two were last compared

    check: Check, // of energy and spin
    diagnostics: Value,
    diagnostics_next: Instant,
    detail_next: Instant,
    save_next: Instant,
    bodies: Arc<Vec<Body>>,
    bodies_changes: usize,
    looks_next: Instant,
    origins: HashMap<u32, f64>,
    pictures: usize,
    error: Option<String>,
}

impl Show {
    /// Goes on with the run saved in `folder`, or starts a new one.
    pub fn new(folder: PathBuf, card: Option<Card>, inbox: Receiver<Message>, screen: Arc<Screen>) -> Show {
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).ok();
        let memory = read("memory.json").and_then(|text| serde_json::from_str(&text).ok());
        let memory = memory.unwrap_or(Memory { playing: false, speed: 1.0, auto: None, finished: false, presets: Map::new() });
        let mut error = None;
        let saved =
            read("run.json").and_then(|text| Sim::load(&text, None).map_err(|e| error = Some(format!("Saved run not loaded: {e}"))).ok());
        if saved.is_none() && error.is_some() {
            let _ = std::fs::rename(folder.join("run.json"), folder.join("run-not-loaded.json")); // keep it, whatever is wrong with it
        }
        let sim = saved.unwrap_or_else(|| Sim::new(Settings::new(&Map::new()).unwrap(), None));
        let now = Instant::now();
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        Show {
            sim,
            memory,
            gallery: Gallery::open(folder.join("gallery")),
            folder,
            inbox,
            screen,
            selected: HashMap::new(),
            random: Random::new(clock.as_millis() as u32 as f64),
            owed: 0.0,
            settled_since: None,
            meetings: Meetings::default(),
            year_takes: 0.2, // a guess, until the first steps
            progress: Progress { since: now, year: 0.0, late: false, speed: None },
            card,
            compared_at: 0,
            check: Check::new(),
            diagnostics: Value::Null,
            diagnostics_next: now,
            detail_next: now,
            save_next: now + SAVE_EVERY,
            bodies: Arc::default(),
            bodies_changes: usize::MAX,
            looks_next: now,
            origins: HashMap::new(),
            pictures: 0,
            error,
        }
    }

    /// Runs until it is told to stop.
    pub fn run(mut self) {
        let mut last = Instant::now();
        // More pictures than this would only keep the browsers busy. Moving a slider sends hundreds of requests per second, for example.
        let mut next_picture = last;
        let mut outdated = true; // whether something has changed since the last picture
        loop {
            let mut wait = if self.memory.playing { Duration::from_millis(5) } else { DETAIL_EVERY };
            if outdated {
                wait = wait.min(next_picture.saturating_duration_since(Instant::now()));
            }
            if self.owed >= self.sim.step_length() {
                wait = Duration::ZERO; // behind schedule
            }
            // Requests come first. One at a time, until there are none left.
            let mut asked = false;
            while let Ok(message) = self.inbox.recv_timeout(if asked { Duration::ZERO } else { wait }) {
                if matches!(message.request, Request::Stop) {
                    return self.save();
                }
                self.answer(message);
                asked = true;
            }
            let passed = last.elapsed().as_secs_f64().min(0.1);
            last = Instant::now();
            if self.memory.playing {
                self.play(passed);
            }
            if self.check.update(&self.sim) {
                self.diagnostics_next = Instant::now();
                outdated = true;
            }
            outdated |= self.memory.playing || asked;
            if outdated && Instant::now() >= next_picture {
                next_picture = Instant::now() + PICTURE_EVERY;
                self.make_picture();
                outdated = false;
            }
            if Instant::now() >= self.detail_next {
                self.detail_next = Instant::now() + DETAIL_EVERY;
                self.send_details();
            }
            if self.memory.playing && Instant::now() >= self.save_next {
                self.save();
            }
        }
    }

    fn answer(&mut self, message: Message) {
        let result = match message.request {
            Request::New { cfg, draw: false } => self.start(&cfg),
            Request::New { cfg, draw: true } => draw(&cfg, new_seed(&mut self.random)).and_then(|drawn| self.start(&drawn)),
            Request::Load { run } => Sim::load(&run, None).map(|sim| {
                self.memory.auto = None;
                self.memory.playing = false;
                self.replace(sim);
            }),
            Request::Play { value } => {
                self.memory.playing = value;
                self.check.hurry();
                self.diagnostics_next = Instant::now(); // no newer ones come during a pause, so these have to be right
                self.save();
                Ok(())
            }
            Request::Speed { value } => {
                self.memory.speed = value.clamp(SPEEDS.0, SPEEDS.1);
                Ok(())
            }
            Request::Auto { value } => {
                self.memory.auto = value.then(|| Auto::around(&self.sim.settings));
                self.memory.playing |= value;
                self.settled_since = None;
                self.save_memory();
                Ok(())
            }
            Request::SavePreset { name, cfg } => Settings::new(&cfg).map(|_| {
                self.memory.presets.insert(name, Value::Object(cfg));
                self.save_memory();
            }),
            Request::DeletePreset { name } => {
                self.memory.presets.remove(&name);
                self.save_memory();
                Ok(())
            }
            Request::Export => {
                let _ = message.answer.send(format!(r#"{{"type":"export","t":{},"run":{}}}"#, self.sim.time, self.sim.save()));
                Ok(())
            }
            Request::Keep => self.gallery.keep(&self.sim, false),
            Request::OpenKept { id } => self.gallery.run(id).and_then(|run| Sim::load(&run, None)).map(|sim| {
                self.memory.auto = None;
                self.memory.playing = true;
                self.memory.speed = CALM; // to look at, as auto mode shows a settled system
                self.replace(sim);
            }),
            Request::DeleteKept { id } => self.gallery.delete(id),
            Request::Select { id } => {
                self.selected.remove(&message.viewer);
                if let Some(id) = id {
                    let _ = message.answer.send(self.detail(id)); // the first time right away, then with everyone else's
                    self.selected.insert(message.viewer, (id, message.answer.clone()));
                }
                Ok(())
            }
            Request::Arrived | Request::Stop => Ok(()),
        };
        if let Err(text) = result {
            let _ = message.answer.send(json!({ "type": "error", "message": text }).to_string());
        }
    }

    /// A new system with these settings. In auto mode later ones have as many bodies, and so on.
    fn start(&mut self, given: &Map<String, Value>) -> Result<(), String> {
        let settings = Settings::new(given)?;
        if self.memory.auto.is_some() {
            self.memory.auto = Some(Auto::around(&settings));
        }
        self.memory.playing = true;
        self.replace(Sim::new(settings, None));
        Ok(())
    }

    fn replace(&mut self, sim: Sim) {
        self.card = self.sim.card.take().or(self.card.take());
        self.sim = sim;
        self.owed = 0.0;
        self.progress = Progress { since: Instant::now(), year: self.sim.time, late: false, speed: None };
        self.settled_since = None;
        self.meetings = Meetings::default();
        self.compared_at = 0;
        self.error = None;
        self.memory.finished = settled(&self.sim); // one from the gallery or a file does not go into the gallery again
        self.bodies_changes = usize::MAX;
        self.check.forget();
        self.diagnostics_next = Instant::now();
        self.save();
    }

    /// Works out the steps that are due after `passed` seconds, but stops in time for the next picture.
    fn play(&mut self, passed: f64) {
        self.owed += self.pace() * passed;
        let end = Instant::now() + PICTURE_EVERY;
        while self.owed >= self.sim.step_length() && Instant::now() < end {
            self.choose_gravity();
            // If the maths breaks down, for example in a very extreme system, stop this run and not the whole program.
            let clock = Instant::now();
            let years = self.sim.step_length();
            let step = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.sim.step()));
            if step.is_err() {
                self.error = Some(format!("The run stopped in year {:.0}: a step could not be worked out", self.sim.time));
                self.memory.playing = false;
                if self.memory.auto.is_some() {
                    self.next_system();
                }
                return;
            }
            self.owed -= years;
            // An average that forgets slowly, because no two steps take equally long. It is about time and not about speed:
            // the average speed would hardly notice a step that takes ten times as long, and promise too much.
            self.year_takes += 0.02 * (clock.elapsed().as_secs_f64() / years - self.year_takes);
            if self.memory.auto.is_some() {
                self.meetings.update(&self.sim);
                self.forget_backlog(); // after a race, stop in time for a meeting
            }
        }
        self.forget_backlog();
        self.progress.update(self.sim.time);

        if !settled(&self.sim) {
            return;
        }
        if !self.memory.finished {
            self.finish();
        }
        if self.memory.auto.is_some() {
            let since = *self.settled_since.get_or_insert_with(Instant::now);
            if since.elapsed().as_secs_f64() >= HOLD_SECONDS {
                self.next_system();
            }
        }
    }

    /// The system has just settled, in auto mode or not.
    fn finish(&mut self) {
        self.memory.finished = true;
        self.sim.event("This system is finished, and is kept in the gallery".to_string());
        self.error = self.gallery.keep(&self.sim, true).err();
        self.save_memory();
    }

    /// Forgets about the years that cannot be caught up with, but always lets a whole step build up.
    fn forget_backlog(&mut self) {
        let most = (self.pace() * 0.1).max(2.0 * self.sim.step_length());
        self.progress.late |= self.owed > most;
        self.owed = self.owed.min(most);
    }

    fn next_system(&mut self) {
        let Some(auto) = &mut self.memory.auto else { return };
        if let Ok(settings) = auto.next(&mut self.random) {
            self.memory.playing = true;
            self.replace(Sim::new(settings, None));
        }
    }

    fn pace(&self) -> f64 {
        if self.memory.auto.is_some() { self.meetings.pace(&self.sim) } else { self.memory.speed }
    }

    /// The trip to the card and back takes time, so with few bodies the processor is faster. Where the line is depends on the
    /// computer, so try both, again whenever the number of bodies has changed by a fifth.
    fn choose_gravity(&mut self) {
        let count = self.sim.count();
        let similar = 5 * count > 4 * self.compared_at && 4 * count < 5 * self.compared_at;
        if similar || (self.card.is_none() && self.sim.card.is_none()) {
            return;
        }
        self.compared_at = count;
        let mut card = self.sim.card.take().or(self.card.take());
        let mut fastest = [f64::INFINITY; 2];
        let every = self.sim.settings.light_pulls_every; // some steps have more pulls than others, so time a whole round
        for _ in 0..5 {
            if 2.0 * fastest[1] < fastest[0] {
                break; // clear already, and with many bodies every round holds up the run
            }
            for time in &mut fastest {
                let clock = Instant::now();
                for _ in 0..every {
                    self.sim.steps += 1;
                    self.sim.find_pulls();
                }
                self.sim.steps -= every;
                *time = time.min(clock.elapsed().as_secs_f64());
                std::mem::swap(&mut self.sim.card, &mut card); // the other one's turn
            }
        }
        let [processor, on_card] = fastest;
        if on_card < processor { self.sim.card = card } else { self.card = card }
    }

    fn save(&mut self) {
        self.save_next = Instant::now() + SAVE_EVERY;
        self.write("run.json", &self.sim.save());
        self.save_memory();
    }

    fn save_memory(&self) {
        self.write("memory.json", &serde_json::to_string(&self.memory).unwrap());
    }

    fn write(&self, name: &str, text: &str) {
        if let Err(e) = write_safely(&self.folder.join(name), text) {
            eprintln!("Could not save {name}: {e}");
        }
    }

    fn detail(&self, id: u32) -> String {
        json!({ "type": "detail", "detail": self.sim.biography(id) }).to_string()
    }

    fn send_details(&mut self) {
        let mut selected = std::mem::take(&mut self.selected);
        // A viewer who has left does not take the answer, and is forgotten.
        selected.retain(|_, (id, answer)| answer.send(self.detail(*id)).is_ok());
        self.selected = selected;
    }

    fn make_picture(&mut self) {
        let sim = &self.sim;
        if Instant::now() >= self.diagnostics_next {
            self.diagnostics_next = Instant::now() + DIAGNOSTICS_EVERY;
            self.diagnostics = sim.diagnostics(self.check.found);
        }
        let changed = self.bodies_changes != sim.changes;
        if changed {
            self.bodies_changes = sim.changes;
            self.origins = sim.history.origins();
        }
        // They also cool down, but slowly.
        if changed || Instant::now() >= self.looks_next {
            self.looks_next = Instant::now() + LOOKS_EVERY;
            let (origins, star) = (&self.origins, sim.star_velocity());
            let large = 0.1 * sim.planet_mass();
            let body = |i: usize| {
                let id = sim.id[i];
                // A body from an old save without a record: where it is now is the best guess.
                let origin = origins.get(&id).copied().unwrap_or(length(sim.position[i]));
                let look = if sim.mass[i] < large {
                    Look::small(sim.glow(i))
                } else {
                    Look::planet(sim.glow(i), sim.surface(i, star), sim.axis(i))
                };
                Body { id, mass: sim.mass[i] as f32, gas: sim.matter[i].gas as f32, origin: origin as f32, look }
            };
            let bodies: Vec<Body> = (0..sim.count()).map(body).collect();
            if bodies != *self.bodies {
                self.bodies = Arc::new(bodies); // new ones, so they get sent
            }
        }

        // At a slow pace a step comes only every few seconds, so in between every body is drawn a little farther along its orbit.
        let ahead = self.owed.min(sim.step_length());
        let mut places = sim.places_ahead(ahead);
        sim.turn_moons(&mut places, ahead);
        let events: Vec<Value> = sim.events.iter().rev().take(12).rev().map(|(t, text)| json!({ "t": t, "text": text })).collect();
        let (gas, amounts) = sim.gas_picture();
        let header = json!({
            "type": "frame", "gasAt": gas, "t": sim.time, "shown": sim.time + ahead, "n": sim.count(), "cfg": sim.settings,
            "planet": sim.planet_mass(), "diag": self.diagnostics, "events": events, "error": self.error,
            "playing": self.memory.playing, "speed": self.memory.speed, "pace": self.memory.auto.as_ref().map(|_| self.pace()),
            "fastest": 1.0 / self.year_takes, "actual": self.progress.speed.unwrap_or(f64::INFINITY).min(self.pace()).min(1.0 / self.year_takes),
            "cycle": self.memory.auto.as_ref().map(|a| a.cycle),
        });
        self.pictures += 1;
        let picture = Picture {
            number: self.pictures,
            // Where the bodies are, seen from above, and how much gas there is.
            frame: pack(&header, places.into_iter().flat_map(|[x, y, _]| [x as f32, y as f32]).chain(amounts).flat_map(f32::to_le_bytes)),
            bodies: self.bodies.clone(),
            presets: json!({ "type": "presets", "presets": self.memory.presets }).to_string(),
            gallery: self.gallery.message.clone(),
        };
        *self.screen.picture.lock().unwrap() = Arc::new(picture);
        self.screen.bell.notify_all();
    }
}

impl Sim {
    /// `unexplained` is what the last check found, if there was one.
    fn diagnostics(&self, unexplained: Option<(f64, f64)>) -> Value {
        let moons = self.history.moons.values().filter(|moon| moon.lasting(self.time)).count() + self.impact_moon.iter().flatten().count();
        json!({
            "mergers": self.mergers, "hitRuns": self.bounces, "broken": self.history.breaks.len(), "accreted": self.fallen, "flung": self.history.flung.len(), "starMass": self.star_mass,
            "diskMass": self.mass.iter().sum::<f64>(), "iceMass": self.matter.iter().map(|m| m.ice).sum::<f64>(),
            "gasMass": self.matter.iter().map(|m| m.gas).sum::<f64>(), "gasLeft": self.gas.left, "moons": moons,
            "largest": self.mass.iter().copied().fold(0.0, f64::max), "planets": self.planet_list(), "dE": unexplained.map(|(energy, _)| energy), "dL": unexplained.map(|(_, spin)| spin),
            "gravity": self.card.as_ref().map_or(format!("{} processor threads", rayon::current_num_threads()), |c| c.name.clone()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn show_in(folder: &std::path::Path) -> Show {
        std::fs::create_dir_all(folder).unwrap();
        Show::new(folder.to_path_buf(), None, channel().1, Arc::default())
    }

    #[test]
    fn a_settled_system_makes_way_for_a_new_one_and_auto_mode_survives_a_restart() {
        let folder = std::env::temp_dir().join(format!("solar-engine-test-{}", std::process::id()));
        let mut show = show_in(&folder);
        let Value::Object(small) = json!({ "n": 30 }) else { unreachable!() };
        show.start(&small).unwrap();
        show.memory.auto = Some(Auto::around(&show.sim.settings));
        let seed = show.sim.settings.seed;
        show.sim.time = 300_000.0; // and still no planets
        show.play(0.0);
        assert!(show.settled_since.is_some() && show.sim.time == 300_000.0, "it stays on screen for a while");
        show.settled_since = Instant::now().checked_sub(Duration::from_secs_f64(HOLD_SECONDS));
        show.play(0.0);
        assert!(show.sim.time == 0.0 && show.sim.settings.seed != seed && show.sim.settings.n == 30);

        let again = show_in(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(again.memory.playing && again.memory.auto.unwrap().cycle == 2);
        assert_eq!(again.sim.settings.seed, show.sim.settings.seed);
    }

    #[test]
    fn a_settled_system_is_kept_once_and_can_be_opened_again() {
        let folder = std::env::temp_dir().join(format!("solar-engine-kept-{}", std::process::id()));
        let mut show = show_in(&folder);
        let ask = |show: &mut Show, request| show.answer(Message { viewer: 0, request, answer: channel().0 });
        let Value::Object(small) = json!({ "n": 30, "seed": 5 }) else { unreachable!() };
        show.start(&small).unwrap();
        show.sim.time = 300_000.0;
        for _ in 0..3 {
            show.play(0.0);
        }
        assert!(show.gallery.systems.len() == 1 && show.gallery.systems[0]["finished"] == true);

        show.start(&Map::new()).unwrap();
        show.memory.auto = Some(Auto::around(&show.sim.settings));
        let mut again = show_in(&folder);
        let id = again.gallery.systems[0]["id"].as_u64().unwrap();
        ask(&mut again, Request::OpenKept { id });
        again.play(0.0);
        assert!(again.sim.time == 300_000.0 && again.sim.settings.seed == 5.0 && again.sim.count() == 30);
        assert!(again.memory.auto.is_none() && again.memory.playing && again.memory.speed == CALM);
        assert_eq!(again.gallery.systems.len(), 1, "it is there already");
        ask(&mut again, Request::Keep);
        ask(&mut again, Request::DeleteKept { id });
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(again.gallery.systems.len() == 1 && again.gallery.systems[0]["finished"] == false, "only the one kept by hand is left");
    }

    #[test]
    fn a_picture_says_which_year_it_shows() {
        let folder = std::env::temp_dir().join(format!("solar-engine-shown-{}", std::process::id()));
        let mut show = show_in(&folder);
        show.owed = 0.4 * show.sim.step_length(); // less than a step, so the bodies are only drawn a little farther
        show.make_picture();
        std::fs::remove_dir_all(&folder).unwrap();
        let picture = show.screen.picture.lock().unwrap().clone();
        let length = u32::from_le_bytes(picture.frame[..4].try_into().unwrap()) as usize;
        let header: Value = serde_json::from_slice(&picture.frame[4..4 + length]).unwrap();
        assert!(header["t"] == show.sim.time && header["shown"] == show.sim.time + show.owed);
    }

    #[test]
    fn pausing_brings_the_diagnostics_up_to_date() {
        let folder = std::env::temp_dir().join(format!("solar-engine-pause-{}", std::process::id()));
        let mut show = show_in(&folder);
        show.make_picture();
        show.sim.mergers += 1;
        show.answer(Message { viewer: 0, request: Request::Play { value: false }, answer: channel().0 });
        show.make_picture();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(show.diagnostics["mergers"], show.sim.mergers);
    }

    #[test]
    fn the_books_are_checked_on_the_side() {
        let folder = std::env::temp_dir().join(format!("solar-engine-check-{}", std::process::id()));
        let mut show = show_in(&folder);
        let check = |show: &mut Show| {
            let end = Instant::now() + Duration::from_secs(20);
            while !show.check.update(&show.sim) {
                assert!(Instant::now() < end, "no answer");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        check(&mut show);
        assert_eq!(show.check.found, Some(show.sim.unexplained()), "the copy has all it takes");
        show.sim.step();
        show.answer(Message { viewer: 0, request: Request::Play { value: false }, answer: channel().0 });
        check(&mut show); // for a pause it does not wait
        assert_eq!(show.check.found, Some(show.sim.unexplained()));
        let sim = Sim::new(show.sim.settings.clone(), None);
        show.replace(sim);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(show.check.found.is_none(), "another run has not been checked yet");
    }

    #[test]
    fn a_damaged_save_is_set_aside_and_not_overwritten() {
        let folder = std::env::temp_dir().join(format!("solar-engine-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("run.json"), "{ half a fi").unwrap();
        let show = show_in(&folder);
        let kept = std::fs::read_to_string(folder.join("run-not-loaded.json")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(kept == "{ half a fi" && show.error.is_some() && show.sim.time == 0.0);
    }
}
