// Trunk calls these while the game downloads.
export default function () {
  const bar = document.getElementById("progress");
  return {
    onStart: () => {},
    onProgress: ({ current, total }) => {
      // Compressed downloads don't say how big they are unpacked.
      bar.value = Math.min(current / (total || 15_000_000), 1);
    },
    onComplete: () => bar.removeAttribute("value"),
    // window.wasmBindings is there before the game can be called, so main.js looks at this instead.
    onSuccess: () => (window.gameLoaded = true),
    onFailure: (e) => {
      bar.hidden = true;
      document.getElementById("trouble").textContent =
        "The game could not start. It needs a browser with WebGL 2 and an internet connection. " + (e?.message ?? "");
    },
  };
}
