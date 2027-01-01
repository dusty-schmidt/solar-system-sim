// The clock of the page counts orbits, not years. One orbit is the time in which a body at 1 AU from the star goes round it once.
// Growth is sped up, usually about 1,000 times, but orbits are not. So "year 900" would be right for the orbits, and far too early for the
// planets that are already there. A count of orbits is right for both: that often have they really gone round. The engine keeps years.
const perYear = starMass => Math.sqrt(starMass); // Kepler's third law, for a star of 1 solar mass and a distance of 1 AU: one round a year

export const toOrbits = (years, starMass) => years * perYear(starMass);
export const toYears = (orbits, starMass) => orbits / perYear(starMass);
export const orbitNumber = (years, starMass) => Math.floor(toOrbits(years, starMass)).toLocaleString('en'); // '12,345'
