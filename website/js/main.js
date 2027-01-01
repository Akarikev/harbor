import { setUpCopy } from "./copy.js";
import { Desktop } from "./desktop.js";

const install = document.querySelector(".install");
setUpCopy(install.querySelector(".copy"), install.querySelector("code"));

new Desktop(document.querySelector(".demo"));

const systems = [...document.querySelectorAll(".systems button")];
for (const button of systems) {
  button.addEventListener("click", () => {
    for (const other of systems) {
      const chosen = other === button;
      other.setAttribute("aria-pressed", chosen);
      document.getElementById(other.getAttribute("aria-controls")).hidden = !chosen;
    }
  });
}
