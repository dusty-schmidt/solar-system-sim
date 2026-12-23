// What bodies are made of. Bookkeeping only: nothing here feeds back into the motion.
// Amounts are moles per mole of solar silicon. Rock-forming elements: protosolar abundances of Lodders 2003
// (ApJ 591, 1220). Carbon grains and ices: Oberg et al. 2011 (ApJL 743, L16), Table 1. Gas: H and He mass
// fractions of Lodders 2003. solidBelow is the temperature (K) below which a material is solid: Lodders 2003 for
// sulfide (10^-4 bar), Oberg 2011 for the rest (thinner gas). Combining the two is OUR ASSUMPTION.
export const ATOMS = { H: 1.008, He: 4.0026, C: 12.011, O: 15.999, Mg: 24.305, Al: 26.982, Si: 28.085, S: 32.06, Ca: 40.078, Fe: 55.845, Ni: 58.693 };
export const MATERIALS = [
  { key: 'metal', group: 'metal', label: 'Iron-nickel metal', atoms: { Fe: 0.3931, Ni: 0.0478 }, solidBelow: Infinity },
  { key: 'sulfide', group: 'metal', label: 'Iron sulfide', atoms: { Fe: 0.4449, S: 0.4449 }, solidBelow: 704 },
  { key: 'silicate', group: 'rock', label: 'Silicate rock', atoms: { Mg: 1.02, Si: 1, O: 3.02 }, solidBelow: Infinity },
  { key: 'oxides', group: 'rock', label: 'Calcium-aluminium oxides', atoms: { Ca: 0.0629, Al: 0.0841, O: 0.1891 }, solidBelow: Infinity },
  { key: 'organics', group: 'carbon', label: 'Carbon compounds', atoms: { C: 1.459 }, solidBelow: 500 },
  { key: 'water', group: 'ice', label: 'Water ice', atoms: { H: 4.376, O: 2.188 }, solidBelow: Infinity },
  { key: 'co2', group: 'ice', label: 'Carbon dioxide ice', atoms: { C: 0.729, O: 1.458 }, solidBelow: 47 },
  { key: 'co', group: 'ice', label: 'Carbon monoxide ice', atoms: { C: 3.647, O: 3.647 }, solidBelow: 20 },
  { key: 'gas', group: 'gas', label: 'Hydrogen and helium', atoms: { H: 0.7217 / ATOMS.H, He: 0.2783 / ATOMS.He } },
];
for (const m of MATERIALS) m.mass = Object.entries(m.atoms).reduce((a, [e, n]) => a + n * ATOMS[e], 0);
// Stored per body. Silicate and water are what is left of the rock and the ice, so the parts always add up.
export const TRACKED = ['metal', 'sulfide', 'oxides', 'organics', 'co2', 'co'];
const ROCK = MATERIALS.filter(m => ['metal', 'rock', 'carbon'].includes(m.group)), ICE = MATERIALS.filter(m => m.group === 'ice');

// Hayashi 1981: T = 280 K L^(1/4) (r/AU)^(-1/2), which is 170 K at the 2.7 AU snow line. Written relative to
// the snow line, so it follows the star. Water ice starts at iceLine by definition.
export const diskTemperature = (r, iceLine) => 170 * Math.sqrt(iceLine / r);

// Splits rock and ice (each keeps its total) into the materials that are solid at temperature T.
export function splitSolids(rock, ice, T) {
  const out = {};
  for (const [total, list] of [[rock, ROCK], [ice, ICE]]) {
    const solid = list.filter(m => T < m.solidBelow), sum = solid.reduce((a, m) => a + m.mass, 0);
    for (const m of list) if (TRACKED.includes(m.key)) out[m.key] = solid.includes(m) ? total * m.mass / sum : 0;
  }
  return out;
}
// Mass of every material in body i, in solar masses.
export function materialsOf(s, i) {
  const o = Object.fromEntries(TRACKED.map(k => [k, s[k][i]]));
  o.gas = s.gas[i];
  o.water = Math.max(0, s.ice[i] - o.co2 - o.co);
  o.silicate = Math.max(0, s.m[i] - s.gas[i] - s.ice[i] - o.metal - o.sulfide - o.oxides - o.organics);
  return o;
}
export function elementsOf(materials) {
  const out = {};
  for (const m of MATERIALS) for (const [e, n] of Object.entries(m.atoms)) out[e] = (out[e] ?? 0) + materials[m.key] * n * ATOMS[e] / m.mass;
  return out;
}
