//! The gallery: systems that were kept, to look at again later. A system goes in by itself once it has settled (`finish` in show.rs), or when
//! someone asks for it. Each has a file of its own with two lines of JSON: what the page shows in its list, and the saved run (save.rs).
//! That way the list can be made by reading only the first line of every file, which is short. The runs can be millions of letters long.
use crate::picture::Look;
use crate::save::write_safely;
use crate::sim::Sim;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Gallery {
    folder: PathBuf,
    pub systems: Vec<Value>,  // the first lines, oldest first
    pub message: Arc<String>, // all of them, as they are sent to the page
}

impl Gallery {
    /// Reads what is there. The folder is only made when the first system goes in.
    pub fn open(folder: PathBuf) -> Gallery {
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let systems = files.filter_map(|file| first_line(&file.path())).collect();
        let mut gallery = Gallery { folder, systems, message: Arc::default() };
        gallery.changed();
        gallery
    }

    /// `finished`: it has settled, and was not kept by hand on the way there.
    pub fn keep(&mut self, sim: &Sim, finished: bool) -> Result<(), String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        // Two in the same thousandth of a second would get the same name.
        let id = self.systems.last().and_then(id_of).map_or(now, |last| now.max(last + 1));
        let mut system = sim.summary();
        system["id"] = json!(id);
        system["finished"] = json!(finished);
        std::fs::create_dir_all(&self.folder)
            .and_then(|_| write_safely(&self.file(id), &format!("{system}\n{}\n", sim.save())))
            .map_err(|e| format!("This system could not be kept in the gallery: {e}"))?;
        self.systems.push(system);
        self.changed();
        Ok(())
    }

    /// The saved run of one of them.
    pub fn run(&self, id: u64) -> Result<String, String> {
        let text = std::fs::read_to_string(self.file(id)).map_err(|e| format!("This system could not be opened: {e}"))?;
        text.lines().nth(1).map(str::to_string).ok_or("Damaged file: the run is missing".to_string())
    }

    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        std::fs::remove_file(self.file(id)).map_err(|e| format!("This system could not be deleted: {e}"))?;
        self.systems.retain(|system| id_of(system) != Some(id));
        self.changed();
        Ok(())
    }

    fn file(&self, id: u64) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }

    fn changed(&mut self) {
        self.systems.sort_by_key(id_of);
        self.message = Arc::new(json!({ "type": "gallery", "systems": self.systems }).to_string());
    }
}

/// The moment it was kept, in milliseconds since 1970. That is also the name of its file.
fn id_of(system: &Value) -> Option<u64> {
    system["id"].as_u64()
}

/// None for files that do not belong here.
fn first_line(file: &Path) -> Option<Value> {
    let mut line = String::new();
    BufReader::new(File::open(file).ok()?).read_line(&mut line).ok()?;
    let system: Value = serde_json::from_str(&line).ok()?;
    let name = file.file_name()?.to_str()?;
    (name == format!("{}.json", id_of(&system)?)).then_some(system)
}

impl Sim {
    /// What the list in the gallery shows of a system. `bodies` holds the planets in the same order as `planets`, in lists like those that
    /// the page has of all bodies (page/js/engine.js), so that it can give them the same colours.
    fn summary(&self) -> Value {
        let (planets, origins, star) = (self.planet_list(), self.history.origins(), self.star_velocity());
        let places: HashMap<u64, usize> = self.id.iter().enumerate().map(|(i, &id)| (id as u64, i)).collect();
        let places: Vec<usize> = planets.iter().map(|planet| places[&planet["id"].as_u64().unwrap()]).collect();
        let s = &self.settings;
        let list = |of: &dyn Fn(usize) -> Value| places.iter().map(|&i| of(i)).collect::<Vec<Value>>();
        let looks: Vec<Look> = places.iter().map(|&i| Look::planet(self.glow(i), self.surface(i, star), self.axis(i))).collect();
        let look = |of: fn(&Look) -> u8| looks.iter().map(of).collect::<Vec<u8>>();
        json!({
            "year": self.time, "starMass": self.star_mass, "iceLine": self.settings.ice_line, "planets": planets,
            "mix": {
                "iron": s.iron, "silicon": s.silicon, "magnesium": s.magnesium, "carbon": s.carbon, "oxygen": s.oxygen,
                "iceFraction": s.ice_fraction,
            },
            "bodies": {
                "id": list(&|i| json!(self.id[i])), "m": list(&|i| json!(self.mass[i])), "gas": list(&|i| json!(self.matter[i].gas)),
                "origin": list(&|i| json!(origins.get(&self.id[i]).copied().unwrap_or(self.orbit(i).size))),
                "glow": look(|l| l.glow), "temperature": look(|l| l.temperature),
                "air": look(|l| l.air), "sea": look(|l| l.sea), "ice": look(|l| l.ice),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::Matter;
    use crate::settings::{EARTH, G, Settings};
    use serde_json::Map;

    #[test]
    fn a_system_comes_out_as_it_went_in() {
        let folder = std::env::temp_dir().join(format!("solar-engine-gallery-{}", std::process::id()));
        let mut sim = Sim::empty(Settings::new(&Map::new()).unwrap(), None);
        for (id, distance) in [(1, 5.0_f64), (2, 1.0)] {
            sim.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], EARTH, Matter::default(), id);
        }
        let mut gallery = Gallery::open(folder.clone());
        for finished in [true, false] {
            gallery.keep(&sim, finished).unwrap();
        }
        std::fs::write(folder.join("notes.txt"), "something else").unwrap();
        let mut again = Gallery::open(folder.clone());
        let ids: Vec<u64> = again.systems.iter().filter_map(id_of).collect();
        let run = again.run(ids[0]).unwrap();
        again.delete(ids[0]).unwrap();
        let gone = again.run(ids[0]).is_err();
        std::fs::remove_dir_all(&folder).unwrap();

        assert!(ids.len() == 2 && ids[0] < ids[1] && gone);
        assert_eq!(gallery.systems[0]["bodies"]["id"], json!([2, 1]), "from the star outwards");
        assert_eq!(run, sim.save());
        assert!(again.systems.len() == 1 && again.systems[0] == gallery.systems[1]);
    }
}
