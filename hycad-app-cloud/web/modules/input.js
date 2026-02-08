export function createResizeController(options) {
  let resizeTimeout = null;
  let lastResizeWidth = 0;
  let lastResizeHeight = 0;

  const debounceMs = Number(options.debounceMs || 16);

  function handleResize() {
    const canvas = options.canvas;
    if (!canvas || !canvas.parentElement) {
      return;
    }

    const container = canvas.parentElement;
    const rect = container.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;

    let width = Math.floor(rect.width * dpr);
    let height = Math.floor(rect.height * dpr);
    width = Math.max(100, Math.min(8192, width));
    height = Math.max(100, Math.min(8192, height));

    if (width === lastResizeWidth && height === lastResizeHeight) {
      return;
    }

    lastResizeWidth = width;
    lastResizeHeight = height;

    canvas.width = width;
    canvas.height = height;
    canvas.style.width = `${Math.floor(rect.width)}px`;
    canvas.style.height = `${Math.floor(rect.height)}px`;

    if (options.previewCanvas) {
      options.previewCanvas.width = width;
      options.previewCanvas.height = height;
      options.previewCanvas.style.width = canvas.style.width;
      options.previewCanvas.style.height = canvas.style.height;
    }

    const extraCanvas =
      typeof options.extraCanvas === "function"
        ? options.extraCanvas()
        : options.extraCanvas;
    if (extraCanvas) {
      extraCanvas.width = width;
      extraCanvas.height = height;
      extraCanvas.style.width = canvas.style.width;
      extraCanvas.style.height = canvas.style.height;
    }

    if (resizeTimeout) {
      clearTimeout(resizeTimeout);
    }

    resizeTimeout = setTimeout(() => {
      try {
        const app = options.getApp ? options.getApp() : null;
        if (app && typeof app.resize === "function") {
          app.resize(width, height);
        }
        if (options.onResized) {
          options.onResized({ width, height, dpr });
        }
      } catch (error) {
        if (options.onError) {
          options.onError(error);
        }
      }
    }, debounceMs);
  }

  function getCurrentSize() {
    return {
      width: lastResizeWidth,
      height: lastResizeHeight,
    };
  }

  return {
    handleResize,
    getCurrentSize,
  };
}
