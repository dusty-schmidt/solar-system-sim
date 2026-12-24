// Helpers for the sorted sweeps that find nearby pairs (encounters, collisions).

// Keeps body indices sorted by a key from one step to the next. Bodies move little per step, so the old order
// is almost right and an insertion sort fixes it in about n operations. Ties are broken by index.
export class SortedOrder {
  order = new Uint32Array(0);
  sort(n, key) {
    let o = this.order;
    const before = (a, b) => key[a] < key[b] || (key[a] === key[b] && a < b);
    if (o.length !== n) { // bodies were added or removed: start again
      o = this.order = new Uint32Array(n);
      for (let i = 0; i < n; i++) o[i] = i;
      return o.sort((a, b) => key[a] - key[b] || a - b);
    }
    let budget = 8 * n; // far from sorted (a restart, a big jump): let the built-in sort do it
    for (let a = 1; a < n; a++) {
      const v = o[a];
      let b = a - 1;
      for (; b >= 0 && before(v, o[b]); b--) o[b + 1] = o[b];
      o[b + 1] = v;
      if ((budget -= a - b) < 0) return o.sort((p, q) => key[p] - key[q] || p - q);
    }
    return o;
  }
}

// Working arrays that are reused between steps and grow when needed. Contents are not kept.
export class Scratch {
  arrays = {};
  size = 0;
  get(name, n) {
    if (n > this.size) { this.size = Math.ceil(n * 1.5); this.arrays = {}; }
    return this.arrays[name] ??= new Float64Array(this.size);
  }
}
