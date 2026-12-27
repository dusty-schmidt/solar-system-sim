// The layout for phones. A bar of tabs at the bottom opens one sheet at a time, and the sky takes the room that is left. A sheet is as
// high as what is in it, up to a limit. What the sheets are, and how they look, is in phone.css. This file only says which one is open, in
// <body data-sheet="...">, and how high it is, in --sheet.
const layout = matchMedia(document.getElementById('phoneLayout').media);
const tabs = [...document.querySelectorAll('#tabs button')];
const SHEETS = ['detail', ...tabs.map(button => button.dataset.opens)];

export class Phone {
  tab = null; // the sheet opened from the bar: the id of a part of the page
  constructor({ openMenu, hasDetails }) {
    this.hasDetails = hasDetails;
    const menu = document.getElementById('menu');
    for (const button of tabs) button.onclick = () => {
      const id = button.dataset.opens;
      if (id === 'menu') return openMenu(menu.hidden);
      if (!menu.hidden) openMenu(false);
      this.open(this.tab === id ? null : id);
    };
    // On a phone the heading of a sheet does not fold anything, but puts the sheet away.
    for (const { dataset: { opens: id } } of tabs) document.querySelector(`#${id}.fold > summary`)?.addEventListener('click', e => {
      if (!this.on) return;
      e.preventDefault(); this.open(null);
    });
    // What is in a sheet can grow while it is open. The next redraw is soon enough for the sky to make room.
    const grown = new ResizeObserver(() => requestAnimationFrame(() => this.makeRoom()));
    for (const id of SHEETS) grown.observe(document.getElementById(id));
    this.onChange(() => { document.getElementById('speedBox').open = this.on; this.open(null); });
  }
  get on() { return layout.matches; }
  // Calls f now, and whenever the page gets this layout or loses it, as when a phone is turned or a window changes its size.
  onChange(f) { layout.addEventListener('change', f); f(); }
  open(tab) { this.tab = tab; this.show(); }
  // The menu goes before the other sheets, and those before the details of the chosen body, which come back when they close.
  show() {
    const sheet = !document.getElementById('menu').hidden ? 'menu' : this.tab ?? (this.hasDetails() ? 'detail' : 'none');
    document.body.dataset.sheet = sheet;
    for (const button of tabs) button.setAttribute('aria-pressed', button.dataset.opens === sheet);
    this.makeRoom();
  }
  // Tells phone.css how high the open sheet is, so that the sky ends where it begins.
  makeRoom() {
    const { sheet } = document.body.dataset;
    document.body.style.setProperty('--sheet', `${sheet === 'none' ? 0 : document.getElementById(sheet).offsetHeight}px`);
  }
}
