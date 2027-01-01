// Only the render state crosses this boundary. Keep at most one draw in flight.
let renderer;
self.onmessage = ({ data }) => {
  try {
    if (data.canvas) {
      renderer = peakRenderer(data.canvas);
      data.canvas.addEventListener("webglcontextlost", () => self.postMessage("fallback"));
      self.postMessage("ready");
      return;
    }
    renderer.render(data.scene, data.width, data.width * 0.75, true, 1);
    self.postMessage(data.serial);
  } catch {
    self.postMessage("fallback");
  }
};
