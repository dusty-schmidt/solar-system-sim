//! Saving a run to a file and going on with it later. The file is JSON, the same as the browser version wrote (its version 9),
//! so runs from there can be continued.
use crate::card::Card;
use crate::gas::Gas;
use crate::history::History;
use crate::materials::Matter;
use crate::settings::Settings;
use crate::sim::Sim;
use crate::vectors::Vector;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const VERSION: u32 = 9;

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    cfg: Map<String, Value>,
    t: f64,
    steps: usize,
    #[serde(rename = "M")]
    star_mass: f64,
    m0: f64,
    mergers: usize,
    accreted: usize,
    lost: BTreeMap<String, [f64; 4]>, // energy and spin explained, by cause
    initial: [f64; 4],
    events: Vec<Event>,
    state: State,
    particles: ParticleLists,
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
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParticleLists {
    hit_body: f64,
    hit_star: f64,
    promoted: f64,
    bodies: usize,
    count: Vec<f64>,
    born: Vec<f64>,
    #[serde(flatten)]
    lists: Lists,
}

/// One list per number, with an entry for every body or particle.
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
    metal: Vec<f64>,
    sulfide: Vec<f64>,
    oxides: Vec<f64>,
    organics: Vec<f64>,
    co2: Vec<f64>,
    co: Vec<f64>,
}

impl Lists {
    fn new(position: &[Vector], velocity: &[Vector], mass: &[f64], matter: &[Matter]) -> Lists {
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
            metal: part(|m| m.metal),
            sulfide: part(|m| m.sulfide),
            oxides: part(|m| m.oxides),
            organics: part(|m| m.organics),
            co2: part(|m| m.co2),
            co: part(|m| m.co),
        }
    }

    fn complete(&mut self) -> bool {
        let n = self.m.len();
        self.gas.resize(n, 0.0); // light particles never have any, and older files leave it out
        let all = [&self.x, &self.y, &self.z, &self.vx, &self.vy, &self.vz, &self.ice, &self.metal, &self.sulfide, &self.oxides];
        all.iter().chain(&[&self.organics, &self.co2, &self.co]).all(|list| list.len() == n)
    }

    fn entry(&self, i: usize) -> (Vector, Vector, f64, Matter) {
        let matter = Matter {
            ice: self.ice[i],
            gas: self.gas[i],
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

/// Settings of the browser version that the engine does not have, with the only value it can continue with.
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

impl Sim {
    pub fn save(&self) -> String {
        let p = &self.particles;
        let Value::Object(cfg) = serde_json::to_value(&self.settings).unwrap() else { unreachable!() };
        serde_json::to_string(&Save {
            version: VERSION,
            cfg,
            t: self.time,
            steps: self.steps,
            star_mass: self.star_mass,
            m0: self.average_mass,
            mergers: self.mergers,
            accreted: self.fallen,
            lost: BTreeMap::from([("explained".to_string(), self.books.explained)]),
            initial: self.books.start,
            events: self.events.iter().map(|(t, text)| Event { t: *t, text: text.clone() }).collect(),
            state: State { collisions: Collisions { bounces: self.bounces }, gas: self.gas.clone(), history: self.history.clone() },
            particles: ParticleLists {
                hit_body: p.hit_body,
                hit_star: p.hit_star,
                promoted: p.promoted,
                bodies: p.new_bodies,
                count: p.pieces.clone(),
                born: p.born.clone(),
                lists: Lists::new(&p.position, &p.velocity, &p.mass, &p.matter),
            },
            id: self.id.clone(),
            bodies: Lists::new(&self.position, &self.velocity, &self.mass, &self.matter),
        })
        .unwrap()
    }

    pub fn load(text: &str, card: Option<Card>) -> Result<Sim, String> {
        let version = serde_json::from_str::<Value>(text).map_err(|e| e.to_string())?["version"].as_u64();
        if version != Some(VERSION as u64) {
            return Err("This file is not a saved run, or it is from another version".to_string());
        }
        let mut save: Save = serde_json::from_str(text).map_err(|e| format!("Damaged file: {e}"))?;
        let (n, p) = (save.bodies.m.len(), &mut save.particles);
        if !save.bodies.complete()
            || save.id.len() != n
            || !p.lists.complete()
            || p.count.len() != p.lists.m.len()
            || p.born.len() != p.count.len()
        {
            return Err("Damaged file: some lists are too short".to_string());
        }
        drop_old_settings(&mut save.cfg)?;
        let mut sim = Sim::empty(Settings::new(&save.cfg)?, card);
        for i in 0..n {
            let (position, velocity, mass, matter) = save.bodies.entry(i);
            sim.add_body(position, velocity, mass, matter, save.id[i]);
        }
        let p = save.particles;
        for i in 0..p.count.len() {
            let (position, velocity, mass, matter) = p.lists.entry(i);
            sim.particles.add(position, velocity, mass, matter, p.count[i], p.born[i]);
        }
        sim.particles.hit_body = p.hit_body;
        sim.particles.hit_star = p.hit_star;
        sim.particles.promoted = p.promoted;
        sim.particles.new_bodies = p.bodies;
        sim.star_mass = save.star_mass;
        sim.average_mass = save.m0;
        sim.time = save.t;
        sim.steps = save.steps;
        sim.mergers = save.mergers;
        sim.bounces = save.state.collisions.bounces;
        sim.fallen = save.accreted;
        sim.gas = save.state.gas;
        sim.history = save.state.history;
        sim.events = save.events.into_iter().map(|e| (e.t, e.text)).collect();
        sim.books.start = save.initial;
        for change in save.lost.values() {
            sim.books.explain([0.0; 4], *change);
        }
        sim.find_pulls();
        Ok(sim)
    }
}
