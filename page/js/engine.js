// The connection to the engine, which does all the calculating. It sends pictures about 20 times a second, or up to 5 to other devices; engine/src/picture.rs packs them.
const RETRY = 1000; // milliseconds

// How hot a body is, what its surface is like and which way its axis leans, a byte for each, in the order in which they come (`Look` in engine/src/picture.rs).
const LOOKS = ['glow', 'temperature', 'air', 'sea', 'ice', 'axisRight', 'axisUp'];
const looks = list => Object.fromEntries(LOOKS.map(name => [name, list()]));

export class Engine {
  // on: functions to call with what comes in: hello, presets, gallery, frame, detail, export, error, and lost when the connection breaks.
  constructor(on) { this.on = on; this.connect(); }
  connect() {
    this.bodies = { id: new Uint32Array(), m: new Float32Array(), gas: new Float32Array(), origin: new Float32Array(), ...looks(() => new Uint8Array()) }; // the engine tells everything again
    this.socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/live`);
    this.socket.binaryType = 'arraybuffer';
    this.socket.onmessage = ({ data }) => {
      if (typeof data === 'string') { const message = JSON.parse(data); this.on[message.type](message); }
      else this.unpack(data);
    };
    this.socket.onclose = () => { this.on.lost(); setTimeout(() => this.connect(), RETRY); };
  }
  send(request) { if (this.socket.readyState === WebSocket.OPEN) this.socket.send(JSON.stringify(request)); }

  // A picture is a JSON text and then lists of 32-bit numbers. Masses, gas, origins and looks come separately, and only those that have changed.
  unpack(data) {
    const length = new DataView(data).getUint32(0, true), header = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 4, length)));
    let at = 4 + length;
    const take = (count, List = Float32Array) => { const list = new List(data, at, count); at += list.byteLength; return list; };
    if (header.type === 'bodies') {
      const { n, gone, changed } = header, left = take(gone, Uint32Array), places = take(changed, Uint32Array);
      this.bodies = update(this.bodies, n, left, places, { id: take(changed, Uint32Array), m: take(changed), gas: take(changed), origin: take(changed), ...looks(() => take(changed, Uint8Array)) });
    } else {
      const pos = take(2 * header.n), withAmounts = disk => ({ ...disk, amounts: take(disk.rings) }), { planets, ...star } = header.gasAt;
      this.on.frame({ ...header, ...this.bodies, pos, gasAt: { star: withAmounts(star), planets: planets.map(withAmounts) } });
      this.send({ type: 'arrived' }); // the engine waits for this, so that on a slow connection no old pictures pile up
    }
  }
}

// The lists without the bodies in the places `gone`, and with the changes. The rest keep their order, and new ones come last, as in the engine.
// Always makes new lists: the earlier ones belong to pictures that may still be on screen.
function update(old, n, gone, places, changes) {
  return Object.fromEntries(Object.entries(changes).map(([name, values]) => {
    const before = old[name], list = new values.constructor(n);
    let from = 0, to = 0;
    for (const end of [...gone, before.length]) { // copy the stretches in between
      list.set(before.subarray(from, end), to);
      to += end - from; from = end + 1;
    }
    places.forEach((place, k) => { list[place] = values[k]; });
    return [name, list];
  }));
}

// For every body in the later list, where it is in the earlier one, or -1 if it is new. Null if nothing has changed.
// Bodies keep their order and new ones come last, so one walk through both lists is enough.
export function matching(before, after) {
  if (before === after) return null;
  let j = 0;
  return Int32Array.from(after, id => {
    while (j < before.length && before[j] !== id) j++; // these are gone
    return j < before.length ? j++ : -1;
  });
}
