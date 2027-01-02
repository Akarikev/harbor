const SHOWN = 1600;

export function setUpCopy(button, source) {
  const label = button.title;
  let timer = 0;
  const show = (copied) => {
    button.classList.toggle("copied", copied);
    button.title = copied ? "Copied" : label;
    button.setAttribute("aria-label", button.title);
  };
  button.addEventListener("click", async () => {
    if (!(await copyText(source))) return;
    clearTimeout(timer);
    show(true);
    timer = setTimeout(show, SHOWN, false);
  });
}

async function copyText(source) {
  try {
    await navigator.clipboard.writeText(source.textContent);
    return true;
  } catch {
    const selection = getSelection();
    selection.selectAllChildren(source);
    const copied = document.execCommand("copy");
    selection.removeAllRanges();
    return copied;
  }
}
