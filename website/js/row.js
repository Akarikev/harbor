import { setUpCopy } from "./copy.js";

const template = document.getElementById("row");

export class Row {
  constructor(port, actions) {
    this.port = port;
    this.element = template.content.firstElementChild.cloneNode(true);
    this.find = (selector) => this.element.querySelector(selector);
    this.row = this.find(".row");
    this.button = this.find(".open-row");

    this.find(".port").textContent = `:${port.port}`;
    this.find(".name .cut").textContent = port.name;
    this.find(".path").textContent = port.path ?? "";
    this.find(".memory").textContent = port.memory;
    this.find(".command code").textContent = port.command;
    this.find(".tag").hidden = !port.owner;
    this.find(".lock").hidden = !port.owner;
    if (port.owner) this.find(".ask").remove();
    this.addFacts();

    this.button.addEventListener("click", (event) => actions.choose(port, event));
    this.setUp(".browse", `Open :${port.port} in browser`, () => actions.browse(port));
    this.setUp(".ask", `Stop :${port.port}`, () => actions.ask(port));
    this.setUp(".stop", "", () => actions.stop(port, false));
    this.setUp(".force", "", () => actions.stop(port, true));
    setUpCopy(this.find(".copy"), this.find(".command code"));
    this.showCpu(0);
  }

  setUp(selector, label, run) {
    const button = this.find(selector);
    if (!button) return;
    if (label) {
      button.title = label;
      button.setAttribute("aria-label", label);
    }
    button.addEventListener("click", () => {
      run();
      if (!button.checkVisibility()) this.button.focus();
    });
  }

  addFacts() {
    const { port, path, pid, running, owner } = this.port;
    const facts = { Address: `localhost:${port}`, Path: path, PID: pid, Running: running, Energy: "", Owner: owner };
    for (const [name, value] of Object.entries(facts)) {
      if (value === undefined) continue;
      const term = document.createElement("dt");
      const detail = document.createElement("dd");
      term.textContent = name;
      detail.textContent = value;
      this.find("dl").append(term, detail);
      if (name === "Energy") this.energy = detail;
    }
  }

  showCpu(step) {
    const { name, port, cpu } = this.port;
    const percent = cpu[step % cpu.length];
    const energy = percent < 5 ? "Low" : percent < 20 ? "Medium" : "High";
    this.find(".cpu").textContent = `${percent}%`;
    this.find(".port").dataset.energy = energy;
    this.energy.textContent = energy;
    this.button.setAttribute("aria-label", `${name}, port ${port}, ${energy.toLowerCase()} energy`);
  }

  update({ shown, open, status, chosen, above, below }) {
    this.element.dataset.open = shown;
    this.row.dataset.status = status;
    this.row.classList.toggle("opened", open);
    this.row.classList.toggle("chosen", chosen);
    this.row.classList.toggle("joined-above", chosen && above);
    this.row.classList.toggle("joined-below", chosen && below);
    this.button.setAttribute("aria-expanded", open);
    this.find(".details-fold").dataset.open = open;
    this.find(".path-fold").dataset.open = Boolean(this.port.path) && !open;
    for (const part of this.element.querySelectorAll("[data-when]"))
      part.hidden = !part.dataset.when.split(" ").includes(status);
  }
}
