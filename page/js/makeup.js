// What a system is made of, in a few words. Every new one draws its own mix (engine/src/draw.rs), and the settings say which.
import { num } from './settings.js';

const ELEMENTS = ['iron', 'silicon', 'magnesium', 'carbon', 'oxygen']; // settings, and 1 = usual
// Below the first number and above the second lies about one in six of the systems that are drawn. Only those get a word.
const WORDS = [
  [cfg => (cfg.iron + cfg.silicon + cfg.magnesium) / 3, 0.59, 1.57, 'poor in metal and rock', 'rich in metal and rock'],
  [cfg => cfg.iron / cfg.silicon, 0.86, 1.15, 'small metal cores', 'large metal cores'],
  [cfg => cfg.iceFraction, 0.29, 0.5, 'little ice', 'much ice'],
];

export const makeup = cfg => WORDS.map(([of, low, high, less, more]) => of(cfg) < low ? less : of(cfg) > high ? more : '').filter(Boolean).join(', ');
export const elementLines = cfg => [
  ...ELEMENTS.map(name => [name, num(cfg[name])]),
  ['ice far out', `${Math.round(100 * cfg.iceFraction)}%`],
  ...(makeup(cfg) ? [['in words', makeup(cfg)]] : []),
];
