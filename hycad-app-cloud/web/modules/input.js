function finiteOr(value, fallback) {
  const numeric = Number(value);
  return Number.isFinite(numeric) ? numeric : fallback;
}

function positiveFiniteOr(value, fallback) {
  const numeric = finiteOr(value, fallback);
  return numeric > 0 ? numeric : fallback;
}

export function getCanvasPixelScale(canvas, rect = null) {
  const bounds = rect || canvas?.getBoundingClientRect?.();
  if (!canvas || !bounds) {
    return { x: 1, y: 1 };
  }

  const cssWidth = positiveFiniteOr(bounds.width, 0);
  const cssHeight = positiveFiniteOr(bounds.height, 0);
  const backingWidth = positiveFiniteOr(canvas.width, 0);
  const backingHeight = positiveFiniteOr(canvas.height, 0);

  return {
    x: cssWidth > 0 && backingWidth > 0 ? backingWidth / cssWidth : 1,
    y: cssHeight > 0 && backingHeight > 0 ? backingHeight / cssHeight : 1,
  };
}

// Convert a browser client coordinate into the canvas backing-store pixels
// consumed by the Rust viewport. The actual backing/CSS ratio is authoritative:
// it remains correct with DPR changes, CSS transforms, and the 8192px cap.
export function clientToCanvasPoint(canvas, clientX, clientY, rect = null) {
  const bounds = rect || canvas?.getBoundingClientRect?.();
  if (!bounds) {
    return { x: Number(clientX) || 0, y: Number(clientY) || 0 };
  }

  const scale = getCanvasPixelScale(canvas, bounds);
  return {
    x: (finiteOr(clientX, 0) - finiteOr(bounds.left, 0)) * scale.x,
    y: (finiteOr(clientY, 0) - finiteOr(bounds.top, 0)) * scale.y,
  };
}

export function cssDeltaToCanvasDelta(canvas, dx, dy, rect = null) {
  const scale = getCanvasPixelScale(canvas, rect);
  return {
    x: finiteOr(dx, 0) * scale.x,
    y: finiteOr(dy, 0) * scale.y,
  };
}

const WHEEL_LINE_HEIGHT_PX = 16;
const MAX_WHEEL_DELTA_PX = 1000;

// WheelEvent deltaY is expressed in pixels, lines, or pages depending on the
// device/browser. Normalize it before deriving a zoom factor and use an
// exponential curve so equal opposite deltas are exact inverses and the factor
// can never become zero or negative.
export function wheelDeltaToZoomFactor(
  deltaY,
  deltaMode = 0,
  pageHeight = 800,
) {
  let pixelDelta = finiteOr(deltaY, 0);
  if (deltaMode === 1) {
    pixelDelta *= WHEEL_LINE_HEIGHT_PX;
  } else if (deltaMode === 2) {
    pixelDelta *= positiveFiniteOr(pageHeight, 800);
  }

  pixelDelta = Math.max(
    -MAX_WHEEL_DELTA_PX,
    Math.min(MAX_WHEEL_DELTA_PX, pixelDelta),
  );
  return Math.exp(-pixelDelta * 0.001);
}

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
