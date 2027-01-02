import { Row } from "./row.js";
import { PORTS } from "./samplePorts.js";

const STOP_TIME = 900;
const REFRESH = 1800;

export class Menu {
  constructor(element, { onBrowse, onChange }) {
    this.element = element;
    this.onChange = onChange;
    this.find = (selector) => element.querySelector(selector);
    this.showSystem = false;
    this.opened = null;
    this.asking = null;
    this.anchor = null;
    this.selected = new Set();
    this.statuses = new Map();
    this.stops = new Map();
    this.step = 0;

    const actions = {
      browse: onBrowse,
      choose: (port, event) => this.choose(port, event),
      ask: (port) => this.change(() => {
        this.clearChoices();
        this.asking = port;
      }),
      stop: (port, force) => this.change(() => this.stop([port], force)),
    };
    this.rows = PORTS.map((port) => new Row(port, actions));
    this.find(".list").append(...this.rows.map((row) => row.element));

    const system = this.find(".system-ports");
    system.addEventListener("click", () => this.change(() => {
      this.showSystem = !this.showSystem;
      system.setAttribute("aria-checked", this.showSystem);
    }));
    for (const button of element.querySelectorAll("[data-stop]")) {
      button.addEventListener("click", () =>
        this.change(() => this.stop([...this.selected], button.dataset.stop === "force")));
    }
    document.addEventListener("click", (event) => this.leaveQuestion(event), true);
    this.update();
  }

  get shown() {
    return PORTS.filter((port) => this.statusOf(port) !== "gone" && (!port.owner || this.showSystem));
  }

  get hasStopped() {
    return [...this.statuses.values()].includes("gone");
  }

  statusOf(port) {
    return this.asking === port ? "asking" : this.statuses.get(port) ?? "idle";
  }

  start() {
    clearInterval(this.timer);
    this.timer = setInterval(() => {
      this.step += 1;
      for (const row of this.rows) row.showCpu(this.step);
    }, REFRESH);
  }

  pause() {
    clearInterval(this.timer);
  }

  reset() {
    this.change(() => {
      this.clearChoices();
      this.opened = null;
    });
  }

  restart() {
    for (const timer of this.stops.values()) clearTimeout(timer);
    this.stops.clear();
    this.statuses.clear();
    this.reset();
  }

  dismiss() {
    if (!this.asking && !this.selected.size) return false;
    this.change(() => this.clearChoices());
    return true;
  }

  leaveQuestion(event) {
    if (!this.asking) return;
    const { row } = this.rows.find(({ port }) => port === this.asking);
    const isInRow = row.contains(event.target);
    if (isInRow && event.target.closest(".pill")) return;
    if (isInRow) event.stopPropagation();
    this.change(() => {
      this.asking = null;
    });
  }

  change(action) {
    action();
    this.update();
    this.onChange();
  }

  clearChoices() {
    this.selected.clear();
    this.asking = null;
    this.anchor = null;
  }

  choose(port, { shiftKey, ctrlKey, metaKey }) {
    this.change(() => {
      if (shiftKey) this.selectTo(port);
      else if (ctrlKey || metaKey) this.toggleSelected(port);
      else {
        this.clearChoices();
        this.anchor = port;
        this.opened = this.opened === port ? null : port;
      }
    });
  }

  toggleSelected(port) {
    this.asking = null;
    this.opened = null;
    this.anchor = port;
    if (!this.selected.delete(port) && this.isSelectable(port)) this.selected.add(port);
  }

  selectTo(port) {
    const { shown } = this;
    const end = shown.indexOf(port);
    const start = shown.includes(this.anchor) ? shown.indexOf(this.anchor) : end;
    this.asking = null;
    this.opened = null;
    this.anchor = shown[start];
    for (const other of shown.slice(Math.min(start, end), Math.max(start, end) + 1))
      if (this.isSelectable(other)) this.selected.add(other);
  }

  isSelectable(port) {
    return !port.owner && this.statusOf(port) !== "stopping";
  }

  stop(ports, force) {
    this.clearChoices();
    for (const port of ports) {
      this.statuses.set(port, "stopping");
      this.stops.set(port, setTimeout(() => this.change(() => {
        this.statuses.set(port, port.ignoresStop && !force ? "running" : "gone");
        if (this.opened === port && this.statusOf(port) === "gone") this.opened = null;
      }), STOP_TIME));
    }
  }

  update() {
    const { shown } = this;
    for (const row of this.rows) {
      const index = shown.indexOf(row.port);
      row.update({
        shown: index >= 0,
        open: this.opened === row.port,
        status: this.statusOf(row.port),
        chosen: this.selected.has(row.port),
        above: this.selected.has(shown[index - 1]),
        below: this.selected.has(shown[index + 1]),
      });
    }
    this.find(".count").textContent = `${shown.length} open`;
    this.find(".empty").hidden = shown.length > 0;
    this.find(".selection").dataset.open = this.selected.size > 0;
    this.find(".footer").hidden = this.selected.size > 0;
    if (this.selected.size) this.find(".selected").textContent = `${this.selected.size} selected`;
  }
}
