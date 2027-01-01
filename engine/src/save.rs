//! Saving a run to a file and going on with it later. The file is JSON. Version 9, which the browser version wrote too, can still be loaded.
use crate::air::Air;
use crate::card::Card;
use crate::climate::Climate;
use crate::gas::Gas;
use crate::history::History;
use crate::impact_moons::ImpactMoon;
use crate::late::Late;
use crate::materials::Matter;
use crate::settings::Settings;
use crate::sim::{Books, Sim};
use crate::vectors::Vector;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

const VERSION: u32 = 10;
/// Until then there were light particles without gravity of their own, next to the bodies.
const TWO_KINDS: u32 = 9;

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    cfg: Map<String, Value>,
    t: f64,
    steps: usize,
    #[serde(default)]
    late: Option<Late>, // runs from before version 1.21 begin the late stage when they next look for it
    #[serde(default)]
    early: bool, // runs from before version 1.31 keep their steps
    #[serde(default, rename = "shortSteps")]
    short_steps: usize, // near the star, since version 1.30
    #[serde(rename = "M")]
    star_mass: f64,
    m0: f64,
    mergers: usize,
    accreted: usize,
    lost: BTreeMap<String, [f64; 4]>, // energy and spin explained, by cause
    initial: [f64; 4],
    events: Vec<Event>,
    state: State,
    id: Vec<u32>,
    #[serde(flatten)]
    bodies: Lists,
}
#[derive(Serialize, Deserialize)]
struct Event {
    t: f64,
    text: String,
}
#[derive(Serialize, Deserialize)]
struct State {
    collisions: Collisions,
    gas: Gas,
    history: History,
}
#[derive(Serialize, Deserialize)]
struct Collisions {
    #[serde(rename = "hitRuns")]
    bounces: usize,
}
/// One list per number, with an entry for every body.
#[derive(Default, Serialize, Deserialize)]
struct Lists {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    vx: Vec<f64>,
    vy: Vec<f64>,
    vz: Vec<f64>,
    m: Vec<f64>,
    ice: Vec<f64>,
    #[serde(default)]
    gas: Vec<f64>,
    #[serde(default, rename = "gasCarbon")]
    gas_carbon: Vec<f64>,
    #[serde(default, rename = "gasOxygen")]
    gas_oxygen: Vec<f64>,
    metal: Vec<f64>,
    sulfide: Vec<f64>,
    oxides: Vec<f64>,
    organics: Vec<f64>,
    co2: Vec<f64>,
    co: Vec<f64>,
    #[serde(default)]
    heat: Vec<f64>,
    #[serde(default)]
    rain: Vec<f64>,
    #[serde(default)]
    air: Vec<Air>,
    #[serde(default)]
    spin: Vec<Option<Vector>>,
    #[serde(default, rename = "impactMoon")]
    impact_moon: Vec<Option<ImpactMoon>>,
    #[serde(default)]
    climate: Vec<Option<Climate>>,
    #[serde(default)]
    inner: Vec<bool>,
}

impl Lists {
    fn new(position: &[Vector], velocity: &[Vector], mass: &[f64], matter: &[Matter], heat: &[f64]) -> Lists {
        let axis = |list: &[Vector], k: usize| list.iter().map(|v| v[k]).collect();
        let part = |of: fn(&Matter) -> f64| matter.iter().map(of).collect();
        Lists {
            x: axis(position, 0),
            y: axis(position, 1),
            z: axis(position, 2),
            vx: axis(velocity, 0),
            vy: axis(velocity, 1),
            vz: axis(velocity, 2),
            m: mass.to_vec(),
            ice: part(|m| m.ice),
            gas: part(|m| m.gas),
            gas_carbon: part(|m| m.gas_carbon),
            gas_oxygen: part(|m| m.gas_oxygen),
            metal: part(|m| m.metal),
            sulfide: part(|m| m.sulfide),
            oxides: part(|m| m.oxides),
            organics: part(|m| m.organics),
            co2: part(|m| m.co2),
            co: part(|m| m.co),
            heat: heat.to_vec(),
            rain: Vec::new(),
            air: Vec::new(),
            spin: Vec::new(),
            impact_moon: Vec::new(),
            climate: Vec::new(),
            inner: Vec::new(),
        }
    }

    fn complete(&mut self) -> bool {
        let n = self.m.len();
        self.gas.resize(n, 0.0); // older files leave it out
        self.gas_carbon.resize(n, 0.0); // before version 1.38 all gas counted as hydrogen and helium
        self.gas_oxygen.resize(n, 0.0);
        self.heat.resize(n, 0.0); // before version 1.20 it was not followed, so such a run goes on cold
        let all = [&self.x, &self.y, &self.z, &self.vx, &self.vy, &self.vz, &self.ice, &self.metal, &self.sulfide, &self.oxides];
        all.iter().chain(&[&self.organics, &self.co2, &self.co]).all(|list| list.len() == n)
    }

    fn entry(&self, i: usize) -> (Vector, Vector, f64, Matter) {
        let matter = Matter {
            ice: self.ice[i],
            gas: self.gas[i],
            gas_carbon: self.gas_carbon[i],
            gas_oxygen: self.gas_oxygen[i],
            metal: self.metal[i],
            sulfide: self.sulfide[i],
            oxides: self.oxides[i],
            organics: self.organics[i],
            co2: self.co2[i],
            co: self.co[i],
        };
        ([self.x[i], self.y[i], self.z[i]], [self.vx[i], self.vy[i], self.vz[i]], self.m[i], matter)
    }
}

/// Settings of the browser version that are gone, with the only value that the engine can continue with.
fn drop_old_settings(cfg: &mut Map<String, Value>) -> Result<(), String> {
    for (name, needed) in
        [("solver", Value::from("direct")), ("collisionModel", Value::from("outcomes")), ("encounterMass", Value::from(0))]
    {
        if let Some(value) = cfg.remove(name)
            && value != needed
        {
            return Err(format!("This run was made with old rules ({name}: {value}), which this version cannot continue"));
        }
    }
    Ok(())
}

/// Before version 1.16 the news compared masses with the Earth, which means nothing in another system.
fn without_earths(text: String) -> String {
    match text.split_once(", now ") {
        Some((event, mass)) if mass.ends_with("Earth masses") => event.to_string(),
        _ => text,
    }
}

/// Turns the light particles of an old file into bodies. True if there were any.
fn particles_to_bodies(save: &mut Value) -> Option<bool> {
    for name in ["particles", "particleShare", "clumping", "particleIn", "particleOut"] {
        save["cfg"].as_object_mut()?.remove(name);
    }
    let history = &save["state"]["history"];
    let merged = history["merges"].as_array()?.iter().filter_map(|merger| merger[2].as_u64());
    let known = save["id"].as_array()?.iter().filter_map(Value::as_u64);
    let born = history["born"].as_object()?.keys().filter_map(|id| id.parse().ok());
    let mut id = merged.chain(known).chain(born).max().unwrap_or(0);

    // A body made of particles had four numbers: where and with what mass it formed, how many went in, and where those came from.
    for birth in save["state"]["history"]["born"].as_object_mut()?.values_mut() {
        if birth.as_array()?.len() == 4 {
            *birth = json!([birth[3], birth[1]]);
        }
    }
    let particles = save.as_object_mut()?.remove("particles")?;
    let masses = particles["m"].as_array()?;
    let with_mass: Vec<usize> = (0..masses.len()).filter(|&i| masses[i].as_f64() > Some(0.0)).collect();
    for (name, list) in particles.as_object()? {
        if let Some(bodies) = save.get_mut(name).and_then(Value::as_array_mut) {
            bodies.extend(with_mass.iter().map(|&i| list[i].clone()));
        }
    }
    for &i in &with_mass {
        id += 1;
        save["id"].as_array_mut()?.push(json!(id));
        save["state"]["history"]["born"][id.to_string()] = json!([particles["born"][i], masses[i]]);
    }
    Some(!with_mass.is_empty())
}

/// Writes a new file first and then lets it take the place of the old one. If the power fails halfway, the old one is still there.
/// The computer may keep what is written in its memory for a while, so wait until it really is on the disk before the old one goes.
pub fn write_safely(file: &Path, text: &str) -> std::io::Result<()> {
    let new = file.with_extension("new");
    let mut writer = File::create(&new)?;
    writer.write_all(text.as_bytes())?;
    writer.sync_all()?;
    std::fs::rename(&new, file)
}

impl Sim {
    pub fn save(&self) -> String {
        let Value::Object(cfg) = serde_json::to_value(&self.settings).unwrap() else { unreachable!() };
        serde_json::to_string(&Save {
            version: VERSION,
            cfg,
            t: self.time,
            steps: self.steps,
            early: self.early,
            late: self.late,
            short_steps: self.short_steps,
            star_mass: self.star_mass,
            m0: self.average_mass,
            mergers: self.mergers,
            accreted: self.fallen,
            lost: BTreeMap::from([("explained".to_string(), self.books.explained)]),
            initial: self.books.start,
            events: self.events.iter().map(|(t, text)| Event { t: *t, text: text.clone() }).collect(),
            state: State { collisions: Collisions { bounces: self.bounces }, gas: self.gas.clone(), history: self.history.clone() },
            id: self.id.clone(),
            bodies: Lists {
                rain: self.rain.clone(),
                air: self.air.clone(),
                spin: self.spin.clone(),
                impact_moon: self.impact_moon.clone(),
                climate: self.climate.clone(),
                inner: self.inner.clone(),
                ..Lists::new(&self.position, &self.velocity, &self.mass, &self.matter, &self.heat)
            },
        })
        .unwrap()
    }

    pub fn load(text: &str, card: Option<Card>) -> Result<Sim, String> {
        let mut file: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let version = file["version"].as_u64();
        let had_particles =
            version == Some(TWO_KINDS as u64) && particles_to_bodies(&mut file).ok_or("Damaged file: something is missing")?;
        if ![Some(TWO_KINDS as u64), Some(VERSION as u64)].contains(&version) {
            return Err("This file is not a saved run, or it is from another version".to_string());
        }
        // Before version 1.6 giants were as wide as the rest. Such a run goes on that way.
        if file["cfg"]["giantWidth"].is_null() {
            file["cfg"]["giantWidth"] = file["cfg"]["radiusInflation"].clone();
        }
        // And before version 1.9 bodies did not break.
        if file["cfg"]["pieces"].is_null() {
            file["cfg"]["pieces"] = json!(0);
        }
        // And before version 1.11 the gas had no pull.
        if file["cfg"]["gasPull"].is_null() {
            file["cfg"]["gasPull"] = json!(0);
        }
        // And before version 1.30 the gas always began here.
        if file["cfg"]["gasStart"].is_null() {
            file["cfg"]["gasStart"] = json!(0.5);
        }
        // And before version 1.13 the disk was less packed towards the star, unless the file says how much.
        if file["cfg"]["diskSlope"].is_null() {
            file["cfg"]["diskSlope"] = json!(1);
        }
        // And before version 1.15 every pull was worked out in every step.
        if file["cfg"]["lightPullsEvery"].is_null() {
            file["cfg"]["lightPullsEvery"] = json!(1);
        }
        let mut save: Save = serde_json::from_value(file).map_err(|e| format!("Damaged file: {e}"))?;
        let n = save.bodies.m.len();
        if !save.bodies.complete() || save.id.len() != n {
            return Err("Damaged file: some lists are too short".to_string());
        }
        drop_old_settings(&mut save.cfg)?;
        let mut sim = Sim::empty(Settings::new(&save.cfg)?, card);
        for i in 0..n {
            let (position, velocity, mass, matter) = save.bodies.entry(i);
            sim.add_body(position, velocity, mass, matter, save.id[i]);
        }
        sim.heat = save.bodies.heat;
        if save.bodies.rain.len() == n {
            sim.rain = save.bodies.rain; // not followed before version 1.28
        }
        // Not followed before version 1.34, and nobody can tell now how those bodies turn.
        sim.spin = if save.bodies.spin.len() == n { save.bodies.spin } else { vec![None; n] };
        if save.bodies.impact_moon.len() == n {
            sim.impact_moon = save.bodies.impact_moon; // there were none before version 1.35
        }
        if save.bodies.air.len() == n && save.bodies.climate.len() == n {
            sim.air = save.bodies.air;
            sim.climate = save.bodies.climate;
        } else {
            // Before version 1.25 it was not followed. Let all of it be out, and the star take what a planet cannot hold.
            sim.air.iter_mut().for_each(|air| *air = Air { inside: 0.0, out: air.inside });
        }
        sim.star_mass = save.star_mass;
        sim.average_mass = save.m0;
        sim.time = save.t;
        sim.steps = save.steps;
        sim.early = save.early;
        sim.late = save.late;
        if save.bodies.inner.len() == n {
            (sim.inner, sim.short_steps) = (save.bodies.inner, save.short_steps.max(1));
        } else {
            sim.start_inner(); // before version 1.30 all bodies took the same steps
        }
        sim.mergers = save.mergers;
        sim.bounces = save.state.collisions.bounces;
        sim.fallen = save.accreted;
        sim.gas = save.state.gas;
        sim.history = save.state.history;
        sim.work_out_climates(); // those that the file does not have
        sim.events = save.events.into_iter().map(|e| (e.t, without_earths(e.text))).collect();
        sim.books.start = save.initial;
        for change in save.lost.values() {
            sim.books.explain([0.0; 4], *change);
        }
        if had_particles {
            // They pull now, and the books did not count them. Start new books.
            sim.books = Books { start: sim.energy_and_spin(), ..Books::default() };
        }
        sim.find_pulls();
        Ok(sim)
    }
}
