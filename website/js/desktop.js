import { Menu } from "./menu.js";

const HINT = "Try it. Open a row, stop a program, or click the pin and drag Harbor.";
const FLOATING = "Now it floats. Drag Harbor by its header, or click the pin to put it back.";
const CLOSED = "Harbor is closed. Click its icon in the top bar to open it.";
const HIDDEN_AFTER = 200;
const EDGE = 8;
const BAR = 32;

export class Desktop {
  constructor(demo) {
    this.find = (selector) => demo.querySelector(selector);
    this.desktop = this.find(".desktop");
    this.element = this.find(".menu");
    this.header = this.find(".header");
    this.indicator = this.find(".indicator");
    this.pin = this.find(".pin");
    this.still = matchMedia("(prefers-reduced-motion: reduce)");
    this.wanted = null;
    this.grip = null;
    this.isOpen = false;
    this.menu = new Menu(this.element, {
      onBrowse: (port) => this.say(`On your computer, this opens localhost:${port.port} in your browser.`),
      onChange: () => {
        this.find(".reset").hidden = !this.menu.hasStopped;
      },
    });

    this.find(".theme").addEventListener("click", () => this.switchTheme());
    this.indicator.addEventListener("click", () => (this.isOpen ? this.close() : this.open()));
    this.find(".click-here").addEventListener("click", () => {
      this.open();
      this.indicator.focus({ focusVisible: false });
    });
    this.find(".quit").addEventListener("click", () => this.close());
    this.find(".reset").addEventListener("click", () => {
      this.find(".quit").focus({ focusVisible: false });
      this.menu.restart();
    });
    this.pin.addEventListener("click", () => this.togglePin());
    this.element.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !this.menu.dismiss()) this.close();
    });
    this.header.addEventListener("pointerdown", (event) => this.startDrag(event));
    this.header.addEventListener("pointermove", (event) => this.drag(event));
    this.header.addEventListener("dragstart", (event) => event.preventDefault());
    for (const end of ["pointerup", "pointercancel"])
      this.header.addEventListener(end, () => this.endDrag());
    this.still.addEventListener("change", () => this.refresh());

    this.element.hidden = false;
    this.showTheme();
    this.showPin();
    this.open();
    const resized = new ResizeObserver(() => this.place());
    resized.observe(this.desktop);
    resized.observe(this.element);
  }

  say(text) {
    this.find(".hint").textContent = text;
  }

  switchTheme() {
    this.desktop.dataset.theme = this.desktop.dataset.theme === "dark" ? "light" : "dark";
    this.showTheme();
  }

  showTheme() {
    const button = this.find(".theme");
    button.title = this.desktop.dataset.theme === "dark" ? "Use light theme" : "Use dark theme";
    button.setAttribute("aria-label", button.title);
  }

  open() {
    clearTimeout(this.hiding);
    this.show(true);
    this.say(this.wanted ? FLOATING : HINT);
  }

  close() {
    if (this.element.contains(document.activeElement)) this.indicator.focus();
    this.show(false);
    this.say(CLOSED);
    this.hiding = setTimeout(() => this.menu.reset(), HIDDEN_AFTER);
  }

  show(isOpen) {
    this.isOpen = isOpen;
    this.element.dataset.open = isOpen;
    this.indicator.setAttribute("aria-expanded", isOpen);
    this.find(".click-here").hidden = isOpen;
    this.refresh();
  }

  refresh() {
    if (this.isOpen && !this.still.matches) this.menu.start();
    else this.menu.pause();
  }

  togglePin() {
    this.wanted = this.wanted ? null : [this.element.offsetLeft - 90, this.element.offsetTop + 40];
    this.showPin();
    this.element.classList.add("gliding");
    this.place();
    this.say(this.wanted ? FLOATING : HINT);
  }

  showPin() {
    const label = this.wanted ? "Pin to the top bar" : "Unpin from the top bar";
    this.pin.title = label;
    this.pin.setAttribute("aria-label", label);
    this.pin.querySelector("use").setAttribute("href", this.wanted ? "#unpinned" : "#pinned");
    this.element.classList.toggle("floating", this.wanted !== null);
  }

  place() {
    const width = this.desktop.clientWidth - this.element.offsetWidth;
    const height = this.desktop.clientHeight - this.element.offsetHeight;
    const [x, y] = this.wanted ?? [width < 200 ? width / 2 : width - 12, BAR + 6];
    this.element.style.left = `${within(x, EDGE, width - EDGE)}px`;
    this.element.style.top = `${within(y, BAR + 6, height - EDGE)}px`;
  }

  startDrag(event) {
    if (!this.wanted || event.button !== 0 || event.target.closest("button")) return;
    this.header.setPointerCapture(event.pointerId);
    this.element.classList.remove("gliding");
    this.grip = [event.clientX - this.element.offsetLeft, event.clientY - this.element.offsetTop];
  }

  drag(event) {
    if (!this.grip) return;
    this.wanted = [event.clientX - this.grip[0], event.clientY - this.grip[1]];
    this.place();
  }

  endDrag() {
    if (!this.grip) return;
    this.grip = null;
    this.wanted = [this.element.offsetLeft, this.element.offsetTop];
  }
}

function within(value, least, most) {
  return Math.max(least, Math.min(value, Math.max(least, most)));
}
