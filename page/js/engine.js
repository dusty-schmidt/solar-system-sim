// The connection to the engine, which does all the calculating. It sends pictures about 20 times a second, or 5 to other devices; engine/src/show.rs makes them.
const RETRY = 1000; // milliseconds

export class Engine {
  // on: functions to call with what comes in: hello, frame, detail, export, error, and lost when the connection breaks.
  constructor(on) { this.on = on; this.bodies = null; this.connect(); }
  connect() {
    this.socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/live`);
    this.socket.binaryType = 'arraybuffer';
    this.socket.onmessage = ({ data }) => {
      if (typeof data === 'string') { const message = JSON.parse(data); this.on[message.type](message); }
      else this.unpack(data);
    };
    this.socket.onclose = () => { this.on.lost(); setTimeout(() => this.connect(), RETRY); };
  }
  send(request) { if (this.socket.readyState === WebSocket.OPEN) this.socket.send(JSON.stringify(request)); }

  // A picture is a JSON text and then lists of 32-bit numbers. Masses, gas and origins come separately, and only when they have changed.
  unpack(data) {
    const length = new DataView(data).getUint32(0, true), header = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 4, length)));
    let at = 4 + length;
    const take = (count, List = Float32Array) => { const list = new List(data, at, count); at += 4 * count; return list; };
    const { n, particles } = header;
    if (header.type === 'bodies') this.bodies = { id: take(n, Uint32Array), m: take(n), gas: take(n), origin: take(n), dotSize: take(particles) };
    else {
      this.on.frame({ ...header, ...this.bodies, pos: take(2 * n), dots: take(2 * particles) });
      this.send({ type: 'arrived' }); // the engine waits for this, so that on a slow connection no old pictures pile up
    }
  }
}
