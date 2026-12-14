// The world After Effects expressions see, built over a composition whose
// properties `js.rs` has replaced by `{"$p": id, "d": dims, "x": source}`.
// A property's own value comes from Rust (`__raw(id, frame)`, a path flat
// as [closed, n, vertices…, in tangents…, out tangents…]) and its key
// frames from `__keys(id)`; both count in its layer's frames. Times here
// are a composition's seconds, as `time` is in an expression.
//
// Not strict: expressions run inside `with`, over scopes that are plain
// data properties so that an expression's own `var` and assignments land
// where it expects.

var __fr = 30;
var __now = [];
var __byId = [];
var __compsByName = {};
// The random numbers of the expression that runs: `__next` steps
// `__seed`; `__seedId` is its property, and `__seedOffset` what its
// `seedRandom` last set, which shifts `wiggle` too.
var __seed = 1;
var __seedId = 0;
var __seedOffset = 0;

// A file bakes the same values on every run and on every machine, so
// nothing an expression can reach reads the clock or the process's
// timezone: `Math.random` steps the seeded numbers `random` does, `Date`
// with no argument and `Date.now` are 1970's first instant,
// `performance.now` is 0, and local time is UTC (its getters, setters,
// strings, a date built from parts and a date-time read with no zone).
Math.random = function () { return __next(); };
globalThis.Date = (function (RealDate) {
  var P = RealDate.prototype;
  var zoneOffset = P.getTimezoneOffset;
  // A date-time with no zone is read as local time: as UTC, it is that
  // many minutes off. A date alone, or one naming its zone, is kept.
  function parse(s) {
    var t = RealDate.parse(s);
    s = String(s).trim();
    if (t !== t || /^[+-]?\d{4,6}(-\d\d(-\d\d)?)?$/.test(s) ||
        /(Z|[+-]\d\d:?\d\d|\b(GMT|UTC|UT|[ECMP][SD]T)\b.*)$/i.test(s)) {
      return t;
    }
    return t - zoneOffset.call(new RealDate(t)) * 60000;
  }
  ["FullYear", "Month", "Date", "Hours", "Minutes", "Seconds", "Milliseconds"].forEach(function (n) {
    P["get" + n] = P["getUTC" + n];
    P["set" + n] = P["setUTC" + n];
  });
  P.getDay = P.getUTCDay;
  P.getYear = function () { return this.getUTCFullYear() - 1900; };
  P.setYear = function (y) {
    y = Number(y);
    return this.setUTCFullYear(y >= 0 && y <= 99 ? 1900 + Math.trunc(y) : y);
  };
  P.getTimezoneOffset = function () { return 0; };
  P.toString = P.toLocaleString = P.toUTCString;
  P.toDateString = P.toLocaleDateString = function () { return this.toUTCString().slice(0, 16); };
  P.toTimeString = P.toLocaleTimeString = function () { return this.toUTCString().slice(17); };
  function Date() {
    var a = arguments;
    var d = !a.length ? new RealDate(0)
      : a.length > 1 ? new RealDate(RealDate.UTC.apply(null, a))
      : typeof a[0] === "string" ? new RealDate(parse(a[0]))
      : new RealDate(a[0]);
    return new.target ? d : d.toString();
  }
  Date.prototype = P;
  P.constructor = Date;
  Date.now = function () { return 0; };
  Date.UTC = RealDate.UTC;
  Date.parse = parse;
  return Date;
})(Date);
// QuickJS's `performance.now` is read-only: the whole object is replaced.
Object.defineProperty(globalThis, "performance", {
  value: { now: function () { return 0; } },
  writable: true,
  configurable: true,
});

function __time() {
  return __now.length ? __now[__now.length - 1] : 0;
}

function __frame(layer, t) {
  var st = layer ? layer.__st : 0, sr = layer ? layer.__sr : 1;
  return (t * __fr - st) / sr;
}

function __secs(layer, frame) {
  var st = layer ? layer.__st : 0, sr = layer ? layer.__sr : 1;
  return (frame * sr + st) / __fr;
}

// ---- Values -------------------------------------------------------------

function Path(v, i, o, closed) {
  this.v = v;
  this.i = i;
  this.o = o;
  this.c = !!closed;
}

function __copyPoints(list) {
  var out = [];
  for (var k = 0; k < list.length; k++) out.push([list[k][0], list[k][1]]);
  return out;
}

function __pathFromFlat(a) {
  var n = a[1] | 0, v = [], i = [], o = [];
  for (var k = 0; k < n; k++) {
    v.push([a[2 + 2 * k], a[3 + 2 * k]]);
    i.push([a[2 + 2 * n + 2 * k], a[3 + 2 * n + 2 * k]]);
    o.push([a[2 + 4 * n + 2 * k], a[3 + 4 * n + 2 * k]]);
  }
  return new Path(v, i, o, a[0] !== 0);
}

function __pathToFlat(p) {
  var n = p.v.length, out = [p.c ? 1 : 0, n];
  var lists = [p.v, p.i, p.o];
  for (var l = 0; l < 3; l++) {
    for (var k = 0; k < n; k++) {
      var q = lists[l][k] || [0, 0];
      out.push(+q[0] || 0, +q[1] || 0);
    }
  }
  return out;
}

function __cubic(p0, p1, p2, p3, u) {
  var w = 1 - u;
  var a = w * w * w, b = 3 * w * w * u, c = 3 * w * u * u, d = u * u * u;
  return [
    a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
    a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
  ];
}

function __cubicSlope(p0, p1, p2, p3, u) {
  var w = 1 - u;
  return [
    3 * w * w * (p1[0] - p0[0]) + 6 * w * u * (p2[0] - p1[0]) + 3 * u * u * (p3[0] - p2[0]),
    3 * w * w * (p1[1] - p0[1]) + 6 * w * u * (p2[1] - p1[1]) + 3 * u * u * (p3[1] - p2[1]),
  ];
}

var __STEPS = 32;

Path.prototype.__table = function () {
  if (this.__t) return this.__t;
  var segs = [], total = 0, n = this.v.length;
  var count = this.c ? n : n - 1;
  for (var k = 0; k < count; k++) {
    var a = this.v[k], b = this.v[(k + 1) % n];
    var o = this.o[k] || [0, 0], i = this.i[(k + 1) % n] || [0, 0];
    var p = [a, [a[0] + o[0], a[1] + o[1]], [b[0] + i[0], b[1] + i[1]], b];
    var lens = [0], prev = a, len = 0;
    for (var s = 1; s <= __STEPS; s++) {
      var q = __cubic(p[0], p[1], p[2], p[3], s / __STEPS);
      len += Math.hypot(q[0] - prev[0], q[1] - prev[1]);
      lens.push(len);
      prev = q;
    }
    segs.push({ p: p, lens: lens, start: total, len: len });
    total += len;
  }
  this.__t = { segs: segs, total: total };
  return this.__t;
};

// The segment and its parameter `pct` of the way along the path.
Path.prototype.__along = function (pct) {
  var table = this.__table();
  if (!table.segs.length) return null;
  pct = Math.min(1, Math.max(0, +__u(pct) || 0));
  var target = pct * table.total, seg = table.segs[table.segs.length - 1];
  for (var k = 0; k < table.segs.length; k++) {
    if (table.segs[k].start + table.segs[k].len >= target) {
      seg = table.segs[k];
      break;
    }
  }
  var local = target - seg.start, s = 1;
  while (s < __STEPS && seg.lens[s] < local) s++;
  // Within the step, the parameter whose distance from the step's start
  // makes up the rest: a parameter is not a length, even on a line.
  var p = seg.p, lo = (s - 1) / __STEPS, hi = s / __STEPS;
  var from = __cubic(p[0], p[1], p[2], p[3], lo), rest = local - seg.lens[s - 1];
  if (!(rest > 0)) return { p: p, u: lo };
  for (var k = 0; k < 40; k++) {
    var mid = (lo + hi) / 2, q = __cubic(p[0], p[1], p[2], p[3], mid);
    if (Math.hypot(q[0] - from[0], q[1] - from[1]) < rest) lo = mid;
    else hi = mid;
  }
  return { p: p, u: (lo + hi) / 2 };
};

Path.prototype.points = function () {
  return __copyPoints(this.v);
};
Path.prototype.inTangents = function () {
  return __copyPoints(this.i);
};
Path.prototype.outTangents = function () {
  return __copyPoints(this.o);
};
Path.prototype.isClosed = function () {
  return this.c;
};
Path.prototype.pointOnPath = function (pct) {
  var at = this.__along(pct === undefined ? 0.5 : pct);
  if (!at) return this.v.length ? [this.v[0][0], this.v[0][1]] : [0, 0];
  return __cubic(at.p[0], at.p[1], at.p[2], at.p[3], at.u);
};
Path.prototype.tangentOnPath = function (pct) {
  var at = this.__along(pct === undefined ? 0.5 : pct);
  if (!at) return [0, 0];
  var d = __cubicSlope(at.p[0], at.p[1], at.p[2], at.p[3], at.u);
  var l = Math.hypot(d[0], d[1]);
  if (!(l > 1e-12)) {
    d = [at.p[3][0] - at.p[0][0], at.p[3][1] - at.p[0][1]];
    l = Math.hypot(d[0], d[1]);
  }
  return l > 1e-12 ? [d[0] / l, d[1] / l] : [0, 0];
};
Path.prototype.normalOnPath = function (pct) {
  var t = this.tangentOnPath(pct);
  return [-t[1], t[0]];
};

function createPath(points, inTangents, outTangents, isClosed) {
  points = __u(points) || [];
  var zeros = function () {
    var z = [];
    for (var k = 0; k < points.length; k++) z.push([0, 0]);
    return z;
  };
  var pick = function (list) {
    list = __u(list);
    return list && list.length ? __copyPoints(list) : zeros();
  };
  return new Path(
    __copyPoints(points),
    pick(inTangents),
    pick(outTangents),
    isClosed === undefined ? true : !!isClosed
  );
}

function __copy(v) {
  return Array.isArray(v) ? v.slice() : v;
}

// ---- Properties ---------------------------------------------------------

function Prop(node, layer, parent, name) {
  this.id = node.$p;
  this.d = node.d | 0;
  this.isPath = !!node.path;
  this.src = typeof node.x === "string" ? node.x : null;
  this.layer = layer;
  this.__parent = parent;
  this.name = name;
  this.memo = {};
  this.busy = false;
}

// A position written as separate x and y.
function Joined(parts, layer, parent, name) {
  this.parts = parts;
  this.layer = layer;
  this.__parent = parent;
  this.name = name;
  this.d = parts.length;
  this.isPath = false;
  this.src = null;
}
Joined.prototype = Object.create(Prop.prototype);
Joined.prototype.constructor = Joined;

function __prop(node, layer, parent, name) {
  if (!node || typeof node !== "object" || typeof node.$p !== "number") return undefined;
  var p = __byId[node.$p];
  if (!p) {
    p = new Prop(node, layer, parent, name);
    __byId[node.$p] = p;
  }
  return p;
}

function __rawAt(p, t) {
  var a = __raw(p.id, __frame(p.layer, t));
  if (p.isPath) return __pathFromFlat(a);
  return a.length === 1 ? a[0] : a;
}

// The value `p` shows at `t`, with its expression. A property asked for
// while its own expression runs, or whose expression fails when another
// one reads it, gives its own value.
function __val(p, t) {
  if (p.parts) {
    var out = [];
    for (var k = 0; k < p.parts.length; k++) out.push(+__u(__val(p.parts[k], t)));
    return out;
  }
  if (!p.src || p.busy) return __rawAt(p, t);
  if (Object.prototype.hasOwnProperty.call(p.memo, t)) return __copy(p.memo[t]);
  var v;
  try {
    v = __run(p, t);
  } catch (e) {
    v = __rawAt(p, t);
  }
  p.memo[t] = v;
  return __copy(v);
}

function __fn(p) {
  if (p.fn) return p.fn;
  if (/\$bm_rt\b/.test(p.src)) {
    p.fn = new Function("__ctx", "__src", "var $bm_rt;\nwith (__ctx) {\n" + p.src + "\n}\nreturn $bm_rt;");
  } else {
    p.fn = new Function("__ctx", "__src", "with (__ctx) { return eval(__src); }");
  }
  return p.fn;
}

function __run(p, t) {
  var fn = __fn(p);
  p.busy = true;
  __now.push(t);
  var seed = __seed, seedId = __seedId, seedOffset = __seedOffset;
  __seedId = p.id;
  __seedOffset = 0;
  __seed = __hashSeed(p.id, 0, t);
  try {
    var ctx = Object.create(__scope(p));
    ctx.time = t;
    ctx.value = __rawAt(p, t);
    if (p.motion === undefined) p.motion = /\b(velocity|speed)\b/.test(p.src);
    if (p.motion) {
      ctx.velocity = p.velocityAtTime(t);
      ctx.speed = p.speedAtTime(t);
    }
    return __result(p, fn(ctx, p.src), t);
  } finally {
    __seed = seed;
    __seedId = seedId;
    __seedOffset = seedOffset;
    __now.pop();
    p.busy = false;
  }
}

// What an expression gave, as a value of its property.
function __result(p, r, t) {
  if (r instanceof Prop) r = __val(r, t);
  if (typeof r === "boolean") r = r ? 1 : 0;
  if (p.isPath) {
    if (r instanceof Path) return r;
    throw new TypeError("a path's expression gave " + (r === undefined ? "nothing" : "no path"));
  }
  if (typeof r === "number") {
    if (p.d <= 1) return r;
    throw new TypeError("it gave one number for a value of " + p.d);
  }
  if (Array.isArray(r)) {
    var out = [];
    for (var k = 0; k < r.length; k++) {
      var x = __u(r[k]);
      if (typeof x === "boolean") x = x ? 1 : 0;
      if (typeof x !== "number") throw new TypeError("it gave a list holding " + typeof x);
      out.push(x);
    }
    if (p.d <= 1) {
      if (!out.length) throw new TypeError("it gave an empty list");
      return out[0];
    }
    if (out.length < p.d) {
      var own = __rawAt(p, t);
      for (var j = out.length; j < p.d; j++) {
        // An own value shorter than the property pads with 0 too.
        var v = Array.isArray(own) ? own[j] : undefined;
        out.push(typeof v === "number" ? v : 0);
      }
    }
    return out.slice(0, p.d);
  }
  throw new TypeError("it gave " + (r === undefined ? "nothing" : "a " + typeof r));
}

function __u(x) {
  if (x instanceof Prop) return x.value;
  if (typeof x === "boolean") return x ? 1 : 0;
  return x;
}

Prop.prototype.at = function (t) {
  return __val(this, t === undefined ? __time() : +__u(t));
};
Object.defineProperty(Prop.prototype, "value", {
  get: function () {
    return this.at();
  },
});
Object.defineProperty(Prop.prototype, "length", {
  get: function () {
    var v = this.at();
    return Array.isArray(v) ? v.length : 1;
  },
});
[0, 1, 2, 3].forEach(function (k) {
  Object.defineProperty(Prop.prototype, k, {
    get: function () {
      var v = this.at();
      return Array.isArray(v) ? v[k] : k === 0 ? v : undefined;
    },
  });
});
Prop.prototype.valueOf = function () {
  return this.at();
};
Prop.prototype.toString = function () {
  return String(this.at());
};
Prop.prototype.valueAtTime = function (t) {
  return this.at(t);
};
Prop.prototype.velocityAtTime = function (t) {
  t = t === undefined ? __time() : +__u(t);
  var h = 0.001;
  return div(sub(this.at(t), this.at(t - h)), h);
};
Prop.prototype.speedAtTime = function (t) {
  return length(this.velocityAtTime(t));
};
Object.defineProperty(Prop.prototype, "velocity", {
  get: function () {
    return this.velocityAtTime();
  },
});
Object.defineProperty(Prop.prototype, "speed", {
  get: function () {
    return this.speedAtTime();
  },
});
Prop.prototype.__keyTimes = function () {
  if (this.__kt) return this.__kt;
  var owner = this.parts ? this.parts[0] : this;
  var frames = __keys(owner.id), out = [];
  for (var k = 0; k < frames.length; k++) out.push(__secs(this.layer, frames[k]));
  this.__kt = out;
  return out;
};
Object.defineProperty(Prop.prototype, "numKeys", {
  get: function () {
    return this.__keyTimes().length;
  },
});
Prop.prototype.key = function (n) {
  var times = this.__keyTimes();
  n = n | 0;
  if (n < 1 || n > times.length) throw new RangeError("there is no key " + n);
  var t = times[n - 1];
  return { index: n, time: t, value: this.at(t) };
};
Prop.prototype.nearestKey = function (t) {
  var times = this.__keyTimes();
  if (!times.length) throw new RangeError("there are no keys");
  t = t === undefined ? __time() : +__u(t);
  var best = 0;
  for (var k = 1; k < times.length; k++) {
    if (Math.abs(times[k] - t) < Math.abs(times[best] - t)) best = k;
  }
  return this.key(best + 1);
};
Prop.prototype.propertyGroup = function (n) {
  var g = this;
  n = n === undefined ? 1 : n | 0;
  for (var k = 0; k < n; k++) {
    g = g.__parent;
    if (!g) throw new RangeError("there is no group " + n + " above " + this.name);
  }
  return g;
};

// After the last key (`out`) or before the first, the keys again.
Prop.prototype.__loop = function (out, type, count, duration, t) {
  var self = this;
  var v = function (x) {
    return self.at(x);
  };
  type = String(__u(type) || "cycle").toLowerCase();
  t = t === undefined ? __time() : +__u(t);
  var times = this.__keyTimes();
  if (times.length < 2) return v(t);
  var first = times[0], last = times[times.length - 1];
  count = +__u(count) || 0;
  var h = 0.001;
  if (out) {
    if (t <= last) return v(t);
    if (type === "continue") {
      if (this.isPath) return v(last);
      return sum(v(last), mul(div(sub(v(last), v(last - h)), h), t - last));
    }
    var start = duration
      ? Math.max(first, last - duration)
      : count > 0
        ? times[Math.max(0, times.length - 1 - count)]
        : first;
    var period = last - start;
    if (!(period > 0)) return v(t);
    var span = t - last, n = Math.floor(span / period), r = span - n * period;
    if (type === "pingpong") return n % 2 === 0 ? v(last - r) : v(start + r);
    if (type === "offset" && !this.isPath) return sum(v(start + r), mul(sub(v(last), v(start)), n + 1));
    return v(start + r);
  }
  if (t >= first) return v(t);
  if (type === "continue") {
    if (this.isPath) return v(first);
    return sub(v(first), mul(div(sub(v(first + h), v(first)), h), first - t));
  }
  var end = duration
    ? Math.min(last, first + duration)
    : count > 0
      ? times[Math.min(times.length - 1, count)]
      : last;
  var period2 = end - first;
  if (!(period2 > 0)) return v(t);
  var span2 = first - t, m = Math.floor(span2 / period2), q = span2 - m * period2;
  if (type === "pingpong") return m % 2 === 0 ? v(first + q) : v(end - q);
  if (type === "offset" && !this.isPath) return sub(v(end - q), mul(sub(v(end), v(first)), m + 1));
  return v(end - q);
};
Prop.prototype.loopOut = function (type, count) {
  return this.__loop(true, type, count, 0);
};
Prop.prototype.loopIn = function (type, count) {
  return this.__loop(false, type, count, 0);
};
Prop.prototype.loopOutDuration = function (type, duration) {
  return this.__loop(true, type, 0, +__u(duration) || 0);
};
Prop.prototype.loopInDuration = function (type, duration) {
  return this.__loop(false, type, 0, +__u(duration) || 0);
};

Prop.prototype.wiggle = function (freq, amp, octaves, ampMult, t) {
  t = t === undefined ? __time() : +__u(t);
  freq = +__u(freq) || 0;
  amp = +__u(amp) || 0;
  octaves = octaves === undefined ? 1 : Math.max(1, +__u(octaves) | 0);
  ampMult = ampMult === undefined ? 0.5 : +__u(ampMult);
  var base = this.at(t), list = Array.isArray(base) ? base.slice() : [base];
  for (var d = 0; d < list.length; d++) {
    var s = 0, a = 1, f = freq;
    for (var o = 0; o < octaves; o++) {
      s += a * __noise1((this.id | 0) * 7 + d * 131 + o * 17 + __seedOffset * 1013, t * f);
      a *= ampMult;
      f *= 2;
    }
    list[d] += s * amp;
  }
  return Array.isArray(base) ? list : list[0];
};
Prop.prototype.temporalWiggle = function (freq, amp, octaves, ampMult, t) {
  t = t === undefined ? __time() : +__u(t);
  var shift = this.wiggle(freq, amp, octaves, ampMult, t);
  shift = Array.isArray(shift) ? shift[0] : shift;
  var base = this.at(t);
  base = Array.isArray(base) ? base[0] : base;
  return this.at(t + (shift - base));
};
Prop.prototype.smooth = function (width, samples, t) {
  t = t === undefined ? __time() : +__u(t);
  width = width === undefined ? 0.2 : +__u(width);
  samples = samples === undefined ? 5 : Math.max(1, +__u(samples) | 0);
  if (samples === 1) return this.at(t);
  var total = 0;
  for (var k = 0; k < samples; k++) {
    var at = t - width / 2 + (width * k) / (samples - 1);
    total = k === 0 ? this.at(at) : sum(total, this.at(at));
  }
  return div(total, samples);
};

function __pathAt(p, t) {
  var v = p.at(t);
  if (!(v instanceof Path)) throw new TypeError(p.name + " is not a path");
  return v;
}
Prop.prototype.points = function (t) {
  return __pathAt(this, t).points();
};
Prop.prototype.inTangents = function (t) {
  return __pathAt(this, t).inTangents();
};
Prop.prototype.outTangents = function (t) {
  return __pathAt(this, t).outTangents();
};
Prop.prototype.isClosed = function () {
  return __pathAt(this).isClosed();
};
Prop.prototype.pointOnPath = function (pct, t) {
  return __pathAt(this, t).pointOnPath(pct);
};
Prop.prototype.tangentOnPath = function (pct, t) {
  return __pathAt(this, t).tangentOnPath(pct);
};
Prop.prototype.normalOnPath = function (pct, t) {
  return __pathAt(this, t).normalOnPath(pct);
};
Prop.prototype.createPath = createPath;

// ---- Groups -------------------------------------------------------------

// A group is a function: called with a name, a match name or a number
// from 1 it gives what it holds, as After Effects' groups do.
function __group(name, parent) {
  var g = function (k) {
    return __pick(g, k);
  };
  Object.defineProperty(g, "name", { value: name, writable: true });
  g.__entries = [];
  g.__parent = parent;
  g.numProperties = 0;
  g.propertyGroup = function (n) {
    return Prop.prototype.propertyGroup.call(g, n);
  };
  return g;
}

function __member(g, keys, value, getter) {
  if (value === undefined && !getter) return;
  g.__entries.push({ keys: keys, value: value, get: getter });
  g.numProperties = g.__entries.length;
  var member = keys[0];
  if (member && member !== "name" && member !== "length" && value !== undefined && !(member in g)) {
    g[member] = value;
  }
}

function __pick(g, k) {
  k = __u(k);
  var es = g.__entries, e;
  if (typeof k === "number") {
    e = es[(k | 0) - 1];
  } else {
    for (var i = 0; i < es.length && !e; i++) {
      if (es[i].keys.indexOf(k) >= 0) e = es[i];
    }
  }
  if (!e) throw new ReferenceError(g.name + " has no " + JSON.stringify(k));
  return e.get ? e.get() : e.value;
}

var __TRANSFORM = [
  ["a", "anchorPoint", "Anchor Point", "ADBE Anchor Point"],
  ["p", "position", "Position", "ADBE Position"],
  ["s", "scale", "Scale", "ADBE Scale"],
  ["r", "rotation", "Rotation", "ADBE Rotate Z"],
  ["o", "opacity", "Opacity", "ADBE Opacity"],
  ["sk", "skew", "Skew", "ADBE Skew"],
  ["sa", "skewAxis", "Skew Axis", "ADBE Skew Axis"],
  ["rx", "xRotation", "X Rotation", "ADBE Rotate X"],
  ["ry", "yRotation", "Y Rotation", "ADBE Rotate Y"],
  ["rz", "zRotation", "Z Rotation", "ADBE Rotate Z"],
  ["or", "orientation", "Orientation", "ADBE Orientation"],
];

var __SHAPES = {
  sh: [["ks", "path", "Path", "ADBE Vector Shape"]],
  rc: [
    ["s", "size", "Size", "ADBE Vector Rect Size"],
    ["p", "position", "Position", "ADBE Vector Rect Position"],
    ["r", "roundness", "Roundness", "ADBE Vector Rect Roundness"],
  ],
  el: [
    ["s", "size", "Size", "ADBE Vector Ellipse Size"],
    ["p", "position", "Position", "ADBE Vector Ellipse Position"],
  ],
  sr: [
    ["p", "position", "Position", "ADBE Vector Star Position"],
    ["r", "rotation", "Rotation", "ADBE Vector Star Rotation"],
    ["pt", "points", "Points", "ADBE Vector Star Points"],
    ["ir", "innerRadius", "Inner Radius", "ADBE Vector Star Inner Radius"],
    ["or", "outerRadius", "Outer Radius", "ADBE Vector Star Outer Radius"],
    ["is", "innerRoundness", "Inner Roundness", "ADBE Vector Star Inner Roundess"],
    ["os", "outerRoundness", "Outer Roundness", "ADBE Vector Star Outer Roundess"],
  ],
  fl: [
    ["c", "color", "Color", "ADBE Vector Fill Color"],
    ["o", "opacity", "Opacity", "ADBE Vector Fill Opacity"],
  ],
  st: [
    ["c", "color", "Color", "ADBE Vector Stroke Color"],
    ["o", "opacity", "Opacity", "ADBE Vector Stroke Opacity"],
    ["w", "strokeWidth", "Stroke Width", "ADBE Vector Stroke Width"],
  ],
  gf: [
    ["o", "opacity", "Opacity", "ADBE Vector Grad Opacity"],
    ["s", "startPoint", "Start Point", "ADBE Vector Grad Start Pt"],
    ["e", "endPoint", "End Point", "ADBE Vector Grad End Pt"],
  ],
  gs: [
    ["o", "opacity", "Opacity", "ADBE Vector Grad Opacity"],
    ["s", "startPoint", "Start Point", "ADBE Vector Grad Start Pt"],
    ["e", "endPoint", "End Point", "ADBE Vector Grad End Pt"],
    ["w", "strokeWidth", "Stroke Width", "ADBE Vector Stroke Width"],
  ],
  tm: [
    ["s", "start", "Start", "ADBE Vector Trim Start"],
    ["e", "end", "End", "ADBE Vector Trim End"],
    ["o", "offset", "Offset", "ADBE Vector Trim Offset"],
  ],
  rd: [["r", "radius", "Radius", "ADBE Vector RoundCorner Radius"]],
  rp: [
    ["c", "copies", "Copies", "ADBE Vector Repeater Copies"],
    ["o", "offset", "Offset", "ADBE Vector Repeater Offset"],
  ],
  tr: [
    ["a", "anchorPoint", "Anchor Point", "ADBE Vector Anchor"],
    ["p", "position", "Position", "ADBE Vector Position"],
    ["s", "scale", "Scale", "ADBE Vector Scale"],
    ["r", "rotation", "Rotation", "ADBE Vector Rotation"],
    ["o", "opacity", "Opacity", "ADBE Vector Group Opacity"],
    ["sk", "skew", "Skew", "ADBE Vector Skew"],
    ["sa", "skewAxis", "Skew Axis", "ADBE Vector Skew Axis"],
  ],
};

function __fill(g, json, table, layer) {
  for (var k = 0; k < table.length; k++) {
    var row = table[k];
    __member(g, [row[1], row[2], row[3]], __prop(json[row[0]], layer, g, row[2]));
  }
}

function __transform(json, layer, parent, table, name) {
  var g = __group(name, parent);
  json = json || {};
  for (var k = 0; k < table.length; k++) {
    var row = table[k], node = json[row[0]];
    if (row[0] === "r" && !node) node = json.rz;
    var value;
    if (row[0] === "p" && node && node.s && typeof node.$p !== "number") {
      var parts = [__prop(node.x, layer, g, "X Position"), __prop(node.y, layer, g, "Y Position")];
      if (parts[0] && parts[1]) {
        value = new Joined(parts, layer, g, row[2]);
        __member(g, ["xPosition", "X Position", "ADBE Position_0"], parts[0]);
        __member(g, ["yPosition", "Y Position", "ADBE Position_1"], parts[1]);
        var z = __prop(node.z, layer, g, "Z Position");
        __member(g, ["zPosition", "Z Position", "ADBE Position_2"], z);
      }
    } else {
      value = __prop(node, layer, g, row[2]);
    }
    __member(g, [row[1], row[2], row[3]], value);
  }
  return g;
}

function __contents(list, layer, parent) {
  var g = __group("Contents", parent);
  list = Array.isArray(list) ? list : [];
  for (var k = 0; k < list.length; k++) {
    var item = list[k];
    if (!item || typeof item !== "object" || item.ty === "tr") continue;
    var child = __shapeItem(item, layer, g);
    __member(g, [item.nm, item.mn], child);
  }
  return g;
}

function __shapeItem(json, layer, parent) {
  var g = __group(json.nm || json.ty || "", parent);
  if (json.ty === "gr") {
    var items = Array.isArray(json.it) ? json.it : [];
    var inner = __contents(items, layer, g);
    __member(g, ["contents", "Contents", "ADBE Vectors Group"], inner);
    g.content = function (k) {
      return __pick(inner, k);
    };
    for (var k = 0; k < items.length; k++) {
      if (items[k] && items[k].ty === "tr") {
        var tr = __transform(items[k], layer, g, __SHAPES.tr, "Transform");
        __member(g, ["transform", "Transform", "ADBE Vector Transform Group"], tr);
      }
    }
  } else if (__SHAPES[json.ty]) {
    __fill(g, json, __SHAPES[json.ty], layer);
  }
  return g;
}

function __effects(list, layer) {
  var g = __group("Effects", layer);
  list = Array.isArray(list) ? list : [];
  for (var k = 0; k < list.length; k++) {
    var e = list[k];
    if (!e || typeof e !== "object") continue;
    __member(g, [e.nm, e.mn], __effect(e, layer, g));
  }
  return g;
}

function __effect(json, layer, parent) {
  var g = __group(json.nm || "", parent);
  var params = Array.isArray(json.ef) ? json.ef : [];
  for (var k = 0; k < params.length; k++) {
    var param = params[k];
    if (!param || typeof param !== "object") continue;
    if (param.ty === 5 && Array.isArray(param.ef)) {
      __member(g, [param.nm, param.mn], __effect(param, layer, g));
      continue;
    }
    var p = __prop(param.v, layer, g, param.nm);
    if (param.ty === 10 && p) {
      // A layer control holds a layer's number and gives the layer.
      __member(
        g,
        [param.nm, param.mn],
        p,
        (function (p) {
          return function () {
            return layer.__comp.__byIndex(+__u(p.value));
          };
        })(p)
      );
    } else {
      __member(g, [param.nm, param.mn], p);
    }
  }
  g.param = function (k) {
    return __pick(g, k);
  };
  return g;
}

function __masks(list, layer) {
  var g = __group("Masks", layer);
  list = Array.isArray(list) ? list : [];
  for (var k = 0; k < list.length; k++) {
    var m = list[k];
    if (!m || typeof m !== "object") continue;
    var mask = __group(m.nm || "Mask " + (k + 1), g);
    __member(mask, ["maskPath", "Mask Path", "ADBE Mask Shape"], __prop(m.pt, layer, mask, "Mask Path"));
    __member(mask, ["maskOpacity", "Mask Opacity", "ADBE Mask Opacity"], __prop(m.o, layer, mask, "Mask Opacity"));
    __member(mask, ["maskExpansion", "Mask Expansion", "ADBE Mask Offset"], __prop(m.x, layer, mask, "Mask Expansion"));
    __member(mask, ["maskFeather", "Mask Feather", "ADBE Mask Feather"], __prop(m.f, layer, mask, "Mask Feather"));
    __member(g, [m.nm], mask);
  }
  return g;
}

// ---- Layers and compositions ---------------------------------------------

// Affine maps as [a b c d e f]: x' = a x + c y + e, y' = b x + d y + f.
function __compose(m, n) {
  return [
    m[0] * n[0] + m[2] * n[1],
    m[1] * n[0] + m[3] * n[1],
    m[0] * n[2] + m[2] * n[3],
    m[1] * n[2] + m[3] * n[3],
    m[0] * n[4] + m[2] * n[5] + m[4],
    m[1] * n[4] + m[3] * n[5] + m[5],
  ];
}
function __rotate(th) {
  var c = Math.cos(th), s = Math.sin(th);
  return [c, s, -s, c, 0, 0];
}

function __num(p, t, k, or) {
  if (!p) return or;
  var v = __u(p.at(t));
  v = Array.isArray(v) ? v[k] : k === 0 ? v : undefined;
  return typeof v === "number" ? v : or;
}

// A layer's own transform at `t`, as drawing makes it: position, then
// rotation, skew and scale about the anchor.
function __ownMatrix(tr, t) {
  var ax = __num(tr.anchorPoint, t, 0, 0), ay = __num(tr.anchorPoint, t, 1, 0);
  var px = __num(tr.position, t, 0, 0), py = __num(tr.position, t, 1, 0);
  var sx = __num(tr.scale, t, 0, 100) / 100;
  var sy = __num(tr.scale, t, 1, sx * 100) / 100;
  var rot = (__num(tr.rotation, t, 0, 0) * Math.PI) / 180;
  var m = __compose([1, 0, 0, 1, px, py], __rotate(rot));
  var skew = __num(tr.skew, t, 0, 0);
  if (skew !== 0) {
    var axis = (__num(tr.skewAxis, t, 0, 0) * Math.PI) / 180;
    m = __compose(m, __rotate(-axis));
    m = __compose(m, [1, 0, Math.tan((-skew * Math.PI) / 180), 1, 0, 0]);
    m = __compose(m, __rotate(axis));
  }
  m = __compose(m, [sx, 0, 0, sy, 0, 0]);
  return __compose(m, [1, 0, 0, 1, -ax, -ay]);
}

function __layerMatrix(layer, t) {
  var m = __ownMatrix(layer.transform, t);
  var up = layer.__parentLayer, depth = 0;
  while (up && depth < 16) {
    m = __compose(__ownMatrix(up.transform, t), m);
    up = up.__parentLayer;
    depth++;
  }
  return m;
}

function __invert(m) {
  var det = m[0] * m[3] - m[1] * m[2];
  if (!(Math.abs(det) > 1e-12)) return [1, 0, 0, 1, -m[4], -m[5]];
  var a = m[3] / det, b = -m[1] / det, c = -m[2] / det, d = m[0] / det;
  return [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])];
}

function __apply(m, p, vector) {
  p = __u(p);
  if (!Array.isArray(p)) p = [+p || 0, 0];
  var x = +__u(p[0]) || 0, y = +__u(p[1]) || 0;
  var out = [m[0] * x + m[2] * y + (vector ? 0 : m[4]), m[1] * x + m[3] * y + (vector ? 0 : m[5])];
  if (p.length > 2) out.push(+__u(p[2]) || 0);
  return out;
}

function __layer(json, comp, position) {
  var layer = __group(typeof json.nm === "string" ? json.nm : "Layer " + position, comp);
  layer.__json = json;
  layer.__comp = comp;
  layer.__st = typeof json.st === "number" ? json.st : 0;
  layer.__sr = typeof json.sr === "number" && json.sr !== 0 ? json.sr : 1;
  layer.index = typeof json.ind === "number" ? json.ind : position;
  layer.inPoint = (json.ip || 0) / __fr;
  layer.outPoint = (json.op || 0) / __fr;
  layer.startTime = layer.__st / __fr;
  layer.width = json.sw || json.w || comp.width || 0;
  layer.height = json.sh || json.h || comp.height || 0;
  layer.hasParent = false;
  layer.parent = undefined;

  var tr = __transform(json.ks, layer, layer, __TRANSFORM, "Transform");
  layer.transform = tr;
  __member(layer, ["transform", "Transform", "ADBE Transform Group"], tr);
  ["anchorPoint", "position", "scale", "rotation", "opacity"].forEach(function (k) {
    if (tr[k]) layer[k] = tr[k];
  });
  if (Array.isArray(json.shapes)) {
    var contents = __contents(json.shapes, layer, layer);
    __member(layer, ["contents", "Contents", "ADBE Root Vectors Group"], contents);
    layer.content = function (k) {
      return __pick(contents, k);
    };
  } else {
    layer.content = function (k) {
      throw new ReferenceError(layer.name + " has no contents " + JSON.stringify(__u(k)));
    };
  }
  var effects = __effects(json.ef, layer);
  __member(layer, ["effects", "Effects", "ADBE Effect Parade"], effects);
  layer.effect = function (k) {
    return __pick(effects, k);
  };
  var masks = __masks(json.masksProperties, layer);
  __member(layer, ["masks", "Masks", "ADBE Mask Parade"], masks);
  layer.mask = function (k) {
    return __pick(masks, k);
  };
  var remap = __prop(json.tm, layer, layer, "Time Remap");
  __member(layer, ["timeRemap", "Time Remap", "ADBE Time Remapping"], remap);

  layer.toComp = function (p, t) {
    return __apply(__layerMatrix(layer, t === undefined ? __time() : +__u(t)), p, false);
  };
  layer.fromComp = function (p, t) {
    return __apply(__invert(__layerMatrix(layer, t === undefined ? __time() : +__u(t))), p, false);
  };
  layer.toCompVec = function (p, t) {
    return __apply(__layerMatrix(layer, t === undefined ? __time() : +__u(t)), p, true);
  };
  layer.fromCompVec = function (p, t) {
    return __apply(__invert(__layerMatrix(layer, t === undefined ? __time() : +__u(t))), p, true);
  };
  layer.toWorld = layer.toComp;
  layer.fromWorld = layer.fromComp;
  layer.fromCompToSurface = function (p, t) {
    var out = layer.fromComp(p, t);
    return [out[0], out[1]];
  };
  return layer;
}

function __comp(layers, name, width, height, json) {
  var comp = {
    name: name,
    width: width || 0,
    height: height || 0,
    frameDuration: 1 / __fr,
    duration: Math.max(0, ((json && json.op) || 0) - ((json && json.ip) || 0)) / __fr,
    layers: [],
  };
  for (var k = 0; k < layers.length; k++) {
    if (layers[k] && typeof layers[k] === "object") comp.layers.push(__layer(layers[k], comp, k + 1));
  }
  comp.numLayers = comp.layers.length;
  comp.__byIndex = function (n) {
    for (var k = 0; k < comp.layers.length; k++) if (comp.layers[k].index === n) return comp.layers[k];
    throw new ReferenceError("this composition has no layer " + n);
  };
  comp.layer = function (k) {
    k = __u(k);
    var list = comp.layers;
    if (typeof k === "number") {
      for (var i = 0; i < list.length; i++) if (list[i].index === k) return list[i];
      if (list[(k | 0) - 1]) return list[(k | 0) - 1];
    } else {
      for (var j = 0; j < list.length; j++) if (list[j].name === k) return list[j];
    }
    throw new ReferenceError("this composition has no layer " + JSON.stringify(k));
  };
  for (var p = 0; p < comp.layers.length; p++) {
    var layer = comp.layers[p], parent = layer.__json.parent;
    if (typeof parent !== "number") continue;
    for (var q = 0; q < comp.layers.length; q++) {
      if (comp.layers[q].index === parent && comp.layers[q] !== layer) {
        layer.__parentLayer = comp.layers[q];
        layer.parent = comp.layers[q];
        layer.hasParent = true;
      }
    }
  }
  return comp;
}

function comp(name) {
  name = __u(name);
  if (Object.prototype.hasOwnProperty.call(__compsByName, name)) return __compsByName[name];
  throw new ReferenceError("there is no composition " + JSON.stringify(name));
}

// Every property not reached through a group above, so each expression
// has its property.
function __walk(node, layer, parent, name) {
  if (Array.isArray(node)) {
    for (var k = 0; k < node.length; k++) __walk(node[k], layer, parent, name);
  } else if (node && typeof node === "object") {
    if (typeof node.$p === "number") {
      __prop(node, layer, parent, name);
      return;
    }
    for (var key in node) __walk(node[key], layer, parent, key);
  }
}

function __init(json, fr) {
  __fr = fr > 0 ? fr : 30;
  var root = JSON.parse(json);
  var assets = Array.isArray(root.assets) ? root.assets : [];
  // A composition is known by the name of a layer showing it, then its own.
  var shownAs = {};
  var note = function (layers) {
    for (var k = 0; k < layers.length; k++) {
      var l = layers[k];
      if (l && typeof l.refId === "string" && typeof l.nm === "string" && !(l.refId in shownAs)) {
        shownAs[l.refId] = l.nm;
      }
    }
  };
  note(Array.isArray(root.layers) ? root.layers : []);
  for (var k = 0; k < assets.length; k++) if (Array.isArray(assets[k].layers)) note(assets[k].layers);

  var all = [];
  var main = __comp(Array.isArray(root.layers) ? root.layers : [], root.nm || "Comp 1", root.w, root.h, root);
  all.push(main);
  if (typeof root.nm === "string") __compsByName[root.nm] = main;
  for (var a = 0; a < assets.length; a++) {
    var asset = assets[a];
    if (!asset || !Array.isArray(asset.layers)) continue;
    var name = shownAs[asset.id] || asset.nm || asset.id;
    var c = __comp(asset.layers, name, asset.w || root.w, asset.h || root.h, root);
    all.push(c);
    [shownAs[asset.id], asset.nm, asset.id].forEach(function (n) {
      if (typeof n === "string" && !(n in __compsByName)) __compsByName[n] = c;
    });
  }
  for (var i = 0; i < all.length; i++) {
    for (var j = 0; j < all[i].layers.length; j++) {
      var layer = all[i].layers[j];
      __walk(layer.__json, layer, layer, layer.name);
    }
  }
}

// One sample: property `id`'s value at `frame` of its layer, flat.
function __eval(id, frame) {
  var p = __byId[id];
  if (!p || !p.src) throw new ReferenceError("no expression is known as " + id);
  var t = __secs(p.layer, frame);
  var v = __run(p, t);
  p.memo[t] = v;
  if (p.isPath) return __pathToFlat(v);
  return Array.isArray(v) ? v : [v];
}

// ---- Scopes --------------------------------------------------------------

function __compScope(comp) {
  if (comp && comp.__scope) return comp.__scope;
  var s = Object.create(null);
  s.thisComp = comp;
  if (comp) comp.__scope = s;
  return s;
}

var __LAYER_NAMES = [
  "effect", "mask", "content", "toComp", "fromComp", "toWorld", "fromWorld",
  "fromCompToSurface", "toCompVec", "fromCompVec", "transform", "anchorPoint",
  "position", "scale", "rotation", "opacity", "timeRemap", "index", "inPoint",
  "outPoint", "startTime", "hasParent", "parent", "width", "height",
];

function __layerScope(layer) {
  if (layer.__scope) return layer.__scope;
  var s = Object.create(__compScope(layer.__comp));
  s.thisLayer = layer;
  for (var k = 0; k < __LAYER_NAMES.length; k++) {
    var n = __LAYER_NAMES[k];
    if (layer[n] !== undefined) s[n] = layer[n];
  }
  layer.__scope = s;
  return s;
}

var __PROP_NAMES = [
  "valueAtTime", "velocityAtTime", "speedAtTime", "key", "nearestKey", "loopIn",
  "loopOut", "loopInDuration", "loopOutDuration", "wiggle", "temporalWiggle",
  "smooth", "propertyGroup", "points", "inTangents", "outTangents", "isClosed",
  "pointOnPath", "tangentOnPath", "normalOnPath",
];

function __scope(p) {
  if (p.scope) return p.scope;
  var s = Object.create(p.layer ? __layerScope(p.layer) : __compScope(null));
  s.thisProperty = p;
  __PROP_NAMES.forEach(function (n) {
    var f = Prop.prototype[n];
    s[n] = function () {
      return f.apply(p, arguments);
    };
  });
  s.numKeys = p.numKeys;
  p.scope = s;
  return s;
}

// ---- Helpers expressions call ---------------------------------------------

function __isNum(x) {
  return typeof x === "number" || typeof x === "boolean";
}

// Component `k` of a list, 0 where it has none: After Effects pads the
// shorter of two vectors with zeros.
function __c(list, k) {
  var x = __u(list[k]);
  return __isNum(x) ? +x : 0;
}

function sum(a, b) {
  a = __u(a);
  b = __u(b);
  if ((__isNum(a) && __isNum(b)) || typeof a === "string" || typeof b === "string") return a + b;
  if (Array.isArray(a) && __isNum(b)) {
    a = a.slice();
    a[0] += b;
    return a;
  }
  if (__isNum(a) && Array.isArray(b)) {
    b = b.slice();
    b[0] = a + b[0];
    return b;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    var out = [], n = Math.max(a.length, b.length);
    for (var k = 0; k < n; k++) {
      var x = __u(a[k]), y = __u(b[k]);
      out.push((__isNum(x) ? +x : 0) + (__isNum(y) ? +y : 0));
    }
    return out;
  }
  return 0;
}

function sub(a, b) {
  a = __u(a);
  b = __u(b);
  if (__isNum(a) && __isNum(b)) return a - b;
  if (Array.isArray(a) && __isNum(b)) {
    a = a.slice();
    a[0] -= b;
    return a;
  }
  if (__isNum(a) && Array.isArray(b)) {
    b = b.slice();
    b[0] = a - b[0];
    return b;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    var out = [], n = Math.max(a.length, b.length);
    for (var k = 0; k < n; k++) {
      var x = __u(a[k]), y = __u(b[k]);
      out.push((__isNum(x) ? +x : 0) - (__isNum(y) ? +y : 0));
    }
    return out;
  }
  return 0;
}

function mul(a, b) {
  a = __u(a);
  b = __u(b);
  if (__isNum(a) && __isNum(b)) return a * b;
  var k, out = [];
  if (Array.isArray(a) && __isNum(b)) {
    for (k = 0; k < a.length; k++) out.push(__u(a[k]) * b);
    return out;
  }
  if (__isNum(a) && Array.isArray(b)) {
    for (k = 0; k < b.length; k++) out.push(a * __u(b[k]));
    return out;
  }
  return 0;
}

function div(a, b) {
  a = __u(a);
  b = __u(b);
  if (__isNum(a) && __isNum(b)) return a / b;
  var k, out = [];
  if (Array.isArray(a) && __isNum(b)) {
    for (k = 0; k < a.length; k++) out.push(__u(a[k]) / b);
    return out;
  }
  if (__isNum(a) && Array.isArray(b)) {
    for (k = 0; k < b.length; k++) out.push(a / __u(b[k]));
    return out;
  }
  return 0;
}

function mod(a, b) {
  a = __u(a);
  b = __u(b);
  if (__isNum(a) && __isNum(b)) return a % b;
  var out = [];
  if (Array.isArray(a) && __isNum(b)) {
    for (var k = 0; k < a.length; k++) out.push(__u(a[k]) % b);
    return out;
  }
  return 0;
}

var add = sum, $bm_sum = sum, $bm_sub = sub, $bm_mul = mul, $bm_div = div, $bm_mod = mod;

function $bm_neg(a) {
  a = __u(a);
  return __isNum(a) ? -a : mul(a, -1);
}

function $bm_isInstanceOfArray(a) {
  return Array.isArray(a);
}

function clamp(v, lo, hi) {
  v = __u(v);
  lo = __u(lo);
  hi = __u(hi);
  var one = function (x, a, b) {
    if (a > b) {
      var s = a;
      a = b;
      b = s;
    }
    return Math.min(Math.max(x, a), b);
  };
  if (!Array.isArray(v)) return one(v, lo, hi);
  var out = [];
  for (var k = 0; k < v.length; k++) {
    out.push(one(__c(v, k), Array.isArray(lo) ? __c(lo, k) : lo, Array.isArray(hi) ? __c(hi, k) : hi));
  }
  return out;
}

function length(a, b) {
  a = __u(a);
  if (b !== undefined) a = sub(a, b);
  if (!Array.isArray(a)) return Math.abs(a);
  var s = 0;
  for (var k = 0; k < a.length; k++) s += __c(a, k) * __c(a, k);
  return Math.sqrt(s);
}

function normalize(v) {
  var l = length(v);
  return l > 0 ? div(v, l) : __u(v);
}

function dot(a, b) {
  a = __u(a);
  b = __u(b);
  var s = 0;
  for (var k = 0; k < Math.max(a.length, b.length); k++) s += __c(a, k) * __c(b, k);
  return s;
}

function cross(a, b) {
  a = __u(a);
  b = __u(b);
  var a0 = __c(a, 0), a1 = __c(a, 1), a2 = __c(a, 2);
  var b0 = __c(b, 0), b1 = __c(b, 1), b2 = __c(b, 2);
  return [a1 * b2 - a2 * b1, a2 * b0 - a0 * b2, a0 * b1 - a1 * b0];
}

function radiansToDegrees(r) {
  return (__u(r) * 180) / Math.PI;
}

function degreesToRadians(d) {
  return (__u(d) * Math.PI) / 180;
}

// x of a cubic easing curve through (x1, y1), (x2, y2) to its y.
function __bezier(x1, y1, x2, y2, x) {
  var at = function (a, b, u) {
    return 3 * a * (1 - u) * (1 - u) * u + 3 * b * (1 - u) * u * u + u * u * u;
  };
  var lo = 0, hi = 1, u = x;
  for (var k = 0; k < 40; k++) {
    var xu = at(x1, x2, u);
    if (Math.abs(xu - x) < 1e-7) break;
    if (xu < x) lo = u;
    else hi = u;
    u = (lo + hi) / 2;
  }
  return at(y1, y2, u);
}

function __interp(curve, args) {
  var t = +__u(args[0]), tMin, tMax, v1, v2;
  if (args.length <= 3) {
    tMin = 0;
    tMax = 1;
    v1 = args[1];
    v2 = args[2];
  } else {
    tMin = +__u(args[1]);
    tMax = +__u(args[2]);
    v1 = args[3];
    v2 = args[4];
  }
  v1 = __u(v1);
  v2 = __u(v2);
  if (tMin > tMax) {
    var s = tMin;
    tMin = tMax;
    tMax = s;
    s = v1;
    v1 = v2;
    v2 = s;
  }
  var u = tMax === tMin ? (t <= tMin ? 0 : 1) : Math.min(1, Math.max(0, (t - tMin) / (tMax - tMin)));
  u = curve ? __bezier(curve[0], curve[1], curve[2], curve[3], u) : u;
  return sum(v1, mul(sub(v2, v1), u));
}

function linear() {
  return __interp(null, arguments);
}
function ease() {
  return __interp([0.33, 0, 0.667, 1], arguments);
}
function easeIn() {
  return __interp([0.333, 0, 1, 1], arguments);
}
function easeOut() {
  return __interp([0, 0, 0.667, 1], arguments);
}

function timeToFrames(t, fps, isDuration) {
  t = t === undefined ? __time() : +__u(t);
  fps = fps === undefined ? __fr : +__u(fps);
  return Math.floor(t * fps + 1e-9);
}

function framesToTime(f, fps) {
  fps = fps === undefined ? __fr : +__u(fps);
  return +__u(f) / fps;
}

function __mix(h, x) {
  h = Math.imul(h ^ (x | 0), 0x01000193);
  h ^= h >>> 15;
  h = Math.imul(h, 0x2c1b3c6d);
  h ^= h >>> 12;
  return h >>> 0;
}

// The seed of property `id`'s random numbers: its `seedRandom` offset
// and, unless they are timeless (`t` null), the time.
function __hashSeed(id, offset, t) {
  var h = __mix(__mix(0x811c9dc5, id), offset);
  if (t !== null) {
    var us = Math.round(t * 1e6);
    h = __mix(__mix(h, us % 4294967296), Math.floor(us / 4294967296));
  }
  return h || 1;
}

function __next() {
  // mulberry32
  __seed = (__seed + 0x6d2b79f5) >>> 0;
  var z = __seed;
  z = Math.imul(z ^ (z >>> 15), z | 1);
  z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
  return ((z ^ (z >>> 14)) >>> 0) / 4294967296;
}

// As in After Effects, the offset changes the numbers and they still
// change with time, unless `timeless` holds them for the whole layer.
function seedRandom(offset, timeless) {
  __seedOffset = Math.floor(+__u(offset) || 0);
  __seed = __hashSeed(__seedId, __seedOffset, __u(timeless) ? null : __time());
}

function random(a, b) {
  a = __u(a);
  b = __u(b);
  if (a === undefined) return __next();
  if (b === undefined) {
    if (Array.isArray(a)) return a.map(function (x) { return __next() * x; });
    return __next() * a;
  }
  if (Array.isArray(a) || Array.isArray(b)) {
    var n = Math.max(Array.isArray(a) ? a.length : 1, Array.isArray(b) ? b.length : 1), out = [];
    for (var k = 0; k < n; k++) {
      var lo = Array.isArray(a) ? __c(a, k) : a, hi = Array.isArray(b) ? __c(b, k) : b;
      out.push(lo + __next() * (hi - lo));
    }
    return out;
  }
  return a + __next() * (b - a);
}

function gaussRandom(a, b) {
  var g = function () {
    var u = 0, v = 0;
    while (u === 0) u = __next();
    v = __next();
    return Math.min(1, Math.max(0, 0.5 + Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v) / 6));
  };
  a = __u(a);
  b = __u(b);
  if (a === undefined) return g();
  if (b === undefined) return Array.isArray(a) ? a.map(function (x) { return g() * x; }) : g() * a;
  if (Array.isArray(a) || Array.isArray(b)) {
    var n = Math.max(Array.isArray(a) ? a.length : 1, Array.isArray(b) ? b.length : 1), out = [];
    for (var k = 0; k < n; k++) {
      var lo = Array.isArray(a) ? __c(a, k) : a, hi = Array.isArray(b) ? __c(b, k) : b;
      out.push(lo + g() * (hi - lo));
    }
    return out;
  }
  return a + g() * (b - a);
}

function __noise1(seed, x) {
  var i = Math.floor(x), f = x - i;
  var hash = function (n) {
    var h = Math.sin(seed * 12.9898 + n * 78.233) * 43758.5453;
    return (h - Math.floor(h)) * 2 - 1;
  };
  var a = hash(i), b = hash(i + 1), u = f * f * (3 - 2 * f);
  return a + (b - a) * u;
}

// A function of its argument alone: as in After Effects, `seedRandom`
// does not change it.
function noise(v) {
  v = __u(v);
  var x = Array.isArray(v) ? __c(v, 0) + 0.37 * __c(v, 1) + 0.11 * __c(v, 2) : +v || 0;
  return __noise1(0, x);
}

function hslToRgb(hsla) {
  hsla = __u(hsla);
  var h = __c(hsla, 0), s = __c(hsla, 1), l = __c(hsla, 2);
  var hue = function (p, q, t) {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  var r, g, b;
  if (s === 0) {
    r = g = b = l;
  } else {
    var q = l < 0.5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q;
    r = hue(p, q, h + 1 / 3);
    g = hue(p, q, h);
    b = hue(p, q, h - 1 / 3);
  }
  return [r, g, b, hsla.length > 3 ? __c(hsla, 3) : 1];
}

function rgbToHsl(rgba) {
  rgba = __u(rgba);
  var r = __c(rgba, 0), g = __c(rgba, 1), b = __c(rgba, 2);
  var max = Math.max(r, g, b), min = Math.min(r, g, b), h, s, l = (max + min) / 2;
  if (max === min) {
    h = s = 0;
  } else {
    var d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h /= 6;
  }
  return [h, s, l, rgba.length > 3 ? __c(rgba, 3) : 1];
}

// Holding time to a lower frame rate needs the expression's own time,
// which a function here cannot change; it has no effect.
function posterizeTime() {}
