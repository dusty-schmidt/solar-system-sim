// The layout for phones. A bar of tabs at the bottom opens one sheet at a time, and the sky takes the room that is left. What the sheets are,
// and how they look, is in phone.css. This file only says which one is open, in <body data-sheet="...">.
const layout = matchMedia(document.getElementById('phoneLayout').media);
const tabs = [...document.querySelectorAll('#tabs button')];

export class Phone {
  tab = null; // the sheet opened from the bar: the id of a part of the page
  constructor({ openMenu, isSelected }) {
    this.isSelected = isSelected;
    const menu = document.getElementById('menu');
    for (const button of tabs) button.onclick = () => {
      const id = button.dataset.opens;
      if (id === 'menu') return openMenu(menu.hidden);
      if (!menu.hidden) openMenu(false);
      this.open(this.tab === id ? null : id);
    };
    // On a phone the headings do not fold anything. The one with the latest news stays visible under the sky, and opens the rest.
    for (const { dataset: { opens: id } } of tabs) document.querySelector(`#${id}.fold > summary`)?.addEventListener('click', e => {
      if (!this.on) return;
      e.preventDefault(); this.open(this.tab === id ? null : id);
    });
    this.onChange(() => { document.getElementById('speedBox').open = this.on; this.open(null); });
  }
  get on() { return layout.matches; }
  // Calls f now, and whenever the page gets this layout or loses it, as when a phone is turned or a window changes its size.
  onChange(f) { layout.addEventListener('change', f); f(); }
  open(tab) { this.tab = tab; this.show(); }
  // The menu goes before the other sheets, and those before the details of the chosen body, which come back when they close.
  show() {
    const sheet = !document.getElementById('menu').hidden ? 'menu' : this.tab ?? (this.isSelected() ? 'detail' : 'none');
    document.body.dataset.sheet = sheet;
    for (const button of tabs) button.setAttribute('aria-pressed', button.dataset.opens === sheet);
  }
}
