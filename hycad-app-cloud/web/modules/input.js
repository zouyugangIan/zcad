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

// Convert the input unit here. The CAD session owns the zoom curve.
export function wheelDeltaInPixels(deltaY, deltaMode = 0, pageHeight = 800) {
  const delta = finiteOr(deltaY, 0);
  if (deltaMode === 1) {
    return delta * WHEEL_LINE_HEIGHT_PX;
  }
  if (deltaMode === 2) {
    return delta * positiveFiniteOr(pageHeight, 800);
  }
  return delta;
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

    if (resizeTimeout) {
      clearTimeout(resizeTimeout);
    }

    resizeTimeout = setTimeout(() => {
      resizeTimeout = null;
      try {
        const extraCanvas = typeof options.extraCanvas === "function"
          ? options.extraCanvas()
          : options.extraCanvas;
        for (const target of [canvas, options.previewCanvas, extraCanvas]) {
          if (!target) continue;
          if (target.width !== width) target.width = width;
          if (target.height !== height) target.height = height;
          target.style.width = `${rect.width}px`;
          target.style.height = `${rect.height}px`;
        }
        if (width === lastResizeWidth && height === lastResizeHeight) return;
        const app = options.getApp ? options.getApp() : null;
        if (app && typeof app.resize === "function") {
          app.resize(width, height);
        }
        lastResizeWidth = width;
        lastResizeHeight = height;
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

// The CAD zoom factor is exponential in delta. Dividing a wheel step in time
// preserves the exact final scale, provided steps at different pivots never
// interleave. Drain the tail before picking, switching tools or changing pivot.
export function queueWheel(queue, group, point, delta, time, smooth) {
  const last = queue.at(-1);
  const { x, y } = point;
  const amount = Math.max(-1000, Math.min(1000, delta));
  if (last?.kind === "wheel" && last.group === group && last.x === x && last.y === y &&
      Math.abs(last.delta + amount) <= 1000) {
    last.delta += amount;
    last.smooth = smooth;
    last.end = time + 95;
    return;
  }
  queue.push({ kind: "wheel", group, x, y, delta: amount, smooth, end: time + 95 });
}

export function drainNavigation(queue, app, time = Infinity) {
  if (!queue.length) return;
  const steps = queue.splice(0);
  for (let i = 0; i < steps.length; i++) {
    const step = steps[i];
    if (step.kind === "pan") {
      app.pan_gesture(step.dx, step.dy, step.group);
      continue;
    }
    const samples = [];
    let wheel = step;
    for (;;) {
      let amount = wheel.delta;
      if (i === steps.length - 1 && wheel.smooth && time < wheel.end && Math.abs(amount) > 0.5) {
        const elapsed = wheel.lastFrame == null ? 16 : Math.max(1, time - wheel.lastFrame);
        amount *= -Math.expm1(-elapsed / 28);
        wheel.delta -= amount;
        wheel.lastFrame = time;
        queue.push(wheel);
      }
      samples.push(wheel.x, wheel.y, amount);
      const next = steps[i + 1];
      if (next?.kind !== "wheel" || next.group !== step.group) break;
      wheel = steps[++i];
    }
    app.wheel_zoom(new Float64Array(samples), step.group);
  }
}
