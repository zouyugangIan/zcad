let wasm;

let cachedUint8ArrayMemory0 = null;

function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });

cachedTextDecoder.decode();

const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(ptr, len) {
    numBytesDecoded += len;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
        cachedTextDecoder.decode();
        numBytesDecoded = len;
    }
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(ptr, len);
}

function logError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        let error = (function () {
            try {
                return e instanceof Error ? `${e.message}\n\nStack:\n${e.stack}` : e.toString();
            } catch(_) {
                return "<failed to stringify thrown value>";
            }
        }());
        console.error("wasm-bindgen: imported JS function that was not marked as `catch` threw an error:", error);
        throw e;
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function _assertBoolean(n) {
    if (typeof(n) !== 'boolean') {
        throw new Error(`expected a boolean argument, found ${typeof(n)}`);
    }
}

function debugString(val) {
    // primitive types
    const type = typeof val;
    if (type == 'number' || type == 'boolean' || val == null) {
        return  `${val}`;
    }
    if (type == 'string') {
        return `"${val}"`;
    }
    if (type == 'symbol') {
        const description = val.description;
        if (description == null) {
            return 'Symbol';
        } else {
            return `Symbol(${description})`;
        }
    }
    if (type == 'function') {
        const name = val.name;
        if (typeof name == 'string' && name.length > 0) {
            return `Function(${name})`;
        } else {
            return 'Function';
        }
    }
    // objects
    if (Array.isArray(val)) {
        const length = val.length;
        let debug = '[';
        if (length > 0) {
            debug += debugString(val[0]);
        }
        for(let i = 1; i < length; i++) {
            debug += ', ' + debugString(val[i]);
        }
        debug += ']';
        return debug;
    }
    // Test for built-in
    const builtInMatches = /\[object ([^\]]+)\]/.exec(toString.call(val));
    let className;
    if (builtInMatches && builtInMatches.length > 1) {
        className = builtInMatches[1];
    } else {
        // Failed to match the standard '[object ClassName]'
        return toString.call(val);
    }
    if (className == 'Object') {
        // we're a user defined class or Object
        // JSON.stringify avoids problems with cycles, and is generally much
        // easier than looping through ownProperties of `val`.
        try {
            return 'Object(' + JSON.stringify(val) + ')';
        } catch (_) {
            return 'Object';
        }
    }
    // errors
    if (val instanceof Error) {
        return `${val.name}: ${val.message}\n${val.stack}`;
    }
    // TODO we could test for more things here, like `Set`s and `Map`s.
    return className;
}

let WASM_VECTOR_LEN = 0;

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    }
}

function passStringToWasm0(arg, malloc, realloc) {

    if (typeof(arg) !== 'string') throw new Error(`expected a string argument, found ${typeof(arg)}`);

    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }

    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);
        if (ret.read !== arg.length) throw new Error('failed to pass whole string');
        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

let cachedDataViewMemory0 = null;

function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

function _assertNum(n) {
    if (typeof(n) !== 'number') throw new Error(`expected a number argument, found ${typeof(n)}`);
}

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
    }
}

let cachedFloat32ArrayMemory0 = null;

function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

let cachedInt32ArrayMemory0 = null;

function getInt32ArrayMemory0() {
    if (cachedInt32ArrayMemory0 === null || cachedInt32ArrayMemory0.byteLength === 0) {
        cachedInt32ArrayMemory0 = new Int32Array(wasm.memory.buffer);
    }
    return cachedInt32ArrayMemory0;
}

function getArrayI32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getInt32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

let cachedUint32ArrayMemory0 = null;

function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => state.dtor(state.a, state.b));

function makeMutClosure(arg0, arg1, dtor, f) {
    const state = { a: arg0, b: arg1, cnt: 1, dtor };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        const a = state.a;
        state.a = 0;
        try {
            return f(a, state.b, ...args);
        } finally {
            state.a = a;
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            state.dtor(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

let cachedUint16ArrayMemory0 = null;

function getUint16ArrayMemory0() {
    if (cachedUint16ArrayMemory0 === null || cachedUint16ArrayMemory0.byteLength === 0) {
        cachedUint16ArrayMemory0 = new Uint16Array(wasm.memory.buffer);
    }
    return cachedUint16ArrayMemory0;
}

function getArrayU16FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint16ArrayMemory0().subarray(ptr / 2, ptr / 2 + len);
}

let cachedInt16ArrayMemory0 = null;

function getInt16ArrayMemory0() {
    if (cachedInt16ArrayMemory0 === null || cachedInt16ArrayMemory0.byteLength === 0) {
        cachedInt16ArrayMemory0 = new Int16Array(wasm.memory.buffer);
    }
    return cachedInt16ArrayMemory0;
}

function getArrayI16FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getInt16ArrayMemory0().subarray(ptr / 2, ptr / 2 + len);
}

let cachedInt8ArrayMemory0 = null;

function getInt8ArrayMemory0() {
    if (cachedInt8ArrayMemory0 === null || cachedInt8ArrayMemory0.byteLength === 0) {
        cachedInt8ArrayMemory0 = new Int8Array(wasm.memory.buffer);
    }
    return cachedInt8ArrayMemory0;
}

function getArrayI8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getInt8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}
/**
 * Parse and execute a command string from the UI
 * @param {CloudApp} app
 * @param {string} input
 * @returns {any}
 */
export function parse_command(app, input) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(input, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.parse_command(app.__wbg_ptr, ptr0, len0);
    return ret;
}

/**
 * Get command history
 * @param {CloudApp} app
 * @param {number} count
 * @returns {any}
 */
export function get_command_history(app, count) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    _assertNum(count);
    const ret = wasm.get_command_history(app.__wbg_ptr, count);
    return ret;
}

/**
 * Convert world coordinates to screen coordinates
 * @param {CloudApp} app
 * @param {number} world_x
 * @param {number} world_y
 * @returns {any}
 */
export function world_to_screen(app, world_x, world_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.world_to_screen(app.__wbg_ptr, world_x, world_y);
    return ret;
}

/**
 * Measure distance between two world coordinate points
 * Returns distance, delta X, delta Y, and angle
 * @param {CloudApp} app
 * @param {number} x1
 * @param {number} y1
 * @param {number} x2
 * @param {number} y2
 * @returns {any}
 */
export function measure_distance(app, x1, y1, x2, y2) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.measure_distance(app.__wbg_ptr, x1, y1, x2, y2);
    return ret;
}

/**
 * Get the current command prompt
 * @param {CloudApp} app
 * @returns {string}
 */
export function get_command_prompt(app) {
    let deferred1_0;
    let deferred1_1;
    try {
        _assertClass(app, CloudApp);
        if (app.__wbg_ptr === 0) {
            throw new Error('Attempt to use a moved value');
        }
        const ret = wasm.get_command_prompt(app.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * Get current lineweight scale
 * @param {CloudApp} app
 * @returns {number}
 */
export function get_lineweight_scale(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_lineweight_scale(app.__wbg_ptr);
    return ret;
}

/**
 * Get recent feedback messages
 * @param {CloudApp} app
 * @param {number} count
 * @returns {any}
 */
export function get_feedback_messages(app, count) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    _assertNum(count);
    const ret = wasm.get_feedback_messages(app.__wbg_ptr, count);
    return ret;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}
/**
 * Update preview entity position (for rubber-band effect)
 * @param {CloudApp} app
 * @param {number} screen_x
 * @param {number} screen_y
 */
export function update_preview(app, screen_x, screen_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.update_preview(app.__wbg_ptr, screen_x, screen_y);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Handle pan operation
 * @param {CloudApp} app
 * @param {number} dx
 * @param {number} dy
 */
export function pan(app, dx, dy) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.pan(app.__wbg_ptr, dx, dy);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Set the current layer for new entities
 * @param {CloudApp} app
 * @param {string} layer
 */
export function set_command_layer(app, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.set_command_layer(app.__wbg_ptr, ptr0, len0);
}

/**
 * Regenerate the display (like AutoCAD's REGEN command)
 * @param {CloudApp} app
 */
export function regen(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.regen(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Zoom to fit all entities in the view (Zoom Extents command)
 * @param {CloudApp} app
 */
export function zoom_extents(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.zoom_extents(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get redo description
 * @param {CloudApp} app
 * @returns {string | undefined}
 */
export function get_redo_description(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_redo_description(app.__wbg_ptr);
    let v1;
    if (ret[0] !== 0) {
        v1 = getStringFromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    }
    return v1;
}

/**
 * Handle responsive design changes
 * @param {CloudApp} app
 */
export function handle_responsive_change(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.handle_responsive_change(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Execute a CIRCLE command
 * @param {CloudApp} app
 * @param {number} center_x
 * @param {number} center_y
 * @param {number} radius
 * @param {string | null} [layer]
 */
export function execute_circle_command(app, center_x, center_y, radius, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len0 = WASM_VECTOR_LEN;
    const ret = wasm.execute_circle_command(app.__wbg_ptr, center_x, center_y, radius, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Redo the last undone command
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function redo(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.redo(app.__wbg_ptr);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * Add a warning message to feedback
 * @param {CloudApp} app
 * @param {string} message
 */
export function feedback_warning(app, message) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.feedback_warning(app.__wbg_ptr, ptr0, len0);
}

/**
 * Add an error message to feedback
 * @param {CloudApp} app
 * @param {string} message
 */
export function feedback_error(app, message) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.feedback_error(app.__wbg_ptr, ptr0, len0);
}

/**
 * Toggle lineweight display mode
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function toggle_lineweight_display(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.toggle_lineweight_display(app.__wbg_ptr);
    return ret !== 0;
}

/**
 * Zoom to a specific window/region defined by two corner points
 * @param {CloudApp} app
 * @param {number} x1
 * @param {number} y1
 * @param {number} x2
 * @param {number} y2
 */
export function zoom_window(app, x1, y1, x2, y2) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.zoom_window(app.__wbg_ptr, x1, y1, x2, y2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get all layers with their properties
 * @param {CloudApp} app
 * @returns {any}
 */
export function get_layers(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_layers(app.__wbg_ptr);
    return ret;
}

function getArrayJsValueFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    const mem = getDataViewMemory0();
    const result = [];
    for (let i = ptr; i < ptr + 4 * len; i += 4) {
        result.push(wasm.__wbindgen_externrefs.get(mem.getUint32(i, true)));
    }
    wasm.__externref_drop_slice(ptr, len);
    return result;
}
/**
 * Get supported export formats
 * @param {CloudApp} app
 * @returns {string[]}
 */
export function get_export_formats(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_export_formats(app.__wbg_ptr);
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
}

/**
 * Convert screen coordinates to world coordinates
 * This is essential for interactive drawing commands
 * @param {CloudApp} app
 * @param {number} screen_x
 * @param {number} screen_y
 * @returns {any}
 */
export function screen_to_world(app, screen_x, screen_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.screen_to_world(app.__wbg_ptr, screen_x, screen_y);
    return ret;
}

/**
 * Update the color of a layer
 * @param {CloudApp} app
 * @param {string} layer_name
 * @param {number} r
 * @param {number} g
 * @param {number} b
 * @param {number} a
 */
export function update_layer_color(app, layer_name, r, g, b, a) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertNum(r);
    _assertNum(g);
    _assertNum(b);
    _assertNum(a);
    const ret = wasm.update_layer_color(app.__wbg_ptr, ptr0, len0, r, g, b, a);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get undo description
 * @param {CloudApp} app
 * @returns {string | undefined}
 */
export function get_undo_description(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_undo_description(app.__wbg_ptr);
    let v1;
    if (ret[0] !== 0) {
        v1 = getStringFromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    }
    return v1;
}

/**
 * Handle mouse wheel event for zooming
 * @param {CloudApp} app
 * @param {number} x
 * @param {number} y
 * @param {number} delta_y
 */
export function handle_wheel_event(app, x, y, delta_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.handle_wheel_event(app.__wbg_ptr, x, y, delta_y);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get responsive design information
 * @param {CloudApp} app
 * @returns {string}
 */
export function get_responsive_info(app) {
    let deferred1_0;
    let deferred1_1;
    try {
        _assertClass(app, CloudApp);
        if (app.__wbg_ptr === 0) {
            throw new Error('Attempt to use a moved value');
        }
        const ret = wasm.get_responsive_info(app.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * Execute an ARC command
 * @param {CloudApp} app
 * @param {number} center_x
 * @param {number} center_y
 * @param {number} radius
 * @param {number} start_angle
 * @param {number} end_angle
 * @param {string | null} [layer]
 */
export function execute_arc_command(app, center_x, center_y, radius, start_angle, end_angle, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len0 = WASM_VECTOR_LEN;
    const ret = wasm.execute_arc_command(app.__wbg_ptr, center_x, center_y, radius, start_angle, end_angle, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Check if a command is in progress
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function is_command_in_progress(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.is_command_in_progress(app.__wbg_ptr);
    return ret !== 0;
}

/**
 * Add an info message to feedback
 * @param {CloudApp} app
 * @param {string} message
 */
export function feedback_info(app, message) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.feedback_info(app.__wbg_ptr, ptr0, len0);
}

/**
 * Select entity at a given world coordinate point
 * Returns selection result with entity info if found
 * @param {CloudApp} app
 * @param {number} world_x
 * @param {number} world_y
 * @returns {any}
 */
export function select_entity_at_point(app, world_x, world_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.select_entity_at_point(app.__wbg_ptr, world_x, world_y);
    return ret;
}

/**
 * Handle left mouse click for entity selection or command input
 * If a command is in progress, passes the click to the command
 * Otherwise, performs entity selection at the click point
 * @param {CloudApp} app
 * @param {number} screen_x
 * @param {number} screen_y
 * @returns {any}
 */
export function handle_left_click(app, screen_x, screen_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.handle_left_click(app.__wbg_ptr, screen_x, screen_y);
    return ret;
}

/**
 * Toggle layer lock status
 * @param {CloudApp} app
 * @param {string} layer_name
 */
export function toggle_layer_lock(app, layer_name) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.toggle_layer_lock(app.__wbg_ptr, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Apply performance optimizations
 * @param {CloudApp} app
 */
export function optimize_performance(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    wasm.optimize_performance(app.__wbg_ptr);
}

/**
 * Set verbose feedback mode
 * @param {CloudApp} app
 * @param {boolean} verbose
 */
export function set_verbose_feedback(app, verbose) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    _assertBoolean(verbose);
    wasm.set_verbose_feedback(app.__wbg_ptr, verbose);
}

/**
 * Handle a click event during interactive command input
 * Returns the result of processing the click (command completed, need more input, etc.)
 * @param {CloudApp} app
 * @param {number} screen_x
 * @param {number} screen_y
 * @returns {any}
 */
export function handle_command_click(app, screen_x, screen_y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.handle_command_click(app.__wbg_ptr, screen_x, screen_y);
    return ret;
}

/**
 * Execute a POLYLINE command
 * @param {CloudApp} app
 * @param {string} points_json
 * @param {boolean} closed
 * @param {string | null} [layer]
 */
export function execute_polyline_command(app, points_json, closed, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(points_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertBoolean(closed);
    var ptr1 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.execute_polyline_command(app.__wbg_ptr, ptr0, len0, closed, ptr1, len1);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Handle application errors
 * @param {CloudApp} app
 * @param {string} error_type
 * @param {string} message
 */
export function handle_error(app, error_type, message) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(error_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.handle_error(app.__wbg_ptr, ptr0, len0, ptr1, len1);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Create a new cloud application instance
 * @returns {CloudApp}
 */
export function create_cloud_app() {
    const ret = wasm.create_cloud_app();
    return CloudApp.__wrap(ret);
}

/**
 * Get bundle analysis information
 * @param {CloudApp} app
 * @returns {string}
 */
export function get_bundle_analysis(app) {
    let deferred1_0;
    let deferred1_1;
    try {
        _assertClass(app, CloudApp);
        if (app.__wbg_ptr === 0) {
            throw new Error('Attempt to use a moved value');
        }
        const ret = wasm.get_bundle_analysis(app.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * Execute a RECTANGLE command
 * @param {CloudApp} app
 * @param {number} x1
 * @param {number} y1
 * @param {number} x2
 * @param {number} y2
 * @param {string | null} [layer]
 */
export function execute_rectangle_command(app, x1, y1, x2, y2, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len0 = WASM_VECTOR_LEN;
    const ret = wasm.execute_rectangle_command(app.__wbg_ptr, x1, y1, x2, y2, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * WebAssembly entry point
 */
export function main() {
    wasm.main();
}

/**
 * Clear the preview entity
 * @param {CloudApp} app
 */
export function clear_preview(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.clear_preview(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get the current feedback state as JSON
 * @param {CloudApp} app
 * @returns {any}
 */
export function get_feedback_state(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_feedback_state(app.__wbg_ptr);
    return ret;
}

/**
 * Check if lineweight display is enabled
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function is_lineweight_display_enabled(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.is_lineweight_display_enabled(app.__wbg_ptr);
    return ret !== 0;
}

/**
 * Get the current layer for new entities
 * @param {CloudApp} app
 * @returns {string}
 */
export function get_command_layer(app) {
    let deferred1_0;
    let deferred1_1;
    try {
        _assertClass(app, CloudApp);
        if (app.__wbg_ptr === 0) {
            throw new Error('Attempt to use a moved value');
        }
        const ret = wasm.get_command_layer(app.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * Get current lineweight display settings
 * @param {CloudApp} app
 * @returns {any}
 */
export function get_lineweight_settings(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_lineweight_settings(app.__wbg_ptr);
    return ret;
}

/**
 * Cancel the current command
 * @param {CloudApp} app
 */
export function cancel_command(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    wasm.cancel_command(app.__wbg_ptr);
}

/**
 * Start an interactive command by name (e.g., "line", "circle", "arc")
 * Returns the initial prompt for the command
 * @param {CloudApp} app
 * @param {string} command_name
 * @returns {any}
 */
export function start_command(app, command_name) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(command_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.start_command(app.__wbg_ptr, ptr0, len0);
    return ret;
}

/**
 * Fit view to show all content
 * @param {CloudApp} app
 */
export function fit_view(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.fit_view(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Export geometry to a file
 * @param {CloudApp} app
 * @param {string} format
 * @param {string | null} [filename]
 * @returns {Promise<void>}
 */
export function export_geometry(app, format, filename) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(format, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(filename) ? 0 : passStringToWasm0(filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.export_geometry(app.__wbg_ptr, ptr0, len0, ptr1, len1);
    return ret;
}

/**
 * Navigate to previous command in history
 * @param {CloudApp} app
 * @returns {string | undefined}
 */
export function history_previous(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.history_previous(app.__wbg_ptr);
    let v1;
    if (ret[0] !== 0) {
        v1 = getStringFromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    }
    return v1;
}

/**
 * Set lineweight display scale factor (0.5 - 3.0)
 * @param {CloudApp} app
 * @param {number} scale
 */
export function set_lineweight_scale(app, scale) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    wasm.set_lineweight_scale(app.__wbg_ptr, scale);
}

/**
 * Check if redo is available
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function can_redo(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.can_redo(app.__wbg_ptr);
    return ret !== 0;
}

/**
 * Navigate to next command in history
 * @param {CloudApp} app
 * @returns {string | undefined}
 */
export function history_next(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.history_next(app.__wbg_ptr);
    let v1;
    if (ret[0] !== 0) {
        v1 = getStringFromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    }
    return v1;
}

/**
 * Toggle layer visibility
 * @param {CloudApp} app
 * @param {string} layer_name
 */
export function toggle_layer_visibility(app, layer_name) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.toggle_layer_visibility(app.__wbg_ptr, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Undo the last command
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function undo(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.undo(app.__wbg_ptr);
    if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] !== 0;
}

/**
 * Check if undo is available
 * @param {CloudApp} app
 * @returns {boolean}
 */
export function can_undo(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.can_undo(app.__wbg_ptr);
    return ret !== 0;
}

/**
 * Update layer lineweight
 * @param {CloudApp} app
 * @param {string} layer_name
 * @param {number} dxf_value
 */
export function update_layer_lineweight(app, layer_name, dxf_value) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertNum(dxf_value);
    const ret = wasm.update_layer_lineweight(app.__wbg_ptr, ptr0, len0, dxf_value);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Execute a LINE command
 * @param {CloudApp} app
 * @param {number} start_x
 * @param {number} start_y
 * @param {number} end_x
 * @param {number} end_y
 * @param {string | null} [layer]
 */
export function execute_line_command(app, start_x, start_y, end_x, end_y, layer) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len0 = WASM_VECTOR_LEN;
    const ret = wasm.execute_line_command(app.__wbg_ptr, start_x, start_y, end_x, end_y, ptr0, len0);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Reset view to default
 * @param {CloudApp} app
 */
export function reset_view(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.reset_view(app.__wbg_ptr);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Get entities for a specific layer
 * @param {CloudApp} app
 * @param {string} layer_name
 * @returns {any}
 */
export function get_layer_entities(app, layer_name) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.get_layer_entities(app.__wbg_ptr, ptr0, len0);
    return ret;
}

/**
 * Initialize the application with a canvas
 * @param {CloudApp} app
 * @param {HTMLCanvasElement} canvas
 * @returns {Promise<void>}
 */
export function initialize_app(app, canvas) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.initialize_app(app.__wbg_ptr, canvas);
    return ret;
}

/**
 * Handle double-click event for zoom extents (AutoCAD-style)
 * Double-clicking on the canvas will fit the view to show all content
 * @param {CloudApp} app
 * @param {number} x
 * @param {number} y
 */
export function handle_double_click(app, x, y) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.handle_double_click(app.__wbg_ptr, x, y);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

/**
 * Clear all feedback messages
 * @param {CloudApp} app
 */
export function clear_feedback_messages(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    wasm.clear_feedback_messages(app.__wbg_ptr);
}

/**
 * Get the current interactive command state
 * @param {CloudApp} app
 * @returns {any}
 */
export function get_command_state(app) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ret = wasm.get_command_state(app.__wbg_ptr);
    return ret;
}

/**
 * Add a success message to feedback
 * @param {CloudApp} app
 * @param {string} message
 */
export function feedback_success(app, message) {
    _assertClass(app, CloudApp);
    if (app.__wbg_ptr === 0) {
        throw new Error('Attempt to use a moved value');
    }
    const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.feedback_success(app.__wbg_ptr, ptr0, len0);
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}
function wasm_bindgen__convert__closures_____invoke__h42195e2461e56752(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h42195e2461e56752(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h0c4526cb3ba37ce0(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h0c4526cb3ba37ce0(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h5d646e335b3cd148(arg0, arg1) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h5d646e335b3cd148(arg0, arg1);
}

function wasm_bindgen__convert__closures_____invoke__h8d992b91c2547904(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h8d992b91c2547904(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h86c38f1f54b0ba3d(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h86c38f1f54b0ba3d(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h623dc9940f4cd473(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h623dc9940f4cd473(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__he0beffeb50b1b0cf(arg0, arg1, arg2, arg3) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__he0beffeb50b1b0cf(arg0, arg1, arg2, arg3);
}

function wasm_bindgen__convert__closures_____invoke__h61b1c91b2f136076(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h61b1c91b2f136076(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h95d92b2488706c6d(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h95d92b2488706c6d(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__hf0244ae490588fa9(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__hf0244ae490588fa9(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h2c55e1b3661234d1(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h2c55e1b3661234d1(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__h5180a1287e4767a2(arg0, arg1, arg2) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__h5180a1287e4767a2(arg0, arg1, arg2);
}

function wasm_bindgen__convert__closures_____invoke__ha5e8bd47144b23a3(arg0, arg1) {
    _assertNum(arg0);
    _assertNum(arg1);
    const ret = wasm.wasm_bindgen__convert__closures_____invoke__ha5e8bd47144b23a3(arg0, arg1);
    return ret !== 0;
}

function wasm_bindgen__convert__closures_____invoke__hfedbd68baefcde51(arg0, arg1, arg2, arg3) {
    _assertNum(arg0);
    _assertNum(arg1);
    wasm.wasm_bindgen__convert__closures_____invoke__hfedbd68baefcde51(arg0, arg1, arg2, arg3);
}

/**
 * Chroma subsampling format
 * @enum {0 | 1 | 2 | 3}
 */
export const ChromaSampling = Object.freeze({
    /**
     * Both vertically and horizontally subsampled.
     */
    Cs420: 0, "0": "Cs420",
    /**
     * Horizontally subsampled.
     */
    Cs422: 1, "1": "Cs422",
    /**
     * Not subsampled.
     */
    Cs444: 2, "2": "Cs444",
    /**
     * Monochrome.
     */
    Cs400: 3, "3": "Cs400",
});

const __wbindgen_enum_GpuAddressMode = ["clamp-to-edge", "repeat", "mirror-repeat"];

const __wbindgen_enum_GpuBlendFactor = ["zero", "one", "src", "one-minus-src", "src-alpha", "one-minus-src-alpha", "dst", "one-minus-dst", "dst-alpha", "one-minus-dst-alpha", "src-alpha-saturated", "constant", "one-minus-constant", "src1", "one-minus-src1", "src1-alpha", "one-minus-src1-alpha"];

const __wbindgen_enum_GpuBlendOperation = ["add", "subtract", "reverse-subtract", "min", "max"];

const __wbindgen_enum_GpuBufferBindingType = ["uniform", "storage", "read-only-storage"];

const __wbindgen_enum_GpuCanvasAlphaMode = ["opaque", "premultiplied"];

const __wbindgen_enum_GpuCompareFunction = ["never", "less", "equal", "less-equal", "greater", "not-equal", "greater-equal", "always"];

const __wbindgen_enum_GpuCullMode = ["none", "front", "back"];

const __wbindgen_enum_GpuDeviceLostReason = ["unknown", "destroyed"];

const __wbindgen_enum_GpuErrorFilter = ["validation", "out-of-memory", "internal"];

const __wbindgen_enum_GpuFilterMode = ["nearest", "linear"];

const __wbindgen_enum_GpuFrontFace = ["ccw", "cw"];

const __wbindgen_enum_GpuIndexFormat = ["uint16", "uint32"];

const __wbindgen_enum_GpuLoadOp = ["load", "clear"];

const __wbindgen_enum_GpuMipmapFilterMode = ["nearest", "linear"];

const __wbindgen_enum_GpuPowerPreference = ["low-power", "high-performance"];

const __wbindgen_enum_GpuPrimitiveTopology = ["point-list", "line-list", "line-strip", "triangle-list", "triangle-strip"];

const __wbindgen_enum_GpuQueryType = ["occlusion", "timestamp"];

const __wbindgen_enum_GpuSamplerBindingType = ["filtering", "non-filtering", "comparison"];

const __wbindgen_enum_GpuStencilOperation = ["keep", "zero", "replace", "invert", "increment-clamp", "decrement-clamp", "increment-wrap", "decrement-wrap"];

const __wbindgen_enum_GpuStorageTextureAccess = ["write-only", "read-only", "read-write"];

const __wbindgen_enum_GpuStoreOp = ["store", "discard"];

const __wbindgen_enum_GpuTextureAspect = ["all", "stencil-only", "depth-only"];

const __wbindgen_enum_GpuTextureDimension = ["1d", "2d", "3d"];

const __wbindgen_enum_GpuTextureFormat = ["r8unorm", "r8snorm", "r8uint", "r8sint", "r16uint", "r16sint", "r16float", "rg8unorm", "rg8snorm", "rg8uint", "rg8sint", "r32uint", "r32sint", "r32float", "rg16uint", "rg16sint", "rg16float", "rgba8unorm", "rgba8unorm-srgb", "rgba8snorm", "rgba8uint", "rgba8sint", "bgra8unorm", "bgra8unorm-srgb", "rgb9e5ufloat", "rgb10a2uint", "rgb10a2unorm", "rg11b10ufloat", "rg32uint", "rg32sint", "rg32float", "rgba16uint", "rgba16sint", "rgba16float", "rgba32uint", "rgba32sint", "rgba32float", "stencil8", "depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float", "depth32float-stencil8", "bc1-rgba-unorm", "bc1-rgba-unorm-srgb", "bc2-rgba-unorm", "bc2-rgba-unorm-srgb", "bc3-rgba-unorm", "bc3-rgba-unorm-srgb", "bc4-r-unorm", "bc4-r-snorm", "bc5-rg-unorm", "bc5-rg-snorm", "bc6h-rgb-ufloat", "bc6h-rgb-float", "bc7-rgba-unorm", "bc7-rgba-unorm-srgb", "etc2-rgb8unorm", "etc2-rgb8unorm-srgb", "etc2-rgb8a1unorm", "etc2-rgb8a1unorm-srgb", "etc2-rgba8unorm", "etc2-rgba8unorm-srgb", "eac-r11unorm", "eac-r11snorm", "eac-rg11unorm", "eac-rg11snorm", "astc-4x4-unorm", "astc-4x4-unorm-srgb", "astc-5x4-unorm", "astc-5x4-unorm-srgb", "astc-5x5-unorm", "astc-5x5-unorm-srgb", "astc-6x5-unorm", "astc-6x5-unorm-srgb", "astc-6x6-unorm", "astc-6x6-unorm-srgb", "astc-8x5-unorm", "astc-8x5-unorm-srgb", "astc-8x6-unorm", "astc-8x6-unorm-srgb", "astc-8x8-unorm", "astc-8x8-unorm-srgb", "astc-10x5-unorm", "astc-10x5-unorm-srgb", "astc-10x6-unorm", "astc-10x6-unorm-srgb", "astc-10x8-unorm", "astc-10x8-unorm-srgb", "astc-10x10-unorm", "astc-10x10-unorm-srgb", "astc-12x10-unorm", "astc-12x10-unorm-srgb", "astc-12x12-unorm", "astc-12x12-unorm-srgb"];

const __wbindgen_enum_GpuTextureSampleType = ["float", "unfilterable-float", "depth", "sint", "uint"];

const __wbindgen_enum_GpuTextureViewDimension = ["1d", "2d", "2d-array", "cube", "cube-array", "3d"];

const __wbindgen_enum_GpuVertexFormat = ["uint8", "uint8x2", "uint8x4", "sint8", "sint8x2", "sint8x4", "unorm8", "unorm8x2", "unorm8x4", "snorm8", "snorm8x2", "snorm8x4", "uint16", "uint16x2", "uint16x4", "sint16", "sint16x2", "sint16x4", "unorm16", "unorm16x2", "unorm16x4", "snorm16", "snorm16x2", "snorm16x4", "float16", "float16x2", "float16x4", "float32", "float32x2", "float32x3", "float32x4", "uint32", "uint32x2", "uint32x3", "uint32x4", "sint32", "sint32x2", "sint32x3", "sint32x4", "unorm10-10-10-2", "unorm8x4-bgra"];

const __wbindgen_enum_GpuVertexStepMode = ["vertex", "instance"];

const __wbindgen_enum_ResizeObserverBoxOptions = ["border-box", "content-box", "device-pixel-content-box"];

const __wbindgen_enum_VisibilityState = ["hidden", "visible"];

const CloudAppFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_cloudapp_free(ptr >>> 0, 1));
/**
 * Main WebAssembly cloud application
 */
export class CloudApp {

    constructor() {
        throw new Error('cannot invoke `new` directly');
    }

    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(CloudApp.prototype);
        obj.__wbg_ptr = ptr;
        CloudAppFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }

    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        CloudAppFinalization.unregister(this);
        return ptr;
    }

    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_cloudapp_free(ptr, 0);
    }
    /**
     * Get all layers with their properties
     * @returns {any}
     */
    get_layers() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_layers(this.__wbg_ptr);
        return ret;
    }
    /**
     * Initialize the application with a canvas element
     * @param {HTMLCanvasElement} canvas
     * @returns {Promise<void>}
     */
    initialize(canvas) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_initialize(this.__wbg_ptr, canvas);
        return ret;
    }
    /**
     * Reset view to default (fit to content)
     */
    reset_view() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_reset_view(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Zoom to a specific window/region defined by two corner points
     * This implements AutoCAD's ZOOM WINDOW command
     * @param {number} x1
     * @param {number} y1
     * @param {number} x2
     * @param {number} y2
     */
    zoom_window(x1, y1, x2, y2) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_zoom_window(this.__wbg_ptr, x1, y1, x2, y2);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle application errors
     * @param {string} error_type
     * @param {string} message
     */
    handle_error(error_type, message) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(error_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_handle_error(this.__wbg_ptr, ptr0, len0, ptr1, len1);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Navigate to next command in history
     * @returns {string | undefined}
     */
    history_next() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_history_next(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getStringFromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * Load a feature module on demand
     * @param {string} feature_name
     * @returns {Promise<void>}
     */
    load_feature(feature_name) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(feature_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_load_feature(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Zoom to fit all entities in the view (Zoom Extents command)
     * This is the programmatic equivalent of AutoCAD's ZOOM EXTENTS command
     */
    zoom_extents() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_zoom_extents(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Clear the preview entity
     */
    clear_preview() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_clear_preview(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Add an info message to feedback
     * @param {string} message
     */
    feedback_info(message) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.cloudapp_feedback_info(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Get current application state for UI
     * @returns {any}
     */
    get_app_state() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_app_state(this.__wbg_ptr);
        return ret;
    }
    /**
     * Parse and execute a command string from the UI
     * Returns a JSON object with the result
     * @param {string} input
     * @returns {any}
     */
    parse_command(input) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(input, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_parse_command(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Start an interactive command by name
     * @param {string} command_name
     * @returns {any}
     */
    start_command(command_name) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(command_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_start_command(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Zoom to previous view (like AutoCAD's ZOOM PREVIOUS)
     * Note: This requires view history tracking which is not yet implemented
     */
    zoom_previous() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_zoom_previous(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Cancel the current command
     */
    cancel_command() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        wasm.cloudapp_cancel_command(this.__wbg_ptr);
    }
    /**
     * Add an error message to feedback
     * @param {string} message
     */
    feedback_error(message) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.cloudapp_feedback_error(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Update preview entity position (for rubber-band effect)
     * @param {number} screen_x
     * @param {number} screen_y
     */
    update_preview(screen_x, screen_y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_update_preview(this.__wbg_ptr, screen_x, screen_y);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Export current geometry to file
     * @param {string} format
     * @param {string | null} [filename]
     * @returns {Promise<void>}
     */
    export_geometry(format, filename) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(format, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        var ptr1 = isLikeNone(filename) ? 0 : passStringToWasm0(filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_export_geometry(this.__wbg_ptr, ptr0, len0, ptr1, len1);
        return ret;
    }
    /**
     * Add a success message to feedback
     * @param {string} message
     */
    feedback_success(message) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.cloudapp_feedback_success(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Add a warning message to feedback
     * @param {string} message
     */
    feedback_warning(message) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(message, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.cloudapp_feedback_warning(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Navigate to previous command in history
     * @returns {string | undefined}
     */
    history_previous() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_history_previous(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getStringFromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * Measure distance between two points (like AutoCAD's DIST command)
     * Returns measurement result as JsValue
     * @param {number} x1
     * @param {number} y1
     * @param {number} x2
     * @param {number} y2
     * @returns {any}
     */
    measure_distance(x1, y1, x2, y2) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_measure_distance(this.__wbg_ptr, x1, y1, x2, y2);
        return ret;
    }
    /**
     * Get the current layer for new entities
     * @returns {string}
     */
    get_command_layer() {
        let deferred1_0;
        let deferred1_1;
        try {
            if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
            _assertNum(this.__wbg_ptr);
            const ret = wasm.cloudapp_get_command_layer(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Get the current interactive command state
     * @returns {any}
     */
    get_command_state() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_command_state(this.__wbg_ptr);
        return ret;
    }
    /**
     * Get geometry information (entity count, bounds, etc.)
     * @returns {any}
     */
    get_geometry_info() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_geometry_info(this.__wbg_ptr);
        return ret;
    }
    /**
     * Handle left mouse click for entity selection
     * This is the main entry point for click-to-select functionality
     * @param {number} screen_x
     * @param {number} screen_y
     * @returns {any}
     */
    handle_left_click(screen_x, screen_y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_handle_left_click(this.__wbg_ptr, screen_x, screen_y);
        return ret;
    }
    /**
     * Set the current layer for new entities
     * @param {string} layer
     */
    set_command_layer(layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.cloudapp_set_command_layer(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * Toggle layer lock status (optimized zero-copy version)
     * @param {string} layer_name
     */
    toggle_layer_lock(layer_name) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_toggle_layer_lock(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Get the current command prompt
     * @returns {string}
     */
    get_command_prompt() {
        let deferred1_0;
        let deferred1_1;
        try {
            if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
            _assertNum(this.__wbg_ptr);
            const ret = wasm.cloudapp_get_command_prompt(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Get supported export formats
     * @returns {string[]}
     */
    get_export_formats() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_export_formats(this.__wbg_ptr);
        var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * Get the current feedback state as JSON
     * @returns {any}
     */
    get_feedback_state() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_feedback_state(this.__wbg_ptr);
        return ret;
    }
    /**
     * Get entities for a specific layer
     * @param {string} layer_name
     * @returns {any}
     */
    get_layer_entities(layer_name) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_get_layer_entities(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Handle mouse events with pan support
     * @param {string} event_type
     * @param {number} x
     * @param {number} y
     * @param {number | null} [button]
     */
    handle_mouse_event(event_type, x, y, button) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(event_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        if (!isLikeNone(button)) {
            _assertNum(button);
        }
        const ret = wasm.cloudapp_handle_mouse_event(this.__wbg_ptr, ptr0, len0, x, y, isLikeNone(button) ? 0x100000001 : (button) >>> 0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle mouse wheel events for zooming
     * @param {number} x
     * @param {number} y
     * @param {number} delta_y
     */
    handle_wheel_event(x, y, delta_y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_handle_wheel_event(this.__wbg_ptr, x, y, delta_y);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Update the color of a layer
     * @param {string} layer_name
     * @param {number} r
     * @param {number} g
     * @param {number} b
     * @param {number} a
     */
    update_layer_color(layer_name, r, g, b, a) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        _assertNum(r);
        _assertNum(g);
        _assertNum(b);
        _assertNum(a);
        const ret = wasm.cloudapp_update_layer_color(this.__wbg_ptr, ptr0, len0, r, g, b, a);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Execute an ARC command
     * center_x, center_y: center point coordinates
     * radius: arc radius
     * start_angle, end_angle: angles in radians
     * layer: layer name (optional, defaults to "0")
     * @param {number} center_x
     * @param {number} center_y
     * @param {number} radius
     * @param {number} start_angle
     * @param {number} end_angle
     * @param {string | null} [layer]
     */
    execute_arc_command(center_x, center_y, radius, start_angle, end_angle, layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_execute_arc_command(this.__wbg_ptr, center_x, center_y, radius, start_angle, end_angle, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Get bundle optimization analysis
     * @returns {string}
     */
    get_bundle_analysis() {
        let deferred1_0;
        let deferred1_1;
        try {
            if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
            _assertNum(this.__wbg_ptr);
            const ret = wasm.cloudapp_get_bundle_analysis(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Get command history
     * @param {number} count
     * @returns {any}
     */
    get_command_history(count) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(count);
        const ret = wasm.cloudapp_get_command_history(this.__wbg_ptr, count);
        return ret;
    }
    /**
     * Get current responsive design info
     * @returns {string}
     */
    get_responsive_info() {
        let deferred1_0;
        let deferred1_1;
        try {
            if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
            _assertNum(this.__wbg_ptr);
            const ret = wasm.cloudapp_get_responsive_info(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Handle double-click event for zoom extents
     * This implements AutoCAD-style behavior where double-clicking fits the view to all content
     * @param {number} _x
     * @param {number} _y
     */
    handle_double_click(_x, _y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_handle_double_click(this.__wbg_ptr, _x, _y);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Execute a LINE command
     * start_x, start_y: starting point coordinates
     * end_x, end_y: ending point coordinates
     * layer: layer name (optional, defaults to "0")
     * @param {number} start_x
     * @param {number} start_y
     * @param {number} end_x
     * @param {number} end_y
     * @param {string | null} [layer]
     */
    execute_line_command(start_x, start_y, end_x, end_y, layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_execute_line_command(this.__wbg_ptr, start_x, start_y, end_x, end_y, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Get current lineweight scale
     * @returns {number}
     */
    get_lineweight_scale() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_lineweight_scale(this.__wbg_ptr);
        return ret;
    }
    /**
     * Get redo description
     * @returns {string | undefined}
     */
    get_redo_description() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_redo_description(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getStringFromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * Get undo description
     * @returns {string | undefined}
     */
    get_undo_description() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_undo_description(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getStringFromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        }
        return v1;
    }
    /**
     * Handle a click event during interactive command input
     * @param {number} screen_x
     * @param {number} screen_y
     * @returns {any}
     */
    handle_command_click(screen_x, screen_y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_handle_command_click(this.__wbg_ptr, screen_x, screen_y);
        return ret;
    }
    /**
     * Apply runtime optimizations
     */
    optimize_performance() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        wasm.cloudapp_optimize_performance(this.__wbg_ptr);
    }
    /**
     * Set lineweight display scale factor (0.5 - 3.0)
     * @param {number} scale
     */
    set_lineweight_scale(scale) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        wasm.cloudapp_set_lineweight_scale(this.__wbg_ptr, scale);
    }
    /**
     * Set verbose feedback mode
     * @param {boolean} verbose
     */
    set_verbose_feedback(verbose) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertBoolean(verbose);
        wasm.cloudapp_set_verbose_feedback(this.__wbg_ptr, verbose);
    }
    /**
     * Get recent feedback messages
     * @param {number} count
     * @returns {any}
     */
    get_feedback_messages(count) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(count);
        const ret = wasm.cloudapp_get_feedback_messages(this.__wbg_ptr, count);
        return ret;
    }
    /**
     * Handle keyboard events
     * @param {string} event_type
     * @param {string} key
     */
    handle_keyboard_event(event_type, key) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(event_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_handle_keyboard_event(this.__wbg_ptr, ptr0, len0, ptr1, len1);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Setup offline support
     * @returns {Promise<void>}
     */
    setup_offline_support() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_setup_offline_support(this.__wbg_ptr);
        return ret;
    }
    /**
     * Execute a CIRCLE command
     * center_x, center_y: center point coordinates
     * radius: circle radius
     * layer: layer name (optional, defaults to "0")
     * @param {number} center_x
     * @param {number} center_y
     * @param {number} radius
     * @param {string | null} [layer]
     */
    execute_circle_command(center_x, center_y, radius, layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_execute_circle_command(this.__wbg_ptr, center_x, center_y, radius, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Check if a command is in progress
     * @returns {boolean}
     */
    is_command_in_progress() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_is_command_in_progress(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Select entity at a given world coordinate point
     * Returns selection result as JsValue
     * @param {number} world_x
     * @param {number} world_y
     * @returns {any}
     */
    select_entity_at_point(world_x, world_y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_select_entity_at_point(this.__wbg_ptr, world_x, world_y);
        return ret;
    }
    /**
     * Clear all feedback messages
     */
    clear_feedback_messages() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        wasm.cloudapp_clear_feedback_messages(this.__wbg_ptr);
    }
    /**
     * Get current lineweight display settings as JSON
     * @returns {any}
     */
    get_lineweight_settings() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_get_lineweight_settings(this.__wbg_ptr);
        return ret;
    }
    /**
     * Toggle layer visibility (optimized zero-copy version)
     * @param {string} layer_name
     */
    toggle_layer_visibility(layer_name) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_toggle_layer_visibility(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Update the lineweight of a layer
     * dxf_value: DXF lineweight enum value (-3=Default, -2=ByBlock, -1=ByLayer, 0-211=mm*100)
     * @param {string} layer_name
     * @param {number} dxf_value
     */
    update_layer_lineweight(layer_name, dxf_value) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(layer_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        _assertNum(dxf_value);
        const ret = wasm.cloudapp_update_layer_lineweight(this.__wbg_ptr, ptr0, len0, dxf_value);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Execute a POLYLINE command
     * @param {string} points_json
     * @param {boolean} closed
     * @param {string | null} [layer]
     */
    execute_polyline_command(points_json, closed, layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passStringToWasm0(points_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        _assertBoolean(closed);
        var ptr1 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_execute_polyline_command(this.__wbg_ptr, ptr0, len0, closed, ptr1, len1);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle mouse up event for viewport interaction
     * @param {number} _button
     */
    handle_mouse_up_viewport(_button) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(_button);
        const ret = wasm.cloudapp_handle_mouse_up_viewport(this.__wbg_ptr, _button);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle responsive design changes
     */
    handle_responsive_change() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_handle_responsive_change(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Execute a RECTANGLE command
     * @param {number} x1
     * @param {number} y1
     * @param {number} x2
     * @param {number} y2
     * @param {string | null} [layer]
     */
    execute_rectangle_command(x1, y1, x2, y2, layer) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        var ptr0 = isLikeNone(layer) ? 0 : passStringToWasm0(layer, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_execute_rectangle_command(this.__wbg_ptr, x1, y1, x2, y2, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Toggle lineweight display mode
     * Returns the new enabled state
     * @returns {boolean}
     */
    toggle_lineweight_display() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_toggle_lineweight_display(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Handle mouse down event for viewport interaction
     * @param {number} button
     * @param {number} _x
     * @param {number} _y
     */
    handle_mouse_down_viewport(button, _x, _y) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(button);
        const ret = wasm.cloudapp_handle_mouse_down_viewport(this.__wbg_ptr, button, _x, _y);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle mouse move event for viewport interaction
     * @param {number} _x
     * @param {number} _y
     * @param {number} buttons
     */
    handle_mouse_move_viewport(_x, _y, buttons) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(buttons);
        const ret = wasm.cloudapp_handle_mouse_move_viewport(this.__wbg_ptr, _x, _y, buttons);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Check if lineweight display is enabled
     * @returns {boolean}
     */
    is_lineweight_display_enabled() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_is_lineweight_display_enabled(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {CloudApp}
     */
    static new() {
        const ret = wasm.cloudapp_new();
        return CloudApp.__wrap(ret);
    }
    /**
     * Handle pan operation
     * @param {number} dx
     * @param {number} dy
     */
    pan(dx, dy) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_pan(this.__wbg_ptr, dx, dy);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Redo the last undone command
     * @returns {boolean}
     */
    redo() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_redo(this.__wbg_ptr);
        if (ret[2]) {
            throw takeFromExternrefTable0(ret[1]);
        }
        return ret[0] !== 0;
    }
    /**
     * Undo the last command
     * @returns {boolean}
     */
    undo() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_undo(this.__wbg_ptr);
        if (ret[2]) {
            throw takeFromExternrefTable0(ret[1]);
        }
        return ret[0] !== 0;
    }
    /**
     * Zoom by a factor (e.g., 1.2 to zoom in, 0.8 to zoom out)
     * @param {number} factor
     */
    zoom(factor) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_zoom(this.__wbg_ptr, factor);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Regenerate the display (like AutoCAD's REGEN command)
     *
     * This command forces a complete regeneration of the display:
     * - Rebuilds all geometry buffers
     * - Recalculates spatial index
     * - Resets view transform to fit all content
     * - Clears any cached render data
     *
     * Use this when:
     * - Graphics appear corrupted or missing after extreme zoom
     * - Display needs to be refreshed after zoom limits are reached
     * - Performance issues due to stale cached data
     */
    regen() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_regen(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Render the current frame
     */
    render() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_render(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle window resize
     * @param {number} width
     * @param {number} height
     */
    resize(width, height) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        _assertNum(width);
        _assertNum(height);
        const ret = wasm.cloudapp_resize(this.__wbg_ptr, width, height);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Check if redo is available
     * @returns {boolean}
     */
    can_redo() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_can_redo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Check if undo is available
     * @returns {boolean}
     */
    can_undo() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_can_undo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Fit view to show all content
     */
    fit_view() {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ret = wasm.cloudapp_fit_view(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * Handle file upload from web interface
     * @param {Uint8Array} file_data
     * @param {string} filename
     * @returns {Promise<void>}
     */
    load_file(file_data, filename) {
        if (this.__wbg_ptr == 0) throw new Error('Attempt to use a moved value');
        _assertNum(this.__wbg_ptr);
        const ptr0 = passArray8ToWasm0(file_data, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passStringToWasm0(filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        const ret = wasm.cloudapp_load_file(this.__wbg_ptr, ptr0, len0, ptr1, len1);
        return ret;
    }
}
if (Symbol.dispose) CloudApp.prototype[Symbol.dispose] = CloudApp.prototype.free;

const EXPECTED_RESPONSE_TYPES = new Set(['basic', 'cors', 'default']);

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);

            } catch (e) {
                const validResponse = module.ok && EXPECTED_RESPONSE_TYPES.has(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else {
                    throw e;
                }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);

    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };

        } else {
            return instance;
        }
    }
}

function __wbg_get_imports() {
    const imports = {};
    imports.wbg = {};
    imports.wbg.__wbg_Error_e83987f665cf5504 = function() { return logError(function (arg0, arg1) {
        const ret = Error(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_Window_6419f7513544dd0b = function() { return logError(function (arg0) {
        const ret = arg0.Window;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_Window_d1bf622f71ff0629 = function() { return logError(function (arg0) {
        const ret = arg0.Window;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_WorkerGlobalScope_147f18e856464ee4 = function() { return logError(function (arg0) {
        const ret = arg0.WorkerGlobalScope;
        return ret;
    }, arguments) };
    imports.wbg.__wbg___wbindgen_boolean_get_6d5a1ee65bab5f68 = function(arg0) {
        const v = arg0;
        const ret = typeof(v) === 'boolean' ? v : undefined;
        if (!isLikeNone(ret)) {
            _assertBoolean(ret);
        }
        return isLikeNone(ret) ? 0xFFFFFF : ret ? 1 : 0;
    };
    imports.wbg.__wbg___wbindgen_debug_string_df47ffb5e35e6763 = function(arg0, arg1) {
        const ret = debugString(arg1);
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg___wbindgen_is_function_ee8a6c5833c90377 = function(arg0) {
        const ret = typeof(arg0) === 'function';
        _assertBoolean(ret);
        return ret;
    };
    imports.wbg.__wbg___wbindgen_is_null_5e69f72e906cc57c = function(arg0) {
        const ret = arg0 === null;
        _assertBoolean(ret);
        return ret;
    };
    imports.wbg.__wbg___wbindgen_is_object_c818261d21f283a4 = function(arg0) {
        const val = arg0;
        const ret = typeof(val) === 'object' && val !== null;
        _assertBoolean(ret);
        return ret;
    };
    imports.wbg.__wbg___wbindgen_is_string_fbb76cb2940daafd = function(arg0) {
        const ret = typeof(arg0) === 'string';
        _assertBoolean(ret);
        return ret;
    };
    imports.wbg.__wbg___wbindgen_is_undefined_2d472862bd29a478 = function(arg0) {
        const ret = arg0 === undefined;
        _assertBoolean(ret);
        return ret;
    };
    imports.wbg.__wbg___wbindgen_number_get_a20bf9b85341449d = function(arg0, arg1) {
        const obj = arg1;
        const ret = typeof(obj) === 'number' ? obj : undefined;
        if (!isLikeNone(ret)) {
            _assertNum(ret);
        }
        getDataViewMemory0().setFloat64(arg0 + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, !isLikeNone(ret), true);
    };
    imports.wbg.__wbg___wbindgen_string_get_e4f06c90489ad01b = function(arg0, arg1) {
        const obj = arg1;
        const ret = typeof(obj) === 'string' ? obj : undefined;
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg___wbindgen_throw_b855445ff6a94295 = function(arg0, arg1) {
        throw new Error(getStringFromWasm0(arg0, arg1));
    };
    imports.wbg.__wbg__wbg_cb_unref_2454a539ea5790d9 = function() { return logError(function (arg0) {
        arg0._wbg_cb_unref();
    }, arguments) };
    imports.wbg.__wbg_abort_e7eb059f72f9ed0c = function() { return logError(function (arg0) {
        arg0.abort();
    }, arguments) };
    imports.wbg.__wbg_activeElement_acfd089919b80462 = function() { return logError(function (arg0) {
        const ret = arg0.activeElement;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_activeTexture_48c9bc28acaaa54d = function() { return logError(function (arg0, arg1) {
        arg0.activeTexture(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_activeTexture_f84308a5d2b7001d = function() { return logError(function (arg0, arg1) {
        arg0.activeTexture(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_addEventListener_7a418931447b2eae = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.addEventListener(getStringFromWasm0(arg1, arg2), arg3);
    }, arguments) };
    imports.wbg.__wbg_addListener_029c755bf48901cb = function() { return handleError(function (arg0, arg1) {
        arg0.addListener(arg1);
    }, arguments) };
    imports.wbg.__wbg_add_f301507622f86025 = function() { return handleError(function (arg0, arg1, arg2) {
        arg0.add(getStringFromWasm0(arg1, arg2));
    }, arguments) };
    imports.wbg.__wbg_alert_d3cd45b8012d46c7 = function() { return handleError(function (arg0, arg1, arg2) {
        arg0.alert(getStringFromWasm0(arg1, arg2));
    }, arguments) };
    imports.wbg.__wbg_altKey_1afb1a12d93938b0 = function() { return logError(function (arg0) {
        const ret = arg0.altKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_altKey_ab1e889cd83cf088 = function() { return logError(function (arg0) {
        const ret = arg0.altKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_animate_6ec571f163cf6f8d = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.animate(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_appendChild_aec7a8a4bd6cac61 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.appendChild(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_apply_8feec4e16df2d35b = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = Reflect.apply(arg0, arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_attachShader_28ab04bfd0eeb19d = function() { return logError(function (arg0, arg1, arg2) {
        arg0.attachShader(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_attachShader_4729f6e4e28e3c47 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.attachShader(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_beginComputePass_d1fdb8126d3023c7 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.beginComputePass(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_beginQuery_ccc76ccf2ccd9ccc = function() { return logError(function (arg0, arg1, arg2) {
        arg0.beginQuery(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_beginRenderPass_5959b1e03e4f545c = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.beginRenderPass(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_bindAttribLocation_d241d5fdbd2a907d = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.bindAttribLocation(arg1, arg2 >>> 0, getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_bindAttribLocation_ed9d055ead138530 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.bindAttribLocation(arg1, arg2 >>> 0, getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_bindBufferRange_f2c002ddc1b608b3 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.bindBufferRange(arg1 >>> 0, arg2 >>> 0, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_bindBuffer_3c6f3ecc1a210ca3 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindBuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindBuffer_54099db8f6d4b751 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindBuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindFramebuffer_847f466d072551ab = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindFramebuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindFramebuffer_eb3e6fea2b8637eb = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindFramebuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindRenderbuffer_6d55f6b17a2a967a = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindRenderbuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindRenderbuffer_eb5e3187145178db = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindRenderbuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindSampler_1cb7b3a2885d276f = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindSampler(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindTexture_ada4abace31e0749 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindTexture(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindTexture_d9b13673706adf9e = function() { return logError(function (arg0, arg1, arg2) {
        arg0.bindTexture(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_bindVertexArrayOES_86f8b49c99908d4a = function() { return logError(function (arg0, arg1) {
        arg0.bindVertexArrayOES(arg1);
    }, arguments) };
    imports.wbg.__wbg_bindVertexArray_c061c24c9d2fbfef = function() { return logError(function (arg0, arg1) {
        arg0.bindVertexArray(arg1);
    }, arguments) };
    imports.wbg.__wbg_blendColor_830b177f91f5b66c = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.blendColor(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_blendColor_ab7332931c2b98b6 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.blendColor(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_blendEquationSeparate_30f938178b4bf4ea = function() { return logError(function (arg0, arg1, arg2) {
        arg0.blendEquationSeparate(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendEquationSeparate_8fd8b8c2468c0d49 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.blendEquationSeparate(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendEquation_61323fac068c262a = function() { return logError(function (arg0, arg1) {
        arg0.blendEquation(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendEquation_c68981c980be4afd = function() { return logError(function (arg0, arg1) {
        arg0.blendEquation(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendFuncSeparate_01e331a4feaf2532 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.blendFuncSeparate(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendFuncSeparate_efd2b4ec166727db = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.blendFuncSeparate(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendFunc_328efc81a0f974bb = function() { return logError(function (arg0, arg1, arg2) {
        arg0.blendFunc(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blendFunc_36124869ea5b36ae = function() { return logError(function (arg0, arg1, arg2) {
        arg0.blendFunc(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blitFramebuffer_574724ebc0e9dba2 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10) {
        arg0.blitFramebuffer(arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_blockSize_f20a7ec2c5bcce10 = function() { return logError(function (arg0) {
        const ret = arg0.blockSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_body_8c26b54829a0c4cb = function() { return logError(function (arg0) {
        const ret = arg0.body;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_bufferData_121b54242e0dabb1 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferData(arg1 >>> 0, arg2, arg3 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_bufferData_1329113d7f9c3d31 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferData(arg1 >>> 0, arg2, arg3 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_bufferData_6c7fa43be0e969d6 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferData(arg1 >>> 0, arg2, arg3 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_bufferData_feaec5796a30f045 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferData(arg1 >>> 0, arg2, arg3 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_bufferSubData_0ed75aa014fd4a8e = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferSubData(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_bufferSubData_bfe2e84c28181595 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.bufferSubData(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_buffer_ccc4520b36d3ccf4 = function() { return logError(function (arg0) {
        const ret = arg0.buffer;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_button_cd095d6d829d3270 = function() { return logError(function (arg0) {
        const ret = arg0.button;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_buttons_d85fdbc554f20017 = function() { return logError(function (arg0) {
        const ret = arg0.buttons;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_call_525440f72fbfc0ea = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.call(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_call_e762c39fa8ea36bf = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.call(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_cancelAnimationFrame_f6c090ea700b5a50 = function() { return handleError(function (arg0, arg1) {
        arg0.cancelAnimationFrame(arg1);
    }, arguments) };
    imports.wbg.__wbg_cancelIdleCallback_415499de61339350 = function() { return logError(function (arg0, arg1) {
        arg0.cancelIdleCallback(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_cancel_09c394f0894744eb = function() { return logError(function (arg0) {
        arg0.cancel();
    }, arguments) };
    imports.wbg.__wbg_catch_943836faa5d29bfb = function() { return logError(function (arg0, arg1) {
        const ret = arg0.catch(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_classList_ccf51ec11aa444f9 = function() { return logError(function (arg0) {
        const ret = arg0.classList;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_clearBuffer_2b0a3c8ac8b1cdab = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.clearBuffer(arg1, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_clearBuffer_d734bcb0f4fad3c6 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.clearBuffer(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_clearBufferfv_d7773a0afec7e8ef = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.clearBufferfv(arg1 >>> 0, arg2, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_clearBufferiv_928ee463ac5fdfcf = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.clearBufferiv(arg1 >>> 0, arg2, getArrayI32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_clearBufferuiv_e912f08d62aa5b35 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.clearBufferuiv(arg1 >>> 0, arg2, getArrayU32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_clearDepth_4385ab8a9a81eef8 = function() { return logError(function (arg0, arg1) {
        arg0.clearDepth(arg1);
    }, arguments) };
    imports.wbg.__wbg_clearDepth_ec8ce4f84ad7f27a = function() { return logError(function (arg0, arg1) {
        arg0.clearDepth(arg1);
    }, arguments) };
    imports.wbg.__wbg_clearStencil_96de33c700880413 = function() { return logError(function (arg0, arg1) {
        arg0.clearStencil(arg1);
    }, arguments) };
    imports.wbg.__wbg_clearStencil_fe0fe187c10f40b9 = function() { return logError(function (arg0, arg1) {
        arg0.clearStencil(arg1);
    }, arguments) };
    imports.wbg.__wbg_clearTimeout_99edecf7ee56fb93 = function() { return logError(function (arg0, arg1) {
        arg0.clearTimeout(arg1);
    }, arguments) };
    imports.wbg.__wbg_clear_21e859b27ff741c4 = function() { return logError(function (arg0, arg1) {
        arg0.clear(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_clear_bd1d14ac12f3d45d = function() { return logError(function (arg0, arg1) {
        arg0.clear(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_clear_cb2a4a548aeda3df = function() { return handleError(function (arg0) {
        arg0.clear();
    }, arguments) };
    imports.wbg.__wbg_click_b7f7dcb2842a8754 = function() { return logError(function (arg0) {
        arg0.click();
    }, arguments) };
    imports.wbg.__wbg_clientWaitSync_cbb2d1abbd1aa9ec = function() { return logError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.clientWaitSync(arg1, arg2 >>> 0, arg3 >>> 0);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_clientX_97c1ab5b7abf71d4 = function() { return logError(function (arg0) {
        const ret = arg0.clientX;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_clientY_d0eab302753c17d9 = function() { return logError(function (arg0) {
        const ret = arg0.clientY;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_close_462d6d95a9f53a1d = function() { return logError(function (arg0) {
        arg0.close();
    }, arguments) };
    imports.wbg.__wbg_code_08c1919c85e18f9d = function() { return logError(function (arg0, arg1) {
        const ret = arg1.code;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_colorMask_27f4ed2cabe913b5 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.colorMask(arg1 !== 0, arg2 !== 0, arg3 !== 0, arg4 !== 0);
    }, arguments) };
    imports.wbg.__wbg_colorMask_ac1f3bfc9431295b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.colorMask(arg1 !== 0, arg2 !== 0, arg3 !== 0, arg4 !== 0);
    }, arguments) };
    imports.wbg.__wbg_compileShader_8be7809a35b5b8d1 = function() { return logError(function (arg0, arg1) {
        arg0.compileShader(arg1);
    }, arguments) };
    imports.wbg.__wbg_compileShader_b6b9c3922553e2b5 = function() { return logError(function (arg0, arg1) {
        arg0.compileShader(arg1);
    }, arguments) };
    imports.wbg.__wbg_compressedTexSubImage2D_afc2fb9a88018b70 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8) {
        arg0.compressedTexSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8);
    }, arguments) };
    imports.wbg.__wbg_compressedTexSubImage2D_b785e85a8caee33a = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8) {
        arg0.compressedTexSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8);
    }, arguments) };
    imports.wbg.__wbg_compressedTexSubImage2D_f295710f982737fb = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.compressedTexSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8, arg9);
    }, arguments) };
    imports.wbg.__wbg_compressedTexSubImage3D_a595f0275a82afcb = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.compressedTexSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10, arg11);
    }, arguments) };
    imports.wbg.__wbg_compressedTexSubImage3D_af3765a1dfecece2 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10) {
        arg0.compressedTexSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10);
    }, arguments) };
    imports.wbg.__wbg_configure_8d74ee79dc392b1f = function() { return handleError(function (arg0, arg1) {
        arg0.configure(arg1);
    }, arguments) };
    imports.wbg.__wbg_construct_7c20558959139eb1 = function() { return handleError(function (arg0, arg1) {
        const ret = Reflect.construct(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_contains_6002f366d5ee0625 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.contains(arg1);
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_contentRect_26af16e75cc97c65 = function() { return logError(function (arg0) {
        const ret = arg0.contentRect;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_copyBufferSubData_5f31464e190aebd5 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.copyBufferSubData(arg1 >>> 0, arg2 >>> 0, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_copyBufferToBuffer_8391faedae7bae2d = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_copyBufferToBuffer_db1c4fd94fdfa9a8 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_copyBufferToTexture_c4bc464c7af9eb3d = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.copyBufferToTexture(arg1, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_copyExternalImageToTexture_41327f54ff2be5fb = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.copyExternalImageToTexture(arg1, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_copyTexSubImage2D_45c927b52a99f4b9 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8) {
        arg0.copyTexSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8);
    }, arguments) };
    imports.wbg.__wbg_copyTexSubImage2D_d0b4db16b45c2c24 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8) {
        arg0.copyTexSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8);
    }, arguments) };
    imports.wbg.__wbg_copyTexSubImage3D_9fcf1e8a67e5e8d5 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.copyTexSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9);
    }, arguments) };
    imports.wbg.__wbg_copyTextureToBuffer_739b5accd0131afa = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.copyTextureToBuffer(arg1, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_copyTextureToTexture_ecb35eeeccc84668 = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.copyTextureToTexture(arg1, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_createBindGroupLayout_37b290868edc95c3 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createBindGroupLayout(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createBindGroup_9e48ec0df6021806 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createBindGroup(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createBuffer_301327852bcb0fc9 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createBuffer(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createBuffer_5d773097dcb49bc5 = function() { return logError(function (arg0) {
        const ret = arg0.createBuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createBuffer_9ec61509720be784 = function() { return logError(function (arg0) {
        const ret = arg0.createBuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createCommandEncoder_f91fd6a7bbb31da6 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createCommandEncoder(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createComputePipeline_63e73966ce7658ed = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createComputePipeline(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createElement_964ab674a0176cd8 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.createElement(getStringFromWasm0(arg1, arg2));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createFramebuffer_0f0b136542e6a783 = function() { return logError(function (arg0) {
        const ret = arg0.createFramebuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createFramebuffer_3947d32cf33bd5fa = function() { return logError(function (arg0) {
        const ret = arg0.createFramebuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createObjectURL_6c6dec873acec30b = function() { return handleError(function (arg0, arg1) {
        const ret = URL.createObjectURL(arg1);
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_createPipelineLayout_e218679853a4ec90 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createPipelineLayout(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createProgram_3de15304f8ebbc28 = function() { return logError(function (arg0) {
        const ret = arg0.createProgram();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createProgram_76f1b3b1649a6a70 = function() { return logError(function (arg0) {
        const ret = arg0.createProgram();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createQuerySet_a263dc11313f1d4f = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createQuerySet(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createQuery_acc5ed941db8d2d0 = function() { return logError(function (arg0) {
        const ret = arg0.createQuery();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createRenderBundleEncoder_cc6623603aca6dcc = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createRenderBundleEncoder(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createRenderPipeline_01226de8ac511c31 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createRenderPipeline(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createRenderbuffer_4cd25fbf248c738a = function() { return logError(function (arg0) {
        const ret = arg0.createRenderbuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createRenderbuffer_a2ac822093e282ae = function() { return logError(function (arg0) {
        const ret = arg0.createRenderbuffer();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createSampler_9b38b50e00de8782 = function() { return logError(function (arg0) {
        const ret = arg0.createSampler();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createSampler_dd08c9ffd5b1afa4 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createSampler(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createShaderModule_a7e2ac8c2d5bd874 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createShaderModule(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createShader_800924f280388e4d = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createShader(arg1 >>> 0);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createShader_8956396370304fdd = function() { return logError(function (arg0, arg1) {
        const ret = arg0.createShader(arg1 >>> 0);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createTask_9ac11a42c24ef284 = function() { return handleError(function (arg0, arg1) {
        const ret = console.createTask(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createTexture_47efd1fcfeeaeac8 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createTexture(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_createTexture_b4154609b3be9454 = function() { return logError(function (arg0) {
        const ret = arg0.createTexture();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createTexture_f088ddfa0b4394ed = function() { return logError(function (arg0) {
        const ret = arg0.createTexture();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createVertexArrayOES_72077a0d85a95427 = function() { return logError(function (arg0) {
        const ret = arg0.createVertexArrayOES();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createVertexArray_0060b507a03b9521 = function() { return logError(function (arg0) {
        const ret = arg0.createVertexArray();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_createView_bb87ba5802a138dc = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.createView(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_ctrlKey_5621e1a6fd6decc2 = function() { return logError(function (arg0) {
        const ret = arg0.ctrlKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_ctrlKey_566441f821ad6b91 = function() { return logError(function (arg0) {
        const ret = arg0.ctrlKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_cullFace_5f926b75def21fb7 = function() { return logError(function (arg0, arg1) {
        arg0.cullFace(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_cullFace_d252825e1fc8de51 = function() { return logError(function (arg0, arg1) {
        arg0.cullFace(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_dataTransfer_ac196d77762b90f5 = function() { return logError(function (arg0) {
        const ret = arg0.dataTransfer;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_debug_f4b0c59db649db48 = function() { return logError(function (arg0) {
        console.debug(arg0);
    }, arguments) };
    imports.wbg.__wbg_deleteBuffer_12e435724ee42b31 = function() { return logError(function (arg0, arg1) {
        arg0.deleteBuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteBuffer_1d3ed354bfcc9cc1 = function() { return logError(function (arg0, arg1) {
        arg0.deleteBuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteFramebuffer_3c4629acadbd9c90 = function() { return logError(function (arg0, arg1) {
        arg0.deleteFramebuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteFramebuffer_7009e6df9c3e3373 = function() { return logError(function (arg0, arg1) {
        arg0.deleteFramebuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteProgram_14d7e1bba4c2a048 = function() { return logError(function (arg0, arg1) {
        arg0.deleteProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteProgram_57e178b9a4712e5d = function() { return logError(function (arg0, arg1) {
        arg0.deleteProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteQuery_94d936dab6a7fc39 = function() { return logError(function (arg0, arg1) {
        arg0.deleteQuery(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteRenderbuffer_be4db00c32995cd9 = function() { return logError(function (arg0, arg1) {
        arg0.deleteRenderbuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteRenderbuffer_e0b163b9d644c48a = function() { return logError(function (arg0, arg1) {
        arg0.deleteRenderbuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteSampler_4a37a344aaa6ea6b = function() { return logError(function (arg0, arg1) {
        arg0.deleteSampler(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteShader_8c57ca62bb68c92a = function() { return logError(function (arg0, arg1) {
        arg0.deleteShader(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteShader_fc28d3e4e0b5dce1 = function() { return logError(function (arg0, arg1) {
        arg0.deleteShader(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteSync_b87c2e8f8daba687 = function() { return logError(function (arg0, arg1) {
        arg0.deleteSync(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteTexture_52d70a9a7a6185f5 = function() { return logError(function (arg0, arg1) {
        arg0.deleteTexture(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteTexture_e8ccb15bc8feb76d = function() { return logError(function (arg0, arg1) {
        arg0.deleteTexture(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteVertexArrayOES_c1a588788662248f = function() { return logError(function (arg0, arg1) {
        arg0.deleteVertexArrayOES(arg1);
    }, arguments) };
    imports.wbg.__wbg_deleteVertexArray_39ce2ddddad98d30 = function() { return logError(function (arg0, arg1) {
        arg0.deleteVertexArray(arg1);
    }, arguments) };
    imports.wbg.__wbg_deltaMode_07ce5244f9725729 = function() { return logError(function (arg0) {
        const ret = arg0.deltaMode;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_deltaX_52dbec35cfc88ef2 = function() { return logError(function (arg0) {
        const ret = arg0.deltaX;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_deltaY_533a14decfb96f6b = function() { return logError(function (arg0) {
        const ret = arg0.deltaY;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_depthFunc_3ef00a7946a48e1b = function() { return logError(function (arg0, arg1) {
        arg0.depthFunc(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_depthFunc_588225f2a5a62acc = function() { return logError(function (arg0, arg1) {
        arg0.depthFunc(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_depthMask_64f6055fe3a566a0 = function() { return logError(function (arg0, arg1) {
        arg0.depthMask(arg1 !== 0);
    }, arguments) };
    imports.wbg.__wbg_depthMask_8f3e6e29d41bbdd2 = function() { return logError(function (arg0, arg1) {
        arg0.depthMask(arg1 !== 0);
    }, arguments) };
    imports.wbg.__wbg_depthRange_2fbea42b6dd8c261 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.depthRange(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_depthRange_bd351ebb34840475 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.depthRange(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_destroy_1fb0841289b41ab7 = function() { return logError(function (arg0) {
        arg0.destroy();
    }, arguments) };
    imports.wbg.__wbg_destroy_511c665839f365c0 = function() { return logError(function (arg0) {
        arg0.destroy();
    }, arguments) };
    imports.wbg.__wbg_destroy_c98dc18b3a071e98 = function() { return logError(function (arg0) {
        arg0.destroy();
    }, arguments) };
    imports.wbg.__wbg_devicePixelContentBoxSize_36e338e852526803 = function() { return logError(function (arg0) {
        const ret = arg0.devicePixelContentBoxSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_devicePixelRatio_495c092455fdf6b1 = function() { return logError(function (arg0) {
        const ret = arg0.devicePixelRatio;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_disableVertexAttribArray_b05c9e7b1b3ecc2f = function() { return logError(function (arg0, arg1) {
        arg0.disableVertexAttribArray(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_disableVertexAttribArray_e9d52218e665768f = function() { return logError(function (arg0, arg1) {
        arg0.disableVertexAttribArray(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_disable_3c01320ea56d1bad = function() { return logError(function (arg0, arg1) {
        arg0.disable(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_disable_8a379385ec68f6aa = function() { return logError(function (arg0, arg1) {
        arg0.disable(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_disconnect_26bdefa21f6e8a2f = function() { return logError(function (arg0) {
        arg0.disconnect();
    }, arguments) };
    imports.wbg.__wbg_disconnect_3f1648231ddc49ac = function() { return logError(function (arg0) {
        arg0.disconnect();
    }, arguments) };
    imports.wbg.__wbg_dispatchEvent_6eaea6d4f99ff3bf = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.dispatchEvent(arg1);
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_document_725ae06eb442a6db = function() { return logError(function (arg0) {
        const ret = arg0.document;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_done_2042aa2670fb1db1 = function() { return logError(function (arg0) {
        const ret = arg0.done;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_drawArraysInstancedANGLE_5a1a098bd952cc33 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.drawArraysInstancedANGLE(arg1 >>> 0, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_drawArraysInstanced_d5a66fa2c3a32cda = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.drawArraysInstanced(arg1 >>> 0, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_drawArrays_268fca68622dd23f = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.drawArrays(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_drawArrays_42ee4f71cad07136 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.drawArrays(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_drawBuffersWEBGL_ae5665a9bdf59549 = function() { return logError(function (arg0, arg1) {
        arg0.drawBuffersWEBGL(arg1);
    }, arguments) };
    imports.wbg.__wbg_drawBuffers_58b7685a9dd4e003 = function() { return logError(function (arg0, arg1) {
        arg0.drawBuffers(arg1);
    }, arguments) };
    imports.wbg.__wbg_drawElementsInstancedANGLE_3961dc2ead12a731 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.drawElementsInstancedANGLE(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_drawElementsInstanced_67435d6c2d1cbbfe = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.drawElementsInstanced(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_drawIndexedIndirect_42fe3c5b17fdc555 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.drawIndexedIndirect(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_drawIndexed_3cb778da4c5793f5 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.drawIndexed(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4, arg5 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_drawIndirect_549f56d168b141b3 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.drawIndirect(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_draw_35bd445973b180dc = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.draw(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_enableVertexAttribArray_10d871fb9fd0846c = function() { return logError(function (arg0, arg1) {
        arg0.enableVertexAttribArray(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_enableVertexAttribArray_a2d36c7d18a4a692 = function() { return logError(function (arg0, arg1) {
        arg0.enableVertexAttribArray(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_enable_3c4fab29e1f03b55 = function() { return logError(function (arg0, arg1) {
        arg0.enable(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_enable_e086a91d756e13d4 = function() { return logError(function (arg0, arg1) {
        arg0.enable(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_endQuery_148e15b01a176430 = function() { return logError(function (arg0, arg1) {
        arg0.endQuery(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_end_ddc7a483fce32eed = function() { return logError(function (arg0) {
        arg0.end();
    }, arguments) };
    imports.wbg.__wbg_error_1a829178de44fe4e = function() { return logError(function (arg0) {
        const ret = arg0.error;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_error_6f1d0762f6c8ae2f = function() { return logError(function (arg0, arg1) {
        console.error(arg0, arg1);
    }, arguments) };
    imports.wbg.__wbg_error_7534b8e9a36f1ab4 = function() { return logError(function (arg0, arg1) {
        let deferred0_0;
        let deferred0_1;
        try {
            deferred0_0 = arg0;
            deferred0_1 = arg1;
            console.error(getStringFromWasm0(arg0, arg1));
        } finally {
            wasm.__wbindgen_free(deferred0_0, deferred0_1, 1);
        }
    }, arguments) };
    imports.wbg.__wbg_error_a7f8fbb0523dae15 = function() { return logError(function (arg0) {
        console.error(arg0);
    }, arguments) };
    imports.wbg.__wbg_eval_89be3645cf120ed3 = function() { return handleError(function (arg0, arg1) {
        const ret = eval(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_executeBundles_84e1e9326fd29d93 = function() { return logError(function (arg0, arg1) {
        arg0.executeBundles(arg1);
    }, arguments) };
    imports.wbg.__wbg_exitFullscreen_68c0c1aa2769f62c = function() { return logError(function (arg0) {
        arg0.exitFullscreen();
    }, arguments) };
    imports.wbg.__wbg_features_7463d4000d7c57a2 = function() { return logError(function (arg0) {
        const ret = arg0.features;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_features_dafff7dd39a9b665 = function() { return logError(function (arg0) {
        const ret = arg0.features;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_fenceSync_f443e89f7f43e6fb = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.fenceSync(arg1 >>> 0, arg2 >>> 0);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_files_b3322d9a4bdc60ef = function() { return logError(function (arg0) {
        const ret = arg0.files;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_finish_7c3e136077cc2230 = function() { return logError(function (arg0) {
        const ret = arg0.finish();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_finish_db51f74029254467 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.finish(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_flush_5026b5830c4b9e0a = function() { return logError(function (arg0) {
        arg0.flush();
    }, arguments) };
    imports.wbg.__wbg_flush_a9b3bc49b649b68d = function() { return logError(function (arg0) {
        arg0.flush();
    }, arguments) };
    imports.wbg.__wbg_focus_f18e304f287a2dd3 = function() { return handleError(function (arg0) {
        arg0.focus();
    }, arguments) };
    imports.wbg.__wbg_framebufferRenderbuffer_0fb26ace6cfe35c5 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.framebufferRenderbuffer(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4);
    }, arguments) };
    imports.wbg.__wbg_framebufferRenderbuffer_a209fda887c1975b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.framebufferRenderbuffer(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4);
    }, arguments) };
    imports.wbg.__wbg_framebufferTexture2D_52df07a1bb4d540a = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.framebufferTexture2D(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_framebufferTexture2D_856ef14f3692c4bf = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.framebufferTexture2D(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_framebufferTextureLayer_04b90d3033b4a50b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.framebufferTextureLayer(arg1 >>> 0, arg2 >>> 0, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_framebufferTextureMultiviewOVR_445f46f727265069 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.framebufferTextureMultiviewOVR(arg1 >>> 0, arg2 >>> 0, arg3, arg4, arg5, arg6);
    }, arguments) };
    imports.wbg.__wbg_frontFace_7db4a4e8f2cc66fe = function() { return logError(function (arg0, arg1) {
        arg0.frontFace(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_frontFace_ffe0f3a162989fee = function() { return logError(function (arg0, arg1) {
        arg0.frontFace(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_fullscreenElement_4dcb434b3d8454b8 = function() { return logError(function (arg0) {
        const ret = arg0.fullscreenElement;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getBoundingClientRect_eb2f68e504025fb4 = function() { return logError(function (arg0) {
        const ret = arg0.getBoundingClientRect();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getBufferSubData_52091c15c9d1b82f = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.getBufferSubData(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_getCoalescedEvents_21492912fd0145ec = function() { return logError(function (arg0) {
        const ret = arg0.getCoalescedEvents;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getCoalescedEvents_247a1fa6d289971b = function() { return logError(function (arg0) {
        const ret = arg0.getCoalescedEvents();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getComputedStyle_a9cd917337bb8d6e = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.getComputedStyle(arg1);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getContext_0b80ccb9547db509 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getContext_9bea4720de56a7f9 = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.getContext(getStringFromWasm0(arg1, arg2), arg3);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getContext_d1c8d1b1701886ce = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getContext_ebb654a830bfcff7 = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.getContext(getStringFromWasm0(arg1, arg2), arg3);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getCurrentTexture_b82524d31095411f = function() { return handleError(function (arg0) {
        const ret = arg0.getCurrentTexture();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getExtension_44f035398aceaa92 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.getExtension(getStringFromWasm0(arg1, arg2));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getIndexedParameter_ec1cf2cf8c3a9465 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.getIndexedParameter(arg1 >>> 0, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getItem_89f57d6acc51a876 = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        const ret = arg1.getItem(getStringFromWasm0(arg2, arg3));
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getMappedRange_98acf7ad62c501ee = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.getMappedRange(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getOwnPropertyDescriptor_43968257b67561a3 = function() { return logError(function (arg0, arg1) {
        const ret = Object.getOwnPropertyDescriptor(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getParameter_1b50ca7ab8b81a6c = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.getParameter(arg1 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getParameter_4261d100d0d13cdd = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.getParameter(arg1 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getPreferredCanvasFormat_92cc631581256e43 = function() { return logError(function (arg0) {
        const ret = arg0.getPreferredCanvasFormat();
        return (__wbindgen_enum_GpuTextureFormat.indexOf(ret) + 1 || 96) - 1;
    }, arguments) };
    imports.wbg.__wbg_getProgramInfoLog_579753d7443e93d0 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg1.getProgramInfoLog(arg2);
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getProgramInfoLog_ce6f5e0603a4927f = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg1.getProgramInfoLog(arg2);
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getProgramParameter_9e84a8e91d9bd349 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getProgramParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getProgramParameter_c7c229864f96a134 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getProgramParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getPropertyValue_6d3f3b556847452f = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        const ret = arg1.getPropertyValue(getStringFromWasm0(arg2, arg3));
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getQueryParameter_74f0c9e9f0ffa281 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getQueryParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getRandomValues_38a1ff1ea09f6cc7 = function() { return handleError(function (arg0, arg1) {
        globalThis.crypto.getRandomValues(getArrayU8FromWasm0(arg0, arg1));
    }, arguments) };
    imports.wbg.__wbg_getShaderInfoLog_77e0c47daa4370bb = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg1.getShaderInfoLog(arg2);
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getShaderInfoLog_8802198fabe2d112 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg1.getShaderInfoLog(arg2);
        var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_getShaderParameter_e3163f97690735a5 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getShaderParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getShaderParameter_f7a968e7357add60 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getShaderParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getSupportedExtensions_b646b9d1a2bc4476 = function() { return logError(function (arg0) {
        const ret = arg0.getSupportedExtensions();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getSupportedProfiles_1a6012dcf45bfaa9 = function() { return logError(function (arg0) {
        const ret = arg0.getSupportedProfiles();
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getSyncParameter_638a5fa3465c58d0 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.getSyncParameter(arg1, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getTime_14776bfb48a1bff9 = function() { return logError(function (arg0) {
        const ret = arg0.getTime();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getTimezoneOffset_d391cb11d54969f8 = function() { return logError(function (arg0) {
        const ret = arg0.getTimezoneOffset();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getUniformBlockIndex_b928e4db59f19fb2 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.getUniformBlockIndex(arg1, getStringFromWasm0(arg2, arg3));
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_getUniformLocation_595d98b1f60ef0bd = function() { return logError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.getUniformLocation(arg1, getStringFromWasm0(arg2, arg3));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_getUniformLocation_eec60dd414033654 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.getUniformLocation(arg1, getStringFromWasm0(arg2, arg3));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_get_3069852592aa5a9c = function() { return logError(function (arg0, arg1) {
        const ret = arg0[arg1 >>> 0];
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_get_7bed016f185add81 = function() { return logError(function (arg0, arg1) {
        const ret = arg0[arg1 >>> 0];
        return ret;
    }, arguments) };
    imports.wbg.__wbg_get_cf5c9f2800c60966 = function() { return logError(function (arg0, arg1) {
        const ret = arg0[arg1 >>> 0];
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_get_efcb449f58ec27c2 = function() { return handleError(function (arg0, arg1) {
        const ret = Reflect.get(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_gpu_4b2187814fd587ca = function() { return logError(function (arg0) {
        const ret = arg0.gpu;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_has_e7b9469a0ae9abd2 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.has(getStringFromWasm0(arg1, arg2));
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_119077665279308c = function() { return logError(function (arg0) {
        const ret = arg0.height;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_4ec1d9540f62ef0a = function() { return logError(function (arg0) {
        const ret = arg0.height;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_67375c629f709b75 = function() { return logError(function (arg0) {
        const ret = arg0.height;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_7c3a642bc2520ee6 = function() { return logError(function (arg0) {
        const ret = arg0.height;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_acc3686b1c1a90c7 = function() { return logError(function (arg0) {
        const ret = arg0.height;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_ba3edd16b1f48a4a = function() { return logError(function (arg0) {
        const ret = arg0.height;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_height_f9ed1fbdd0fc8b8e = function() { return logError(function (arg0) {
        const ret = arg0.height;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_href_6d02c53ff820b6ae = function() { return handleError(function (arg0, arg1) {
        const ret = arg1.href;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_includes_4d40b6b2a52ed4a4 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.includes(arg1, arg2);
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_info_e674a11f4f50cc0c = function() { return logError(function (arg0) {
        console.info(arg0);
    }, arguments) };
    imports.wbg.__wbg_inlineSize_917f52e805414525 = function() { return logError(function (arg0) {
        const ret = arg0.inlineSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_innerHeight_686136a20f2f5575 = function() { return handleError(function (arg0) {
        const ret = arg0.innerHeight;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_innerWidth_8d421a8566ad80b5 = function() { return handleError(function (arg0) {
        const ret = arg0.innerWidth;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_ArrayBuffer_70beb1189ca63b38 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof ArrayBuffer;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_CanvasRenderingContext2d_c0728747cf1e699c = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof CanvasRenderingContext2D;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_DragEvent_ac7586eed83b91a2 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof DragEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_EventTarget_735fb26ce859cc99 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof EventTarget;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_FileReader_99873f731af9c13b = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof FileReader;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_GpuAdapter_5e451ad6596e2784 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof GPUAdapter;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_GpuCanvasContext_f70ee27f49f4f884 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof GPUCanvasContext;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_GpuDeviceLostInfo_2060b770b1a9a12f = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof GPUDeviceLostInfo;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_GpuOutOfMemoryError_d312fd1714771dbd = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof GPUOutOfMemoryError;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_GpuValidationError_eb3c494ad7b55611 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof GPUValidationError;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_HtmlAnchorElement_047ddf30d4ba7e31 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof HTMLAnchorElement;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_HtmlCanvasElement_3e2e95b109dae976 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof HTMLCanvasElement;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_HtmlElement_e20a729df22f9e1c = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof HTMLElement;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_HtmlInputElement_b8672abb32fe4ab7 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof HTMLInputElement;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_KeyboardEvent_c933deef57a253f3 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof KeyboardEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_MouseEvent_5402b3155ec38e44 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof MouseEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_Object_10bb762262230c68 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof Object;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_ProgressEvent_6a8c56c95369984b = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof ProgressEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_Promise_001fdd42afa1b7ef = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof Promise;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_TouchEvent_34efed87d65ff3f7 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof TouchEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_WebGl2RenderingContext_21eea93591d7c571 = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof WebGL2RenderingContext;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_WheelEvent_3d3494e79772963d = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof WheelEvent;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_instanceof_Window_4846dbb3de56c84c = function() { return logError(function (arg0) {
        let result;
        try {
            result = arg0 instanceof Window;
        } catch (_) {
            result = false;
        }
        const ret = result;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_invalidateFramebuffer_d724b5d142785d9e = function() { return handleError(function (arg0, arg1, arg2) {
        arg0.invalidateFramebuffer(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_isIntersecting_434c47c6eae1495c = function() { return logError(function (arg0) {
        const ret = arg0.isIntersecting;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_is_3a0656e6f61f2e9a = function() { return logError(function (arg0, arg1) {
        const ret = Object.is(arg0, arg1);
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_item_b844543d1e47f842 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.item(arg1 >>> 0);
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_key_32aa43e1cae08d29 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.key;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_keys_af2028954708892b = function() { return logError(function (arg0) {
        const ret = arg0.keys();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_label_8296b38115112ca4 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.label;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_length_69bca3cb64fc8748 = function() { return logError(function (arg0) {
        const ret = arg0.length;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_length_7b84328ffb2e7b44 = function() { return logError(function (arg0) {
        const ret = arg0.length;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_length_cdd215e10d9dd507 = function() { return logError(function (arg0) {
        const ret = arg0.length;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_length_dc1fcbb3c4169df7 = function() { return logError(function (arg0) {
        const ret = arg0.length;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_limits_22116faf3a912173 = function() { return logError(function (arg0) {
        const ret = arg0.limits;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_limits_b79b8275a12805b2 = function() { return logError(function (arg0) {
        const ret = arg0.limits;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_linkProgram_18ffcc2016a8ef92 = function() { return logError(function (arg0, arg1) {
        arg0.linkProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_linkProgram_95ada1a5ea318894 = function() { return logError(function (arg0, arg1) {
        arg0.linkProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_localStorage_3034501cd2b3da3f = function() { return handleError(function (arg0) {
        const ret = arg0.localStorage;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_location_d199d70225b79bbc = function() { return logError(function (arg0) {
        const ret = arg0.location;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_location_ef1665506d996dd9 = function() { return logError(function (arg0) {
        const ret = arg0.location;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_log_8cec76766b8c0e33 = function() { return logError(function (arg0) {
        console.log(arg0);
    }, arguments) };
    imports.wbg.__wbg_lost_127bd218dad158f4 = function() { return logError(function (arg0) {
        const ret = arg0.lost;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_mapAsync_2dba5c7b48d2e598 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        const ret = arg0.mapAsync(arg1 >>> 0, arg2, arg3);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_matchMedia_711d65a9da8824cf = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.matchMedia(getStringFromWasm0(arg1, arg2));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_matches_52e77fafd1b3a974 = function() { return logError(function (arg0) {
        const ret = arg0.matches;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxBindGroups_af2c64a371bc64b2 = function() { return logError(function (arg0) {
        const ret = arg0.maxBindGroups;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxBindingsPerBindGroup_430f6510523172d9 = function() { return logError(function (arg0) {
        const ret = arg0.maxBindingsPerBindGroup;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxBufferSize_68b45c1b69c22207 = function() { return logError(function (arg0) {
        const ret = arg0.maxBufferSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxColorAttachmentBytesPerSample_cbfce6f5737b4853 = function() { return logError(function (arg0) {
        const ret = arg0.maxColorAttachmentBytesPerSample;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxColorAttachments_70e7c33a58d9fc56 = function() { return logError(function (arg0) {
        const ret = arg0.maxColorAttachments;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeInvocationsPerWorkgroup_4ad21bf35b7bd17f = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeInvocationsPerWorkgroup;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeWorkgroupSizeX_854c87a3ea2e5a00 = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeWorkgroupSizeX;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeWorkgroupSizeY_965ebcb7fee4acf5 = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeWorkgroupSizeY;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeWorkgroupSizeZ_3bf468106936874c = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeWorkgroupSizeZ;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeWorkgroupStorageSize_b9cab4f75b0f03e3 = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeWorkgroupStorageSize;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxComputeWorkgroupsPerDimension_f4664066d76015da = function() { return logError(function (arg0) {
        const ret = arg0.maxComputeWorkgroupsPerDimension;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxDynamicStorageBuffersPerPipelineLayout_6b7faf56a6e328ad = function() { return logError(function (arg0) {
        const ret = arg0.maxDynamicStorageBuffersPerPipelineLayout;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxDynamicUniformBuffersPerPipelineLayout_22a38cc27e2f4626 = function() { return logError(function (arg0) {
        const ret = arg0.maxDynamicUniformBuffersPerPipelineLayout;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxSampledTexturesPerShaderStage_97c70c39fb197a2b = function() { return logError(function (arg0) {
        const ret = arg0.maxSampledTexturesPerShaderStage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxSamplersPerShaderStage_a148c7e536a3807c = function() { return logError(function (arg0) {
        const ret = arg0.maxSamplersPerShaderStage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxStorageBufferBindingSize_bfaa9c302ad157e3 = function() { return logError(function (arg0) {
        const ret = arg0.maxStorageBufferBindingSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxStorageBuffersPerShaderStage_463d04005d78f248 = function() { return logError(function (arg0) {
        const ret = arg0.maxStorageBuffersPerShaderStage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxStorageTexturesPerShaderStage_3fe774bbe6ad1371 = function() { return logError(function (arg0) {
        const ret = arg0.maxStorageTexturesPerShaderStage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxTextureArrayLayers_6b1a7b0b3b4c0556 = function() { return logError(function (arg0) {
        const ret = arg0.maxTextureArrayLayers;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxTextureDimension1D_e79117695a706815 = function() { return logError(function (arg0) {
        const ret = arg0.maxTextureDimension1D;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxTextureDimension2D_cbb3e7343bea93d1 = function() { return logError(function (arg0) {
        const ret = arg0.maxTextureDimension2D;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxTextureDimension3D_7ac996fb8fe18286 = function() { return logError(function (arg0) {
        const ret = arg0.maxTextureDimension3D;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxUniformBufferBindingSize_22c4f55b73d306cf = function() { return logError(function (arg0) {
        const ret = arg0.maxUniformBufferBindingSize;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxUniformBuffersPerShaderStage_65e2b2eaf78ef4e1 = function() { return logError(function (arg0) {
        const ret = arg0.maxUniformBuffersPerShaderStage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxVertexAttributes_a6c97c2dc4a8d443 = function() { return logError(function (arg0) {
        const ret = arg0.maxVertexAttributes;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxVertexBufferArrayStride_305ba73c4de05f82 = function() { return logError(function (arg0) {
        const ret = arg0.maxVertexBufferArrayStride;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_maxVertexBuffers_df4a4911d2c540d8 = function() { return logError(function (arg0) {
        const ret = arg0.maxVertexBuffers;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_media_7e32e8e45425f8a6 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.media;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_message_7bd11486f13d13ab = function() { return logError(function (arg0, arg1) {
        const ret = arg1.message;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_message_ed58662d040ec0c0 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.message;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_metaKey_5e1cfce6326629a8 = function() { return logError(function (arg0) {
        const ret = arg0.metaKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_metaKey_a1cde9a816929936 = function() { return logError(function (arg0) {
        const ret = arg0.metaKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_minStorageBufferOffsetAlignment_12d731adbf75fd21 = function() { return logError(function (arg0) {
        const ret = arg0.minStorageBufferOffsetAlignment;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_minUniformBufferOffsetAlignment_2a0a0d2e84c280a7 = function() { return logError(function (arg0) {
        const ret = arg0.minUniformBufferOffsetAlignment;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_name_2922909227d511f5 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.name;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_navigator_971384882e8ea23a = function() { return logError(function (arg0) {
        const ret = arg0.navigator;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_navigator_ae06f1666ea7c968 = function() { return logError(function (arg0) {
        const ret = arg0.navigator;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_0_f9740686d739025c = function() { return logError(function () {
        const ret = new Date();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_1acc0b6eea89d040 = function() { return logError(function () {
        const ret = new Object();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_2531773dac38ebb3 = function() { return handleError(function () {
        const ret = new AbortController();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_3c3d849046688a66 = function() { return logError(function (arg0, arg1) {
        try {
            var state0 = {a: arg0, b: arg1};
            var cb0 = (arg0, arg1) => {
                const a = state0.a;
                state0.a = 0;
                try {
                    return wasm_bindgen__convert__closures_____invoke__hfedbd68baefcde51(a, state0.b, arg0, arg1);
                } finally {
                    state0.a = a;
                }
            };
            const ret = new Promise(cb0);
            return ret;
        } finally {
            state0.a = state0.b = 0;
        }
    }, arguments) };
    imports.wbg.__wbg_new_4768a01acc2de787 = function() { return handleError(function (arg0, arg1) {
        const ret = new Worker(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_5a79be3ab53b8aa5 = function() { return logError(function (arg0) {
        const ret = new Uint8Array(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_6397cdcc57a7538d = function() { return handleError(function (arg0, arg1) {
        const ret = new CustomEvent(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_68651c719dcda04e = function() { return logError(function () {
        const ret = new Map();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_8877f0fdb78fd48d = function() { return handleError(function () {
        const ret = new FileReader();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_8a6f238a6ece86ea = function() { return logError(function () {
        const ret = new Error();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_93d9417ed3fb115d = function() { return logError(function (arg0) {
        const ret = new Date(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_b909111eafced042 = function() { return handleError(function (arg0) {
        const ret = new ResizeObserver(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_c31bb2023cab7b59 = function() { return handleError(function () {
        const ret = new MessageChannel();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_d868cfa93e7867ca = function() { return handleError(function (arg0) {
        const ret = new IntersectionObserver(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_e17d9f43105b08be = function() { return logError(function () {
        const ret = new Array();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_from_slice_92f4d78ca282a2d2 = function() { return logError(function (arg0, arg1) {
        const ret = new Uint8Array(getArrayU8FromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_no_args_ee98eee5275000a4 = function() { return logError(function (arg0, arg1) {
        const ret = new Function(getStringFromWasm0(arg0, arg1));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_with_byte_offset_and_length_46e3e6a5e9f9e89b = function() { return logError(function (arg0, arg1, arg2) {
        const ret = new Uint8Array(arg0, arg1 >>> 0, arg2 >>> 0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_with_str_sequence_and_options_f8f029876a8b49b4 = function() { return handleError(function (arg0, arg1) {
        const ret = new Blob(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_with_u8_array_sequence_and_options_0c1d0bd56d93d25a = function() { return handleError(function (arg0, arg1) {
        const ret = new Blob(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_new_with_year_month_day_hr_min_sec_14e22ae58dd99279 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        const ret = new Date(arg0 >>> 0, arg1, arg2, arg3, arg4, arg5);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_next_020810e0ae8ebcb0 = function() { return handleError(function (arg0) {
        const ret = arg0.next();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_now_2c95c9de01293173 = function() { return logError(function (arg0) {
        const ret = arg0.now();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_now_793306c526e2e3b6 = function() { return logError(function () {
        const ret = Date.now();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_observe_228709a845044950 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.observe(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_observe_3cd95f3b9887a544 = function() { return logError(function (arg0, arg1) {
        arg0.observe(arg1);
    }, arguments) };
    imports.wbg.__wbg_observe_b3e406484bf8bfe1 = function() { return logError(function (arg0, arg1) {
        arg0.observe(arg1);
    }, arguments) };
    imports.wbg.__wbg_of_035271b9e67a3bd9 = function() { return logError(function (arg0) {
        const ret = Array.of(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_of_288d2471f5767a12 = function() { return logError(function (arg0, arg1) {
        const ret = Array.of(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_offsetX_4bd247aa56ff346f = function() { return logError(function (arg0) {
        const ret = arg0.offsetX;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_offsetX_cb6a38e6f23cb4a6 = function() { return logError(function (arg0) {
        const ret = arg0.offsetX;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_offsetY_2edf7781ad0674a1 = function() { return logError(function (arg0) {
        const ret = arg0.offsetY;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_offsetY_43e21941c5c1f8bf = function() { return logError(function (arg0) {
        const ret = arg0.offsetY;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_onSubmittedWorkDone_22f709e16b81d1c2 = function() { return logError(function (arg0) {
        const ret = arg0.onSubmittedWorkDone();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_parentElement_cd50d7fc96356492 = function() { return logError(function (arg0) {
        const ret = arg0.parentElement;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_parentNode_dc7c47be8cef5a6b = function() { return logError(function (arg0) {
        const ret = arg0.parentNode;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_performance_7a3ffd0b17f663ad = function() { return logError(function (arg0) {
        const ret = arg0.performance;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_performance_e8315b5ae987e93f = function() { return logError(function (arg0) {
        const ret = arg0.performance;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_pixelStorei_1e29a64e4b8b9b03 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.pixelStorei(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_pixelStorei_bb82795e08644ed9 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.pixelStorei(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_play_63bc12f42e16af91 = function() { return logError(function (arg0) {
        arg0.play();
    }, arguments) };
    imports.wbg.__wbg_pointerId_e2ed3a97cf912a58 = function() { return logError(function (arg0) {
        const ret = arg0.pointerId;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_pointerType_deb5719d69581038 = function() { return logError(function (arg0, arg1) {
        const ret = arg1.pointerType;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_polygonOffset_998090f0f1ae81a6 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.polygonOffset(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_polygonOffset_d9e5a8f95cf9c9d5 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.polygonOffset(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_popErrorScope_3620d0770e0c967f = function() { return logError(function (arg0) {
        const ret = arg0.popErrorScope();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_port1_d9822fb6881d8cfe = function() { return logError(function (arg0) {
        const ret = arg0.port1;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_port2_bd4cbea5c475915f = function() { return logError(function (arg0) {
        const ret = arg0.port2;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_postMessage_1edc138d4a71db9b = function() { return handleError(function (arg0, arg1, arg2) {
        arg0.postMessage(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_postMessage_cea6d6f3b452f8bc = function() { return handleError(function (arg0, arg1) {
        arg0.postMessage(arg1);
    }, arguments) };
    imports.wbg.__wbg_postTask_41d93e93941e4a3d = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.postTask(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_pressure_979a5de3808728d0 = function() { return logError(function (arg0) {
        const ret = arg0.pressure;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_preventDefault_1f362670ce7ef430 = function() { return logError(function (arg0) {
        arg0.preventDefault();
    }, arguments) };
    imports.wbg.__wbg_prototype_c28bca39c45aba9b = function() { return logError(function () {
        const ret = ResizeObserverEntry.prototype;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_prototypesetcall_2a6620b6922694b2 = function() { return logError(function (arg0, arg1, arg2) {
        Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
    }, arguments) };
    imports.wbg.__wbg_pushErrorScope_82cb69cc547ce5fb = function() { return logError(function (arg0, arg1) {
        arg0.pushErrorScope(__wbindgen_enum_GpuErrorFilter[arg1]);
    }, arguments) };
    imports.wbg.__wbg_push_df81a39d04db858c = function() { return logError(function (arg0, arg1) {
        const ret = arg0.push(arg1);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_queryCounterEXT_a8150f420bee8226 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.queryCounterEXT(arg1, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_querySelectorAll_e1a6c50956fdb6a2 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.querySelectorAll(getStringFromWasm0(arg1, arg2));
        return ret;
    }, arguments) };
    imports.wbg.__wbg_querySelector_f2dcf5aaab20ba86 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.querySelector(getStringFromWasm0(arg1, arg2));
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_queueMicrotask_34d692c25c47d05b = function() { return logError(function (arg0) {
        const ret = arg0.queueMicrotask;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_queueMicrotask_72095b5c42c5fd09 = function() { return logError(function (arg0, arg1) {
        arg0.queueMicrotask(arg1);
    }, arguments) };
    imports.wbg.__wbg_queueMicrotask_9d76cacb20c84d58 = function() { return logError(function (arg0) {
        queueMicrotask(arg0);
    }, arguments) };
    imports.wbg.__wbg_queue_e7ab52ab0880dce9 = function() { return logError(function (arg0) {
        const ret = arg0.queue;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_readAsArrayBuffer_5c4a07e9a73655a8 = function() { return handleError(function (arg0, arg1) {
        arg0.readAsArrayBuffer(arg1);
    }, arguments) };
    imports.wbg.__wbg_readBuffer_9f02c1916f858a32 = function() { return logError(function (arg0, arg1) {
        arg0.readBuffer(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_readPixels_0d03ebdf3d0d157c = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7) {
        arg0.readPixels(arg1, arg2, arg3, arg4, arg5 >>> 0, arg6 >>> 0, arg7);
    }, arguments) };
    imports.wbg.__wbg_readPixels_d2e13d1e3525be28 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7) {
        arg0.readPixels(arg1, arg2, arg3, arg4, arg5 >>> 0, arg6 >>> 0, arg7);
    }, arguments) };
    imports.wbg.__wbg_readPixels_fe98362668ca0295 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7) {
        arg0.readPixels(arg1, arg2, arg3, arg4, arg5 >>> 0, arg6 >>> 0, arg7);
    }, arguments) };
    imports.wbg.__wbg_reason_92874ec807ec200c = function() { return logError(function (arg0) {
        const ret = arg0.reason;
        return (__wbindgen_enum_GpuDeviceLostReason.indexOf(ret) + 1 || 3) - 1;
    }, arguments) };
    imports.wbg.__wbg_reason_b87d8c5f90850196 = function() { return logError(function (arg0) {
        const ret = arg0.reason;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_reload_d4d4530886435319 = function() { return handleError(function (arg0) {
        arg0.reload();
    }, arguments) };
    imports.wbg.__wbg_removeChild_d50f6c79984abd06 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.removeChild(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_removeEventListener_aa21ef619e743518 = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        arg0.removeEventListener(getStringFromWasm0(arg1, arg2), arg3);
    }, arguments) };
    imports.wbg.__wbg_removeListener_dec30914bac7492e = function() { return handleError(function (arg0, arg1) {
        arg0.removeListener(arg1);
    }, arguments) };
    imports.wbg.__wbg_removeProperty_f76e32d12224854d = function() { return handleError(function (arg0, arg1, arg2, arg3) {
        const ret = arg1.removeProperty(getStringFromWasm0(arg2, arg3));
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_remove_76c936b801b1f0c6 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.remove(getStringFromWasm0(arg1, arg2), getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_remove_c4aedfd69a60481f = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8) {
        arg0.remove(getStringFromWasm0(arg1, arg2), getStringFromWasm0(arg3, arg4), getStringFromWasm0(arg5, arg6), getStringFromWasm0(arg7, arg8));
    }, arguments) };
    imports.wbg.__wbg_remove_f41aab24e892f30b = function() { return handleError(function (arg0, arg1, arg2) {
        arg0.remove(getStringFromWasm0(arg1, arg2));
    }, arguments) };
    imports.wbg.__wbg_renderbufferStorageMultisample_27bb7c36f04a927f = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.renderbufferStorageMultisample(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_renderbufferStorage_95e2931bed411f56 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.renderbufferStorage(arg1 >>> 0, arg2 >>> 0, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_renderbufferStorage_c0da78888bd26a9d = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.renderbufferStorage(arg1 >>> 0, arg2 >>> 0, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_repeat_e07ac42a0fa905a3 = function() { return logError(function (arg0) {
        const ret = arg0.repeat;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestAdapter_eb00393b717ebb9c = function() { return logError(function (arg0, arg1) {
        const ret = arg0.requestAdapter(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestAnimationFrame_7ecf8bfece418f08 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.requestAnimationFrame(arg1);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestDevice_1be6e30ff9d67933 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.requestDevice(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestFullscreen_86fc6cdb76000482 = function() { return logError(function (arg0) {
        const ret = arg0.requestFullscreen;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestFullscreen_9f0611438eb929cf = function() { return logError(function (arg0) {
        const ret = arg0.requestFullscreen();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestIdleCallback_1b8d644ff564208f = function() { return logError(function (arg0) {
        const ret = arg0.requestIdleCallback;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_requestIdleCallback_9f3aa753652261c1 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.requestIdleCallback(arg1);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_resolveQuerySet_44dddc4a814652f2 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.resolveQuerySet(arg1, arg2 >>> 0, arg3 >>> 0, arg4, arg5 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_resolve_caf97c30b83f7053 = function() { return logError(function (arg0) {
        const ret = Promise.resolve(arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_result_f97bdbdd536e2ab7 = function() { return handleError(function (arg0) {
        const ret = arg0.result;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_revokeObjectURL_9f4ce8bd13f4ac1c = function() { return handleError(function (arg0, arg1) {
        URL.revokeObjectURL(getStringFromWasm0(arg0, arg1));
    }, arguments) };
    imports.wbg.__wbg_run_e5e1ecccf06974b2 = function() { return logError(function (arg0, arg1, arg2) {
        try {
            var state0 = {a: arg1, b: arg2};
            var cb0 = () => {
                const a = state0.a;
                state0.a = 0;
                try {
                    return wasm_bindgen__convert__closures_____invoke__ha5e8bd47144b23a3(a, state0.b, );
                } finally {
                    state0.a = a;
                }
            };
            const ret = arg0.run(cb0);
            _assertBoolean(ret);
            return ret;
        } finally {
            state0.a = state0.b = 0;
        }
    }, arguments) };
    imports.wbg.__wbg_samplerParameterf_e75470b76a9a59f2 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.samplerParameterf(arg1, arg2 >>> 0, arg3);
    }, arguments) };
    imports.wbg.__wbg_samplerParameteri_401ee8e122773474 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.samplerParameteri(arg1, arg2 >>> 0, arg3);
    }, arguments) };
    imports.wbg.__wbg_scheduler_48482a9974eeacbd = function() { return logError(function (arg0) {
        const ret = arg0.scheduler;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_scheduler_5156bb61cc1cf589 = function() { return logError(function (arg0) {
        const ret = arg0.scheduler;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_scissor_486e259b969a99fa = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.scissor(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_scissor_8dc97f3cd80c6d04 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.scissor(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_sessionStorage_f868ee7bc57f8619 = function() { return handleError(function (arg0) {
        const ret = arg0.sessionStorage;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_setAttribute_9bad76f39609daac = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setAttribute(getStringFromWasm0(arg1, arg2), getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_setBindGroup_0ae63a01a1ed4c73 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.setBindGroup(arg1 >>> 0, arg2);
    }, arguments) };
    imports.wbg.__wbg_setBindGroup_d906e4c5d8533957 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.setBindGroup(arg1 >>> 0, arg2, getArrayU32FromWasm0(arg3, arg4), arg5, arg6 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_setBlendConstant_35937accbe201fdd = function() { return handleError(function (arg0, arg1) {
        arg0.setBlendConstant(arg1);
    }, arguments) };
    imports.wbg.__wbg_setIndexBuffer_c7ecba3588b25ce2 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.setIndexBuffer(arg1, __wbindgen_enum_GpuIndexFormat[arg2], arg3);
    }, arguments) };
    imports.wbg.__wbg_setIndexBuffer_db41507e5114fad4 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setIndexBuffer(arg1, __wbindgen_enum_GpuIndexFormat[arg2], arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_setItem_64dfb54d7b20d84c = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setItem(getStringFromWasm0(arg1, arg2), getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_setPipeline_b010841b1ab020c5 = function() { return logError(function (arg0, arg1) {
        arg0.setPipeline(arg1);
    }, arguments) };
    imports.wbg.__wbg_setPointerCapture_eacdec372262597f = function() { return handleError(function (arg0, arg1) {
        arg0.setPointerCapture(arg1);
    }, arguments) };
    imports.wbg.__wbg_setProperty_7b188d7e71d4aca8 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setProperty(getStringFromWasm0(arg1, arg2), getStringFromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_setScissorRect_48aad86f2b04be65 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setScissorRect(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_setStencilReference_0193bdfe3e999b05 = function() { return logError(function (arg0, arg1) {
        arg0.setStencilReference(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_setTimeout_780ac15e3df4c663 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = arg0.setTimeout(arg1, arg2);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_setTimeout_ad925acc07bc6b91 = function() { return handleError(function (arg0, arg1) {
        const ret = arg0.setTimeout(arg1);
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_setVertexBuffer_da6ef21c06e9c5ac = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.setVertexBuffer(arg1 >>> 0, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_setVertexBuffer_f209d2bcc82ece37 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.setVertexBuffer(arg1 >>> 0, arg2, arg3);
    }, arguments) };
    imports.wbg.__wbg_setViewport_bee857cbfc17f5bf = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.setViewport(arg1, arg2, arg3, arg4, arg5, arg6);
    }, arguments) };
    imports.wbg.__wbg_set_3f1d0b984ed272ed = function() { return logError(function (arg0, arg1, arg2) {
        arg0[arg1] = arg2;
    }, arguments) };
    imports.wbg.__wbg_set_46a5ad2992412cb5 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.set(arg1, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_set_907fb406c34a251d = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.set(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_set_a_004bf5b9918b7a9d = function() { return logError(function (arg0, arg1) {
        arg0.a = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_accept_928d3a85b821dc54 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.accept = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_access_615d472480b556e8 = function() { return logError(function (arg0, arg1) {
        arg0.access = __wbindgen_enum_GpuStorageTextureAccess[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_address_mode_u_f8c82bdfe28ff814 = function() { return logError(function (arg0, arg1) {
        arg0.addressModeU = __wbindgen_enum_GpuAddressMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_address_mode_v_15cc0a4331c8a793 = function() { return logError(function (arg0, arg1) {
        arg0.addressModeV = __wbindgen_enum_GpuAddressMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_address_mode_w_b3ede4a69eef8df8 = function() { return logError(function (arg0, arg1) {
        arg0.addressModeW = __wbindgen_enum_GpuAddressMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_alpha_7c9ec1b9552caf33 = function() { return logError(function (arg0, arg1) {
        arg0.alpha = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_alpha_mode_d776091480150822 = function() { return logError(function (arg0, arg1) {
        arg0.alphaMode = __wbindgen_enum_GpuCanvasAlphaMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_alpha_to_coverage_enabled_97c65e8e0f0f97f0 = function() { return logError(function (arg0, arg1) {
        arg0.alphaToCoverageEnabled = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_array_layer_count_4b8708bd126ac758 = function() { return logError(function (arg0, arg1) {
        arg0.arrayLayerCount = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_array_stride_89addb9ef89545a3 = function() { return logError(function (arg0, arg1) {
        arg0.arrayStride = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_aspect_e672528231f771cb = function() { return logError(function (arg0, arg1) {
        arg0.aspect = __wbindgen_enum_GpuTextureAspect[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_aspect_f5c27f8e9589644d = function() { return logError(function (arg0, arg1) {
        arg0.aspect = __wbindgen_enum_GpuTextureAspect[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_attributes_2ab28c57eed0dc3a = function() { return logError(function (arg0, arg1) {
        arg0.attributes = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_b_b2b86286be8253f1 = function() { return logError(function (arg0, arg1) {
        arg0.b = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_base_array_layer_a3268c17b424196f = function() { return logError(function (arg0, arg1) {
        arg0.baseArrayLayer = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_base_mip_level_7ac60a20e24c81b1 = function() { return logError(function (arg0, arg1) {
        arg0.baseMipLevel = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_beginning_of_pass_write_index_2de01bde51c7b0c4 = function() { return logError(function (arg0, arg1) {
        arg0.beginningOfPassWriteIndex = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_beginning_of_pass_write_index_87e36fb6887d3c1c = function() { return logError(function (arg0, arg1) {
        arg0.beginningOfPassWriteIndex = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_bind_group_layouts_7fedf360e81319eb = function() { return logError(function (arg0, arg1) {
        arg0.bindGroupLayouts = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_binding_030f427cbe0e3a55 = function() { return logError(function (arg0, arg1) {
        arg0.binding = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_binding_69fdec34b16b327b = function() { return logError(function (arg0, arg1) {
        arg0.binding = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_blend_c6896375c7f0119c = function() { return logError(function (arg0, arg1) {
        arg0.blend = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_box_5e651af64b5f1213 = function() { return logError(function (arg0, arg1) {
        arg0.box = __wbindgen_enum_ResizeObserverBoxOptions[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_buffer_b70ef3f40d503e25 = function() { return logError(function (arg0, arg1) {
        arg0.buffer = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_buffer_b79f2efcb24ba844 = function() { return logError(function (arg0, arg1) {
        arg0.buffer = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_buffer_c23b131bfa95f222 = function() { return logError(function (arg0, arg1) {
        arg0.buffer = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_buffers_14ec06929ea541ec = function() { return logError(function (arg0, arg1) {
        arg0.buffers = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_bytes_per_row_279f81f686787a9f = function() { return logError(function (arg0, arg1) {
        arg0.bytesPerRow = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_bytes_per_row_fbb55671d2ba86f2 = function() { return logError(function (arg0, arg1) {
        arg0.bytesPerRow = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_c213c871859d6500 = function() { return logError(function (arg0, arg1, arg2) {
        arg0[arg1 >>> 0] = arg2;
    }, arguments) };
    imports.wbg.__wbg_set_c2abbebe8b9ebee1 = function() { return handleError(function (arg0, arg1, arg2) {
        const ret = Reflect.set(arg0, arg1, arg2);
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_set_className_30cca9952180bfd1 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.className = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_clear_value_829dfd0db30aaeac = function() { return logError(function (arg0, arg1) {
        arg0.clearValue = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_code_09748e5373b711b2 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.code = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_color_96b2f28b4f51fceb = function() { return logError(function (arg0, arg1) {
        arg0.color = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_color_attachments_ee51f860224ee6dd = function() { return logError(function (arg0, arg1) {
        arg0.colorAttachments = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_color_formats_1ab6364cf6d288e9 = function() { return logError(function (arg0, arg1) {
        arg0.colorFormats = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_compare_61125878543846d0 = function() { return logError(function (arg0, arg1) {
        arg0.compare = __wbindgen_enum_GpuCompareFunction[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_compare_eb86f2890782b20b = function() { return logError(function (arg0, arg1) {
        arg0.compare = __wbindgen_enum_GpuCompareFunction[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_compute_e2902436ce2ed757 = function() { return logError(function (arg0, arg1) {
        arg0.compute = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_count_4d43f3f3ab7f952d = function() { return logError(function (arg0, arg1) {
        arg0.count = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_count_c555ce929443aa66 = function() { return logError(function (arg0, arg1) {
        arg0.count = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_cull_mode_4e0bb3799474c091 = function() { return logError(function (arg0, arg1) {
        arg0.cullMode = __wbindgen_enum_GpuCullMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_bias_clamp_5375d337b8b35cd8 = function() { return logError(function (arg0, arg1) {
        arg0.depthBiasClamp = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_bias_ea8b79f02442c9c7 = function() { return logError(function (arg0, arg1) {
        arg0.depthBias = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_bias_slope_scale_0493feedbe6ad438 = function() { return logError(function (arg0, arg1) {
        arg0.depthBiasSlopeScale = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_clear_value_20534499c6507e19 = function() { return logError(function (arg0, arg1) {
        arg0.depthClearValue = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_compare_00e8b65c01d4bf03 = function() { return logError(function (arg0, arg1) {
        arg0.depthCompare = __wbindgen_enum_GpuCompareFunction[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_fail_op_765de27464903fd0 = function() { return logError(function (arg0, arg1) {
        arg0.depthFailOp = __wbindgen_enum_GpuStencilOperation[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_load_op_33c128108a7dc8f1 = function() { return logError(function (arg0, arg1) {
        arg0.depthLoadOp = __wbindgen_enum_GpuLoadOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_or_array_layers_58d45a4c8cd4f655 = function() { return logError(function (arg0, arg1) {
        arg0.depthOrArrayLayers = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_depth_read_only_60990818c939df42 = function() { return logError(function (arg0, arg1) {
        arg0.depthReadOnly = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_depth_read_only_fae59572dd12c1c8 = function() { return logError(function (arg0, arg1) {
        arg0.depthReadOnly = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_depth_stencil_2e141a5dfe91878d = function() { return logError(function (arg0, arg1) {
        arg0.depthStencil = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_stencil_attachment_47273ec480dd9bb3 = function() { return logError(function (arg0, arg1) {
        arg0.depthStencilAttachment = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_depth_stencil_format_c9a577086cb44854 = function() { return logError(function (arg0, arg1) {
        arg0.depthStencilFormat = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_store_op_9cf32660e51edb87 = function() { return logError(function (arg0, arg1) {
        arg0.depthStoreOp = __wbindgen_enum_GpuStoreOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_depth_write_enabled_2757b4106a089684 = function() { return logError(function (arg0, arg1) {
        arg0.depthWriteEnabled = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_device_c2cb3231e445ef7c = function() { return logError(function (arg0, arg1) {
        arg0.device = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_dimension_0bc5536bd1965aea = function() { return logError(function (arg0, arg1) {
        arg0.dimension = __wbindgen_enum_GpuTextureDimension[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_dimension_c7429fee9721a104 = function() { return logError(function (arg0, arg1) {
        arg0.dimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_download_2b2acbea4c95302e = function() { return logError(function (arg0, arg1, arg2) {
        arg0.download = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_dst_factor_976f0a83fd6ab733 = function() { return logError(function (arg0, arg1) {
        arg0.dstFactor = __wbindgen_enum_GpuBlendFactor[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_end_of_pass_write_index_3cc5a7a3f6819a03 = function() { return logError(function (arg0, arg1) {
        arg0.endOfPassWriteIndex = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_end_of_pass_write_index_f82ebc8ed8ebaa34 = function() { return logError(function (arg0, arg1) {
        arg0.endOfPassWriteIndex = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_entries_01031c155d815ef1 = function() { return logError(function (arg0, arg1) {
        arg0.entries = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_entries_8f49811ca79d7dbf = function() { return logError(function (arg0, arg1) {
        arg0.entries = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_entry_point_1da27599bf796782 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.entryPoint = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_entry_point_670e208336b80723 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.entryPoint = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_entry_point_7e39bf2abe77ebae = function() { return logError(function (arg0, arg1, arg2) {
        arg0.entryPoint = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_external_texture_66700d1d2537a6de = function() { return logError(function (arg0, arg1) {
        arg0.externalTexture = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_fail_op_9de9bf69ac6682e3 = function() { return logError(function (arg0, arg1) {
        arg0.failOp = __wbindgen_enum_GpuStencilOperation[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_flip_y_8e10258813c55af9 = function() { return logError(function (arg0, arg1) {
        arg0.flipY = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_format_10a5222e02236027 = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_37627c6070d0ecfc = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_3c7d4bce3fb94de5 = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_47fd2845afca8e1a = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_72e1ce883fb57e05 = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_877a89e3431cb656 = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuVertexFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_format_ee418ce830040f4d = function() { return logError(function (arg0, arg1) {
        arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_fragment_616c1d1c0db9abd4 = function() { return logError(function (arg0, arg1) {
        arg0.fragment = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_front_face_a1a0e940bd9fa3d0 = function() { return logError(function (arg0, arg1) {
        arg0.frontFace = __wbindgen_enum_GpuFrontFace[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_g_9ab482dfe9422850 = function() { return logError(function (arg0, arg1) {
        arg0.g = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_has_dynamic_offset_21302a736944b6d9 = function() { return logError(function (arg0, arg1) {
        arg0.hasDynamicOffset = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_height_05e78c661a8e6366 = function() { return logError(function (arg0, arg1) {
        arg0.height = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_height_89110f48f7fd0817 = function() { return logError(function (arg0, arg1) {
        arg0.height = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_height_cd4d12f9029588ee = function() { return logError(function (arg0, arg1) {
        arg0.height = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_href_f8d82e7d83fbc1f1 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.href = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_id_6d16897f248a4f75 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.id = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_innerHTML_fb5a7e25198fc344 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.innerHTML = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_0b21604c6a585153 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_1b7e4bc9d67c38b4 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_2e55e1407bac5ba2 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_407c8b09134f4f1d = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_5dc53fac7117f697 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_8e88157a8e30ddcd = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_8edbc05494bffe0e = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_a56a46194be79e8d = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_a6c76bf653812d73 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_ae972d3c351c79ec = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_b1b0d28716686810 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_cabc4eccde1e89fd = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_cf1bc810a3bd9a59 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_d90e07589bdb8f1a = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_e69d774bf38947d2 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_f401ffe5fc8acb94 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_label_ff7c2cb9af49bf08 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.label = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_layout_3a36319a5990c8b7 = function() { return logError(function (arg0, arg1) {
        arg0.layout = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_layout_89fac8ffd04a0d55 = function() { return logError(function (arg0, arg1) {
        arg0.layout = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_layout_ac044d38ca30f520 = function() { return logError(function (arg0, arg1) {
        arg0.layout = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_load_op_d48e31970a7bdf9b = function() { return logError(function (arg0, arg1) {
        arg0.loadOp = __wbindgen_enum_GpuLoadOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_lod_max_clamp_150813b458d7989c = function() { return logError(function (arg0, arg1) {
        arg0.lodMaxClamp = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_lod_min_clamp_444adbc1645f8521 = function() { return logError(function (arg0, arg1) {
        arg0.lodMinClamp = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_mag_filter_4ce311d0e097cca4 = function() { return logError(function (arg0, arg1) {
        arg0.magFilter = __wbindgen_enum_GpuFilterMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_mapped_at_creation_34e7f793131eefbb = function() { return logError(function (arg0, arg1) {
        arg0.mappedAtCreation = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_mask_a51cdf9e56393e94 = function() { return logError(function (arg0, arg1) {
        arg0.mask = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_max_anisotropy_5be6e383b6e6632b = function() { return logError(function (arg0, arg1) {
        arg0.maxAnisotropy = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_min_binding_size_f9a65ac1a20ab955 = function() { return logError(function (arg0, arg1) {
        arg0.minBindingSize = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_min_filter_87ee94d6dcfdc3d8 = function() { return logError(function (arg0, arg1) {
        arg0.minFilter = __wbindgen_enum_GpuFilterMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_mip_level_2d7e962e91fd1c33 = function() { return logError(function (arg0, arg1) {
        arg0.mipLevel = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_mip_level_82be44e699a9cabf = function() { return logError(function (arg0, arg1) {
        arg0.mipLevel = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_mip_level_count_32bbfdc1aebc8dd3 = function() { return logError(function (arg0, arg1) {
        arg0.mipLevelCount = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_mip_level_count_79f47bf6140098e5 = function() { return logError(function (arg0, arg1) {
        arg0.mipLevelCount = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_mipmap_filter_1739c7c215847dc1 = function() { return logError(function (arg0, arg1) {
        arg0.mipmapFilter = __wbindgen_enum_GpuMipmapFilterMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_module_74f3d1c47da25794 = function() { return logError(function (arg0, arg1) {
        arg0.module = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_module_8ff6ea5431317fde = function() { return logError(function (arg0, arg1) {
        arg0.module = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_module_dae95bb56c7d6ee9 = function() { return logError(function (arg0, arg1) {
        arg0.module = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_multisample_156e854358e208ff = function() { return logError(function (arg0, arg1) {
        arg0.multisample = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_multisampled_775f1e38d554a0f4 = function() { return logError(function (arg0, arg1) {
        arg0.multisampled = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_offset_25f624abc0979ae4 = function() { return logError(function (arg0, arg1) {
        arg0.offset = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_offset_9cf47ca05ec82222 = function() { return logError(function (arg0, arg1) {
        arg0.offset = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_offset_9ed8011d53037f93 = function() { return logError(function (arg0, arg1) {
        arg0.offset = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_offset_d27243aad0b0b017 = function() { return logError(function (arg0, arg1) {
        arg0.offset = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_onerror_93ad0307f419751d = function() { return logError(function (arg0, arg1) {
        arg0.onerror = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_onload_e1aadd996e755e9c = function() { return logError(function (arg0, arg1) {
        arg0.onload = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_onmessage_ac099d3d55b27116 = function() { return logError(function (arg0, arg1) {
        arg0.onmessage = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_onuncapturederror_5abf5ded0c5c6c5f = function() { return logError(function (arg0, arg1) {
        arg0.onuncapturederror = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_operation_2ad26b5d94a70e63 = function() { return logError(function (arg0, arg1) {
        arg0.operation = __wbindgen_enum_GpuBlendOperation[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_origin_0b50b7c9d0cd0d2b = function() { return logError(function (arg0, arg1) {
        arg0.origin = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_origin_142f4ec35ba3f8da = function() { return logError(function (arg0, arg1) {
        arg0.origin = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_origin_39cb32dbeeb0475a = function() { return logError(function (arg0, arg1) {
        arg0.origin = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_pass_op_25209e5db7ec5d4b = function() { return logError(function (arg0, arg1) {
        arg0.passOp = __wbindgen_enum_GpuStencilOperation[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_power_preference_2f983dce6d983584 = function() { return logError(function (arg0, arg1) {
        arg0.powerPreference = __wbindgen_enum_GpuPowerPreference[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_premultiplied_alpha_16b28d8f8575df1b = function() { return logError(function (arg0, arg1) {
        arg0.premultipliedAlpha = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_primitive_cc91060b2752c577 = function() { return logError(function (arg0, arg1) {
        arg0.primitive = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_query_set_57ee4e9bc06075da = function() { return logError(function (arg0, arg1) {
        arg0.querySet = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_query_set_e258abc9e7072a65 = function() { return logError(function (arg0, arg1) {
        arg0.querySet = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_r_4943e4c720ff77ca = function() { return logError(function (arg0, arg1) {
        arg0.r = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_required_features_52447a9e50ed9b36 = function() { return logError(function (arg0, arg1) {
        arg0.requiredFeatures = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_resolve_target_28603a69bca08e48 = function() { return logError(function (arg0, arg1) {
        arg0.resolveTarget = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_resource_0b72a17db4105dcc = function() { return logError(function (arg0, arg1) {
        arg0.resource = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_rows_per_image_2388f2cfec4ea946 = function() { return logError(function (arg0, arg1) {
        arg0.rowsPerImage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_rows_per_image_d6b2e6d0385b8e27 = function() { return logError(function (arg0, arg1) {
        arg0.rowsPerImage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_sample_count_1cd165278e1081cb = function() { return logError(function (arg0, arg1) {
        arg0.sampleCount = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_sample_count_8b3966e653c36415 = function() { return logError(function (arg0, arg1) {
        arg0.sampleCount = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_sample_type_5656761d1d13c084 = function() { return logError(function (arg0, arg1) {
        arg0.sampleType = __wbindgen_enum_GpuTextureSampleType[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_sampler_9559ad3dd242f711 = function() { return logError(function (arg0, arg1) {
        arg0.sampler = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_shader_location_2ee098966925fd00 = function() { return logError(function (arg0, arg1) {
        arg0.shaderLocation = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_size_a43ef8b3ef024e2c = function() { return logError(function (arg0, arg1) {
        arg0.size = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_size_d3baf773adcc6357 = function() { return logError(function (arg0, arg1) {
        arg0.size = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_size_fadeb2bddc7e6f67 = function() { return logError(function (arg0, arg1) {
        arg0.size = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_source_d446ffccec7cce9a = function() { return logError(function (arg0, arg1) {
        arg0.source = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_src_factor_ebc4adbcb746fedc = function() { return logError(function (arg0, arg1) {
        arg0.srcFactor = __wbindgen_enum_GpuBlendFactor[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_stencil_back_51d5377faff8840b = function() { return logError(function (arg0, arg1) {
        arg0.stencilBack = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_clear_value_21847cbc9881e39b = function() { return logError(function (arg0, arg1) {
        arg0.stencilClearValue = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_front_115e8b375153cc55 = function() { return logError(function (arg0, arg1) {
        arg0.stencilFront = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_load_op_3531e7e23b9c735e = function() { return logError(function (arg0, arg1) {
        arg0.stencilLoadOp = __wbindgen_enum_GpuLoadOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_stencil_read_mask_6022bedf9e54ec0d = function() { return logError(function (arg0, arg1) {
        arg0.stencilReadMask = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_read_only_02efae715d872f3e = function() { return logError(function (arg0, arg1) {
        arg0.stencilReadOnly = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_read_only_beb27fbf4ca9b6e4 = function() { return logError(function (arg0, arg1) {
        arg0.stencilReadOnly = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_stencil_store_op_7b3259ed6b9d76ca = function() { return logError(function (arg0, arg1) {
        arg0.stencilStoreOp = __wbindgen_enum_GpuStoreOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_stencil_write_mask_294d575eb0e2fd6f = function() { return logError(function (arg0, arg1) {
        arg0.stencilWriteMask = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_step_mode_5b6d687e55df5dd0 = function() { return logError(function (arg0, arg1) {
        arg0.stepMode = __wbindgen_enum_GpuVertexStepMode[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_storage_texture_b2963724a23aca9b = function() { return logError(function (arg0, arg1) {
        arg0.storageTexture = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_store_op_e1b7633c5612534a = function() { return logError(function (arg0, arg1) {
        arg0.storeOp = __wbindgen_enum_GpuStoreOp[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_strip_index_format_6d0c95e2646c52d1 = function() { return logError(function (arg0, arg1) {
        arg0.stripIndexFormat = __wbindgen_enum_GpuIndexFormat[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_targets_9f867a93d09515a9 = function() { return logError(function (arg0, arg1) {
        arg0.targets = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_texture_08516f643ed9f7ef = function() { return logError(function (arg0, arg1) {
        arg0.texture = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_texture_5f5d866a27cda2f3 = function() { return logError(function (arg0, arg1) {
        arg0.texture = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_texture_fbeffa5f2e57db49 = function() { return logError(function (arg0, arg1) {
        arg0.texture = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_timestamp_writes_54b499e0902d7146 = function() { return logError(function (arg0, arg1) {
        arg0.timestampWrites = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_timestamp_writes_94da76b5f3fee792 = function() { return logError(function (arg0, arg1) {
        arg0.timestampWrites = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_topology_0ef9190b0c51fc78 = function() { return logError(function (arg0, arg1) {
        arg0.topology = __wbindgen_enum_GpuPrimitiveTopology[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_type_3b563491184d1c74 = function() { return logError(function (arg0, arg1) {
        arg0.type = __wbindgen_enum_GpuQueryType[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_type_3d1ac6cb9b3c2411 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.type = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_type_63fa4c18251f6545 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.type = getStringFromWasm0(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_set_type_657cd6d704dbc037 = function() { return logError(function (arg0, arg1) {
        arg0.type = __wbindgen_enum_GpuBufferBindingType[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_type_c9565dd4ebe21c60 = function() { return logError(function (arg0, arg1) {
        arg0.type = __wbindgen_enum_GpuSamplerBindingType[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_unclipped_depth_936bc9a32a318b94 = function() { return logError(function (arg0, arg1) {
        arg0.unclippedDepth = arg1 !== 0;
    }, arguments) };
    imports.wbg.__wbg_set_usage_500c45ebe8b0bbf2 = function() { return logError(function (arg0, arg1) {
        arg0.usage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_usage_9c6ccd6bcc15f735 = function() { return logError(function (arg0, arg1) {
        arg0.usage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_usage_b84e5d16af27594a = function() { return logError(function (arg0, arg1) {
        arg0.usage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_usage_e2790ec1205a5e27 = function() { return logError(function (arg0, arg1) {
        arg0.usage = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_vertex_9c9752039687305f = function() { return logError(function (arg0, arg1) {
        arg0.vertex = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_view_5aa6ed9f881b63f2 = function() { return logError(function (arg0, arg1) {
        arg0.view = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_view_820375e4a740874f = function() { return logError(function (arg0, arg1) {
        arg0.view = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_view_dimension_6ba3ac8e6bedbcb4 = function() { return logError(function (arg0, arg1) {
        arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_view_dimension_95e6461d131f7086 = function() { return logError(function (arg0, arg1) {
        arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
    }, arguments) };
    imports.wbg.__wbg_set_view_formats_6533614c7017475e = function() { return logError(function (arg0, arg1) {
        arg0.viewFormats = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_view_formats_ff46db459c40096d = function() { return logError(function (arg0, arg1) {
        arg0.viewFormats = arg1;
    }, arguments) };
    imports.wbg.__wbg_set_visibility_deca18896989c982 = function() { return logError(function (arg0, arg1) {
        arg0.visibility = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_width_07eabc802de7b030 = function() { return logError(function (arg0, arg1) {
        arg0.width = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_width_39f67bbfbb9437ba = function() { return logError(function (arg0, arg1) {
        arg0.width = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_width_dcc02c61dd01cff6 = function() { return logError(function (arg0, arg1) {
        arg0.width = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_write_mask_122c167c45bb2d8e = function() { return logError(function (arg0, arg1) {
        arg0.writeMask = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_x_be1ec46ce6627cfc = function() { return logError(function (arg0, arg1) {
        arg0.x = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_x_cc281962ce68ef00 = function() { return logError(function (arg0, arg1) {
        arg0.x = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_y_71fc9939d0375491 = function() { return logError(function (arg0, arg1) {
        arg0.y = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_y_7d6f1f0a01ce4000 = function() { return logError(function (arg0, arg1) {
        arg0.y = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_set_z_b316da2a41e7822f = function() { return logError(function (arg0, arg1) {
        arg0.z = arg1 >>> 0;
    }, arguments) };
    imports.wbg.__wbg_shaderSource_328f9044e2c98a85 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.shaderSource(arg1, getStringFromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_shaderSource_3d2fab949529ee31 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.shaderSource(arg1, getStringFromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_shiftKey_02a93ca3ce31a4f4 = function() { return logError(function (arg0) {
        const ret = arg0.shiftKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_shiftKey_e0b189884cc0d006 = function() { return logError(function (arg0) {
        const ret = arg0.shiftKey;
        _assertBoolean(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_signal_4db5aa055bf9eb9a = function() { return logError(function (arg0) {
        const ret = arg0.signal;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_size_beea1890c315fb17 = function() { return logError(function (arg0) {
        const ret = arg0.size;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_stack_0ed75d68575b0f3c = function() { return logError(function (arg0, arg1) {
        const ret = arg1.stack;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_start_90678d64025085fc = function() { return logError(function (arg0) {
        arg0.start();
    }, arguments) };
    imports.wbg.__wbg_static_accessor_GLOBAL_89e1d9ac6a1b250e = function() { return logError(function () {
        const ret = typeof global === 'undefined' ? null : global;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_static_accessor_GLOBAL_THIS_8b530f326a9e48ac = function() { return logError(function () {
        const ret = typeof globalThis === 'undefined' ? null : globalThis;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_static_accessor_SELF_6fdf4b64710cc91b = function() { return logError(function () {
        const ret = typeof self === 'undefined' ? null : self;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_static_accessor_WINDOW_b45bfc5a37f6cfa2 = function() { return logError(function () {
        const ret = typeof window === 'undefined' ? null : window;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_stencilFuncSeparate_ad00082d1407764d = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.stencilFuncSeparate(arg1 >>> 0, arg2 >>> 0, arg3, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilFuncSeparate_c7b312390e26ce2b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.stencilFuncSeparate(arg1 >>> 0, arg2 >>> 0, arg3, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilMaskSeparate_33c04cc9819cf3fa = function() { return logError(function (arg0, arg1, arg2) {
        arg0.stencilMaskSeparate(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilMaskSeparate_d23bea80f02b7026 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.stencilMaskSeparate(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilMask_092265b77fb26758 = function() { return logError(function (arg0, arg1) {
        arg0.stencilMask(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilMask_3fcd63c1452bf133 = function() { return logError(function (arg0, arg1) {
        arg0.stencilMask(arg1 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilOpSeparate_461a2229a3966f03 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.stencilOpSeparate(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_stencilOpSeparate_779b981c744101cd = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.stencilOpSeparate(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0, arg4 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_style_763a7ccfd47375da = function() { return logError(function (arg0) {
        const ret = arg0.style;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_submit_3ecd36be9abeba75 = function() { return logError(function (arg0, arg1) {
        arg0.submit(arg1);
    }, arguments) };
    imports.wbg.__wbg_target_1447f5d3a6fa6fe0 = function() { return logError(function (arg0) {
        const ret = arg0.target;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_texImage2D_17fddf27ffd77cad = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texImage2D_c6af39a17286ae67 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texImage2D_c83ec45089cb6aca = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texImage3D_16097b7bc5ed47b2 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10) {
        arg0.texImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8 >>> 0, arg9 >>> 0, arg10);
    }, arguments) };
    imports.wbg.__wbg_texImage3D_ee7dfa5b1ac49288 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10) {
        arg0.texImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8 >>> 0, arg9 >>> 0, arg10);
    }, arguments) };
    imports.wbg.__wbg_texParameteri_20dfff54dc2efc8b = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.texParameteri(arg1 >>> 0, arg2 >>> 0, arg3);
    }, arguments) };
    imports.wbg.__wbg_texParameteri_b2871a22f57e806d = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.texParameteri(arg1 >>> 0, arg2 >>> 0, arg3);
    }, arguments) };
    imports.wbg.__wbg_texStorage2D_4811fb3bb0b49a13 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.texStorage2D(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_texStorage3D_5919917ea9750a7b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.texStorage3D(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5, arg6);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_1c1567eb7be0a2e3 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_4fe6aa0c7b8c95e7 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_503392b41be632c4 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_76e5fae447bfa938 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_792909e33cf79c66 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_7d74ab027406c91e = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_e5b34c834429854f = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage2D_f4371b57921083fc = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9) {
        arg0.texSubImage2D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7 >>> 0, arg8 >>> 0, arg9);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_0469eaf732fcf971 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_3c48b2baa8fcb5a7 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_3d41e4705f28fcdf = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_5da176b9ea3450cc = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_7ae61e649837baf9 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_cae0d1ae1c1b302f = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_texSubImage3D_d754378ef91c5740 = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9, arg10, arg11) {
        arg0.texSubImage3D(arg1 >>> 0, arg2, arg3, arg4, arg5, arg6, arg7, arg8, arg9 >>> 0, arg10 >>> 0, arg11);
    }, arguments) };
    imports.wbg.__wbg_then_4f46f6544e6b4a28 = function() { return logError(function (arg0, arg1) {
        const ret = arg0.then(arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_then_70d05cf780a18d77 = function() { return logError(function (arg0, arg1, arg2) {
        const ret = arg0.then(arg1, arg2);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_touches_bec8a0e164b02c16 = function() { return logError(function (arg0) {
        const ret = arg0.touches;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_uniform1f_dc1f40fa4fe4f813 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.uniform1f(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_uniform1f_faef7d3063c804a5 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.uniform1f(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_uniform1i_23e72424961ee8d0 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.uniform1i(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_uniform1i_fe4307a416c7e7aa = function() { return logError(function (arg0, arg1, arg2) {
        arg0.uniform1i(arg1, arg2);
    }, arguments) };
    imports.wbg.__wbg_uniform1ui_babec07bde75babc = function() { return logError(function (arg0, arg1, arg2) {
        arg0.uniform1ui(arg1, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_uniform2fv_521be9a64754918f = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform2fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform2fv_e21788ee7ca3637c = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform2fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform2iv_50dd63fc6725d6fd = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform2iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform2iv_50eaeeb577f51906 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform2iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform2uiv_7b1c61d3c56d3e99 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform2uiv(arg1, getArrayU32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform3fv_67e6d231080ed0fe = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform3fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform3fv_fe25be1649558ef6 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform3fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform3iv_1ad1853ab689cedd = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform3iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform3iv_2f504db8b161a418 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform3iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform3uiv_af1afdec15d2f4cb = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform3uiv(arg1, getArrayU32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform4f_1a91220506c6deb9 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.uniform4f(arg1, arg2, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_uniform4f_20fb539ec550057e = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.uniform4f(arg1, arg2, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_uniform4fv_774683195427a16f = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform4fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform4fv_8fd48d16c1040c6a = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform4fv(arg1, getArrayF32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform4iv_14ae50e95d0c0a95 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform4iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform4iv_fc67fcc83c5f9bb5 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform4iv(arg1, getArrayI32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniform4uiv_21787f24b518f9b6 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniform4uiv(arg1, getArrayU32FromWasm0(arg2, arg3));
    }, arguments) };
    imports.wbg.__wbg_uniformBlockBinding_13f162c6042da330 = function() { return logError(function (arg0, arg1, arg2, arg3) {
        arg0.uniformBlockBinding(arg1, arg2 >>> 0, arg3 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix2fv_5034b9f08dae457a = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix2fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix2fv_d86a984acb018044 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix2fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix2x3fv_340e377cf26e3d51 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix2x3fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix2x4fv_f6c23db97fd32c1e = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix2x4fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix3fv_45ee220dfb318eee = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix3fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix3fv_f1dc98883eb1517b = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix3fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix3x2fv_c0beb22ddafb0301 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix3x2fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix3x4fv_e241661804258add = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix3x4fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix4fv_63f61978cce968a1 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix4fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix4fv_cd1d17a56be10e10 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix4fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix4x2fv_a0946d69e8ddd199 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix4x2fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_uniformMatrix4x3fv_5603db3da9f865f3 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.uniformMatrix4x3fv(arg1, arg2 !== 0, getArrayF32FromWasm0(arg3, arg4));
    }, arguments) };
    imports.wbg.__wbg_unmap_2903d5b193373f12 = function() { return logError(function (arg0) {
        arg0.unmap();
    }, arguments) };
    imports.wbg.__wbg_unobserve_24ae1884e7f19a37 = function() { return logError(function (arg0, arg1) {
        arg0.unobserve(arg1);
    }, arguments) };
    imports.wbg.__wbg_usage_7b00ab14a235fa77 = function() { return logError(function (arg0) {
        const ret = arg0.usage;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_useProgram_20101ed5f7e0d637 = function() { return logError(function (arg0, arg1) {
        arg0.useProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_useProgram_3cc28f936528f842 = function() { return logError(function (arg0, arg1) {
        arg0.useProgram(arg1);
    }, arguments) };
    imports.wbg.__wbg_userAgent_b20949aa6be940a6 = function() { return handleError(function (arg0, arg1) {
        const ret = arg1.userAgent;
        const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len1 = WASM_VECTOR_LEN;
        getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
        getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    }, arguments) };
    imports.wbg.__wbg_valueOf_5b8b5499bd5876b1 = function() { return logError(function (arg0) {
        const ret = arg0.valueOf();
        return ret;
    }, arguments) };
    imports.wbg.__wbg_value_692627309814bb8c = function() { return logError(function (arg0) {
        const ret = arg0.value;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_vertexAttribDivisorANGLE_3a443d9cd5cb1779 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.vertexAttribDivisorANGLE(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_vertexAttribDivisor_a03c25c88e81ab48 = function() { return logError(function (arg0, arg1, arg2) {
        arg0.vertexAttribDivisor(arg1 >>> 0, arg2 >>> 0);
    }, arguments) };
    imports.wbg.__wbg_vertexAttribIPointer_0f420eb5eb833c11 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.vertexAttribIPointer(arg1 >>> 0, arg2, arg3 >>> 0, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_vertexAttribPointer_316e3d795c40b758 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.vertexAttribPointer(arg1 >>> 0, arg2, arg3 >>> 0, arg4 !== 0, arg5, arg6);
    }, arguments) };
    imports.wbg.__wbg_vertexAttribPointer_4c4826c855c381d0 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
        arg0.vertexAttribPointer(arg1 >>> 0, arg2, arg3 >>> 0, arg4 !== 0, arg5, arg6);
    }, arguments) };
    imports.wbg.__wbg_videoHeight_def6cf5c7e9c30d2 = function() { return logError(function (arg0) {
        const ret = arg0.videoHeight;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_videoWidth_87a99790dd38aca1 = function() { return logError(function (arg0) {
        const ret = arg0.videoWidth;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_viewport_6e8b657130b529c0 = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.viewport(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_viewport_774feeb955171e3d = function() { return logError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.viewport(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbg_visibilityState_11d45ba98cf4b288 = function() { return logError(function (arg0) {
        const ret = arg0.visibilityState;
        return (__wbindgen_enum_VisibilityState.indexOf(ret) + 1 || 3) - 1;
    }, arguments) };
    imports.wbg.__wbg_warn_1d74dddbe2fd1dbb = function() { return logError(function (arg0) {
        console.warn(arg0);
    }, arguments) };
    imports.wbg.__wbg_webkitExitFullscreen_85426cef5e755dfa = function() { return logError(function (arg0) {
        arg0.webkitExitFullscreen();
    }, arguments) };
    imports.wbg.__wbg_webkitFullscreenElement_a9ca38b7214d1567 = function() { return logError(function (arg0) {
        const ret = arg0.webkitFullscreenElement;
        return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    }, arguments) };
    imports.wbg.__wbg_webkitRequestFullscreen_23664c63833ff0e5 = function() { return logError(function (arg0) {
        arg0.webkitRequestFullscreen();
    }, arguments) };
    imports.wbg.__wbg_wgslLanguageFeatures_573953bc7ddeb467 = function() { return logError(function (arg0) {
        const ret = arg0.wgslLanguageFeatures;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_090e6b3d1ff9ccc4 = function() { return logError(function (arg0) {
        const ret = arg0.width;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_34efee32730870e4 = function() { return logError(function (arg0) {
        const ret = arg0.width;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_967547139c9b34af = function() { return logError(function (arg0) {
        const ret = arg0.width;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_9ea2df52b5d2c909 = function() { return logError(function (arg0) {
        const ret = arg0.width;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_cd308a6e89422ce8 = function() { return logError(function (arg0) {
        const ret = arg0.width;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_d02e5c8cc6e335b7 = function() { return logError(function (arg0) {
        const ret = arg0.width;
        return ret;
    }, arguments) };
    imports.wbg.__wbg_width_ea1fd9c96a94fcda = function() { return logError(function (arg0) {
        const ret = arg0.width;
        _assertNum(ret);
        return ret;
    }, arguments) };
    imports.wbg.__wbg_writeBuffer_1897edb8e6677e9a = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
        arg0.writeBuffer(arg1, arg2, arg3, arg4, arg5);
    }, arguments) };
    imports.wbg.__wbg_writeTexture_e6008247063eadbf = function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
        arg0.writeTexture(arg1, arg2, arg3, arg4);
    }, arguments) };
    imports.wbg.__wbindgen_cast_0a3124bc0af280a3 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4622, function: Function { arguments: [], shim_idx: 4492, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h34a302fffd7475ab, wasm_bindgen__convert__closures_____invoke__h5d646e335b3cd148);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_0d23c63e1d8705ee = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 304, function: Function { arguments: [NamedExternref("PromiseRejectionEvent")], shim_idx: 230, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h9168ae6748ad94a1, wasm_bindgen__convert__closures_____invoke__h95d92b2488706c6d);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_1b6bdc7712d03655 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4621, function: Function { arguments: [NamedExternref("Event")], shim_idx: 4496, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h9a5b539c5f7cdfa8, wasm_bindgen__convert__closures_____invoke__h623dc9940f4cd473);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_2241b6af4c4b2941 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(String) -> Externref`.
        const ret = getStringFromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_4625c577ab2ec9ee = function() { return logError(function (arg0) {
        // Cast intrinsic for `U64 -> Externref`.
        const ret = BigInt.asUintN(64, arg0);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_601302be717329e3 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4625, function: Function { arguments: [NamedExternref("KeyboardEvent")], shim_idx: 4498, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h33828f00aa497f1f, wasm_bindgen__convert__closures_____invoke__h86c38f1f54b0ba3d);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_7c316abdc43840a3 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(U32)) -> NamedExternref("Uint32Array")`.
        const ret = getArrayU32FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_902d5afb02c7b503 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4619, function: Function { arguments: [NamedExternref("WheelEvent")], shim_idx: 4495, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__hf07921c48a3504e9, wasm_bindgen__convert__closures_____invoke__h61b1c91b2f136076);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_9575fb55a66c262b = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(I32)) -> NamedExternref("Int32Array")`.
        const ret = getArrayI32FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_9ae0607507abb057 = function() { return logError(function (arg0) {
        // Cast intrinsic for `I64 -> Externref`.
        const ret = arg0;
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_9c4e831c750132ac = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 303, function: Function { arguments: [NamedExternref("ErrorEvent")], shim_idx: 231, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h42d81a367cce0b19, wasm_bindgen__convert__closures_____invoke__h2c55e1b3661234d1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_a34b651fdc681ac5 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4701, function: Function { arguments: [Externref], shim_idx: 4702, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h4f13dba1d3d5a332, wasm_bindgen__convert__closures_____invoke__h8d992b91c2547904);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_b022e71bdfcdb7ea = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4623, function: Function { arguments: [NamedExternref("PointerEvent")], shim_idx: 4493, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h908295bfd6620164, wasm_bindgen__convert__closures_____invoke__h0c4526cb3ba37ce0);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_b29cd6aab96a1efa = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 1122, function: Function { arguments: [NamedExternref("GPUUncapturedErrorEvent")], shim_idx: 1195, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h1b988a841b1e80de, wasm_bindgen__convert__closures_____invoke__h42195e2461e56752);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_bbb4883c6389f1de = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(U16)) -> NamedExternref("Uint16Array")`.
        const ret = getArrayU16FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_cb9088102bce6b30 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(U8)) -> NamedExternref("Uint8Array")`.
        const ret = getArrayU8FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_cd07b1914aa3d62c = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(F32)) -> NamedExternref("Float32Array")`.
        const ret = getArrayF32FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_d30386d431df59b7 = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4624, function: Function { arguments: [NamedExternref("Array<any>")], shim_idx: 4494, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h1d0b856cdea82a42, wasm_bindgen__convert__closures_____invoke__hf0244ae490588fa9);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_d6cd19b81560fd6e = function() { return logError(function (arg0) {
        // Cast intrinsic for `F64 -> Externref`.
        const ret = arg0;
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_e47ceb6027f5c92c = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(I16)) -> NamedExternref("Int16Array")`.
        const ret = getArrayI16FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_fd491e0efcb2f2fc = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4620, function: Function { arguments: [NamedExternref("FocusEvent")], shim_idx: 4497, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h73e6397dc767040a, wasm_bindgen__convert__closures_____invoke__h5180a1287e4767a2);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_fdf16c0c8a95294b = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Closure(Closure { dtor_idx: 4626, function: Function { arguments: [NamedExternref("Array<any>"), NamedExternref("ResizeObserver")], shim_idx: 4499, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
        const ret = makeMutClosure(arg0, arg1, wasm.wasm_bindgen__closure__destroy__h40424032c8ac28de, wasm_bindgen__convert__closures_____invoke__he0beffeb50b1b0cf);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_cast_feefb5fadd6457fd = function() { return logError(function (arg0, arg1) {
        // Cast intrinsic for `Ref(Slice(I8)) -> NamedExternref("Int8Array")`.
        const ret = getArrayI8FromWasm0(arg0, arg1);
        return ret;
    }, arguments) };
    imports.wbg.__wbindgen_init_externref_table = function() {
        const table = wasm.__wbindgen_externrefs;
        const offset = table.grow(4);
        table.set(0, undefined);
        table.set(offset + 0, undefined);
        table.set(offset + 1, null);
        table.set(offset + 2, true);
        table.set(offset + 3, false);
        ;
    };

    return imports;
}

function __wbg_finalize_init(instance, module) {
    wasm = instance.exports;
    __wbg_init.__wbindgen_wasm_module = module;
    cachedDataViewMemory0 = null;
    cachedFloat32ArrayMemory0 = null;
    cachedInt16ArrayMemory0 = null;
    cachedInt32ArrayMemory0 = null;
    cachedInt8ArrayMemory0 = null;
    cachedUint16ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;


    wasm.__wbindgen_start();
    return wasm;
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (typeof module !== 'undefined') {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();

    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }

    const instance = new WebAssembly.Instance(module, imports);

    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (typeof module_or_path !== 'undefined') {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (typeof module_or_path === 'undefined') {
        module_or_path = new URL('hycad_app_cloud_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync };
export default __wbg_init;
