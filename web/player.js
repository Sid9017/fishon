const canvas = document.querySelector("canvas");
const statusText = document.querySelector("#status");
var Module = {
  canvas,
  onAbort(reason) {
    statusText.hidden = false;
    statusText.textContent = `Game could not start: ${reason}`;
  },
};
globalThis.fiScreen = function (screen, paused = false) {
  canvas.dataset.paused = String(paused);
  // Inside the gizlet.io player the player page keeps the focus and reads the keys.
  if (!canvas.dataset.screen && !globalThis.gizletInput?.hosted) canvas.focus();
  canvas.dataset.screen = screen;
  statusText.hidden = true;
};
