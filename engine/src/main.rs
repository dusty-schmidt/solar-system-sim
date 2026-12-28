//! Starts the engine. Without options it shows the simulation in the browser, at http://127.0.0.1:8765/.
//! `solar-engine measure` runs without a page and prints how long each part of a step takes, and `solar-engine survey` grows many systems and
//! counts their giants.
use solar_engine::card::Card;
use solar_engine::launch::{PORTS, already_runs, listen, open_browser};
use solar_engine::picture::Screen;
use solar_engine::server::{Count, Door, Server};
use solar_engine::settings::Settings;
use solar_engine::show::{Message, Request, Show};
use solar_engine::sim::{Seconds, Sim};
use solar_engine::survey::survey;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::{Arc, mpsc::channel};
use std::time::Instant;

const HELP: &str = "usage: solar-engine [--port=8765] [--data=FOLDER] [--page=FOLDER] [--no-open] [--public-port=NUMBER]
       solar-engine measure [--steps=1000] [--SETTING=VALUE ...]     settings.json lists the settings
       solar-engine survey [--systems=20] [--from=1] [--SETTING=VALUE ...]     draws systems and counts giants
All: --threads=8, --processor (do not use the graphics card), --any-card (also one imitated by software)
--no-open does not open the browser; --page reads the page from a folder instead of the program itself
--public-port opens a second port where people can only watch, to put on the internet (README.md, Show it to friends)";

/// The first steps are slower, because everything is still starting up. They are not timed.
const WARM_UP: usize = 20;

/// Options look like --name=value or --name. Taking one removes it, so what is left at the end is unknown.
struct Options(Vec<String>);

impl Options {
    fn take(&mut self, name: &str) -> Option<String> {
        let wanted = |o: &String| o.strip_prefix("--").is_some_and(|o| o.split('=').next() == Some(name));
        let option = self.0.remove(self.0.iter().position(wanted)?);
        Some(option.split_once('=').map_or(String::new(), |(_, value)| value.to_string()))
    }
    fn number(&mut self, name: &str, default: usize) -> usize {
        self.take(name).map_or(default, |v| v.parse().unwrap_or_else(|_| stop(&format!("--{name} needs a number"))))
    }
}

fn stop(why: &str) -> ! {
    eprintln!("{why}\n\n{HELP}");
    std::process::exit(2)
}

fn main() {
    let mut options = Options(std::env::args().skip(1).collect());
    if options.take("help").is_some() {
        return println!("{HELP}");
    }
    // 8 is best on a computer with 8 fast cores. More slow ones do not help, because the others then wait for them.
    let cores = std::thread::available_parallelism().map_or(1, |c| c.get());
    let threads = options.number("threads", cores.min(8));
    rayon::ThreadPoolBuilder::new().num_threads(threads).build_global().unwrap();
    let any = options.take("any-card").is_some();
    let card = if options.take("processor").is_some() { None } else { Card::find(any) };
    match options.0.first().map(String::as_str) {
        Some("measure") => measure(options, card),
        Some("survey") => count_giants(options),
        _ => show(options, card),
    }
}

fn show(mut options: Options, card: Option<Card>) {
    let ports = options.take("port").map_or(PORTS, |p| p.parse().map_or_else(|_| stop("--port needs a number up to 65535"), |p| p..=p));
    let open = options.take("no-open").is_none();
    let home = std::env::var("HOME").or(std::env::var("USERPROFILE")).unwrap_or(".".to_string());
    let data = options.take("data").map_or(PathBuf::from(home).join(".local/share/solar-system-sim"), PathBuf::from);
    let page = options.take("page").map(PathBuf::from);
    let public = options.take("public-port").map(|p| p.parse().unwrap_or_else(|_| stop("--public-port needs a number up to 65535")));
    if let Some(unknown) = options.0.first() {
        stop(&format!("Unknown option: {unknown}"));
    }
    if let Some(port) = ports.clone().find(|p| already_runs(*p)) {
        println!("It is already running: http://127.0.0.1:{port}/");
        if open {
            open_browser(&format!("http://127.0.0.1:{port}/"));
        }
        return;
    }
    std::fs::create_dir_all(&data).unwrap_or_else(|e| stop(&format!("Cannot use {}: {e}", data.display())));
    let open_port =
        |ports: RangeInclusive<u16>| listen(ports.clone()).unwrap_or_else(|e| stop(&format!("Cannot use port {}: {e}", ports.start())));
    let listener = open_port(ports);
    let public = public.map(|port| open_port(port..=port));
    let url = format!("http://{}/", listener.local_addr().unwrap());

    let screen = Arc::new(Screen::default());
    let (show, inbox) = channel();
    let stop_show = show.clone();
    ctrlc::set_handler(move || {
        let _ = stop_show.send(Message { viewer: 0, request: Request::Stop, answer: channel().0 });
    })
    .expect("cannot listen for Ctrl+C");
    match &card {
        Some(card) => println!("Graphics card: {}", card.name),
        None => println!("No graphics card: gravity runs on the processor"),
    }
    println!("The simulator is at {url}");
    println!("Keep this window open while it runs. Ctrl+C saves the run and stops.");
    let mut doors = vec![(Door::Home, listener)];
    if let Some(listener) = public {
        println!("To watch only: http://{}/", listener.local_addr().unwrap());
        doors.push((Door::Public, listener));
    }
    for (door, listener) in doors {
        let (connections, viewers) = (Count::default(), Count::default());
        let server = Server { door, connections, viewers, page: page.clone(), screen: screen.clone(), show: show.clone() };
        std::thread::spawn(move || server.run(listener));
    }
    if open {
        open_browser(&url);
    }
    Show::new(data, card, inbox, screen).run();
}

fn count_giants(mut options: Options) {
    let (first, systems) = (options.number("from", 1), options.number("systems", 20));
    survey(&given_settings(&options), first, systems).unwrap_or_else(|e| stop(&e));
}

/// What is left after the command and its own options: --SETTING=VALUE.
fn given_settings(options: &Options) -> serde_json::Map<String, serde_json::Value> {
    let mut given = serde_json::Map::new();
    for option in &options.0[1..] {
        let Some((name, value)) = option.strip_prefix("--").and_then(|o| o.split_once('=')) else {
            stop(&format!("Unknown option: {option}"))
        };
        given.insert(name.to_string(), serde_json::from_str(value).unwrap_or_else(|_| stop(&format!("Bad value: {option}"))));
    }
    given
}

fn measure(mut options: Options, card: Option<Card>) {
    let steps = options.number("steps", 1000).max(1);
    let settings = Settings::new(&given_settings(&options)).unwrap_or_else(|e| stop(&e));
    let gravity_on = card.as_ref().map_or("the processor".to_string(), |c| c.name.clone());
    let mut sim = Sim::new(settings, card);
    let start = sim.count();
    for _ in 0..WARM_UP {
        sim.step();
    }
    sim.seconds = Seconds::default();
    solar_engine::probe::SPENT.lock().unwrap().clear();
    let clock = Instant::now();
    for _ in 0..steps {
        sim.step();
    }
    let per_step = |seconds: f64| 1000.0 * seconds / steps as f64;
    let total = per_step(clock.elapsed().as_secs_f64());
    let (energy, spin) = sim.unexplained();
    let s = &sim.seconds;
    println!("{start} bodies, {} threads, gravity on {gravity_on}", rayon::current_num_threads());
    println!("  {total:.3} ms per step, {:.2} simulated years per second", sim.step_length() * 1000.0 / total);
    print!("  gravity {:.3}, close passes {:.3}, ", per_step(s.gravity), per_step(s.close_passes));
    print!("collisions {:.3}, orbits {:.3}, ", per_step(s.collisions), per_step(s.orbits));
    println!("gas {:.3}", per_step(s.gas));
    for (name, seconds) in solar_engine::probe::SPENT.lock().unwrap().iter() {
        println!("    {name}: {:.3}", per_step(*seconds));
    }
    println!("  year {:.2}: {} bodies left", sim.time, sim.count());
    println!(
        "  {} mergers, {} bounces, {} broken, {} fell into the star, {} flung out",
        sim.mergers,
        sim.bounces,
        sim.history.breaks.len(),
        sim.fallen,
        sim.history.flung.len()
    );
    println!("  lost energy {energy:.2e} and spin {spin:.2e}");
}
