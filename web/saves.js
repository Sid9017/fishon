addToLibrary({
  fi_screen_pixels(axis) {
    const viewport = globalThis.gizletViewport;
    if (viewport) return axis === 0 ? viewport.pixelWidth : viewport.pixelHeight;
    const canvas = document.querySelector("#canvas");
    const size = axis === 0 ? canvas.clientWidth : canvas.clientHeight;
    return Math.max(1, Math.round(size * (globalThis.devicePixelRatio || 1)));
  },
  fi_restore_save__deps: ["$FS"],
  fi_restore_save() {
    try {
      // gizlet-input keeps saves: in the gizlet.io player, which holds them for the sandboxed game, or in localStorage.
      const progress = globalThis.gizletInput.storage.getItem("io.gizlet.fishon.progress.v1");
      if (progress !== null) {
        FS.mkdirTree("/save");
        FS.writeFile("/save/progress.txt", progress);
      }
    } catch (error) { console.warn("Could not restore Fishon progress", error.message); }
  },
  fi_flush_save__deps: ["$FS"],
  fi_flush_save() {
    try {
      globalThis.gizletInput.storage.setItem("io.gizlet.fishon.progress.v1", FS.readFile("/save/progress.txt", { encoding: "utf8" }));
      return 1;
    } catch { return 0; }
  }
});
