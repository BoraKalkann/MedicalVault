export const WIDTH = 800;
export const HEIGHT = 186;
export const PLOT = { left: 56, right: 770, top: 30, bottom: 150 };

const DAY = 24 * 60 * 60 * 1000;

export function toNumber(text) {
  if (!/^\d+([.,]\d+)?$/.test(text)) {
    return null;
  }
  return Number(text.replace(",", "."));
}

export function unitKey(unit) {
  return (unit || "").toLowerCase().replace(/\s/g, "").replace(/[µμ]/g, "u");
}

const PREFIX = { "": 1, k: 1e3, d: 1e-1, c: 1e-2, m: 1e-3, u: 1e-6, n: 1e-9, p: 1e-12 };

export function unitScale(unit) {
  const key = unitKey(unit);
  const match = key.match(/^x?(?:10\^(\d+))?([kmunp]?)(iu|u|g|mol|eq)?\/([dcmu]?)l$/);
  if (!match || (!match[1] && !match[3])) {
    return { base: key, scale: 1 };
  }
  const [, power, prefix, amount, volume] = match;
  const count = power ? 10 ** Number(power) : 1;
  const base = (amount === "iu" ? "u" : amount || "adet") + "/l";
  return { base, scale: (count * PREFIX[prefix]) / PREFIX[volume] };
}

function mostCommon(keys) {
  const counts = new Map();
  let best = null;
  for (const key of keys) {
    counts.set(key, (counts.get(key) || 0) + 1);
    if (best === null || counts.get(key) > counts.get(best)) {
      best = key;
    }
  }
  return best;
}

export function chartData(items) {
  const numeric = items
    .map((item) => ({ ...item, value: toNumber(item.deger), unitScale: unitScale(item.birim) }))
    .filter((item) => item.value !== null);
  const base = mostCommon(numeric.map((item) => item.unitScale.base));
  const chosen = numeric.filter((item) => item.unitScale.base === base);
  if (chosen.length < 2) {
    return null;
  }
  const target = mostCommon(chosen.map((item) => unitKey(item.birim)));
  const reference = chosen.find((item) => unitKey(item.birim) === target);
  const unit = reference.birim || "";
  const points = chosen.map((item) => {
    const value = Number((item.value * (item.unitScale.scale / reference.unitScale.scale)).toPrecision(12));
    return {
      ...item,
      value,
      deger: unitKey(item.birim) === target ? item.deger : formatNumber(value),
      time: new Date(item.tarih.slice(0, 10) + "T00:00:00").getTime(),
    };
  });
  points.sort((a, b) => a.time - b.time || a.belge_id - b.belge_id);

  const firstTime = points[0].time;
  const lastTime = points[points.length - 1].time;
  if (lastTime === firstTime) {
    return null;
  }

  const values = points.map((p) => p.value);
  const ticks = niceTicks(...visibleRange(Math.min(...values), Math.max(...values)));
  const low = ticks[0];
  const high = ticks[ticks.length - 1];

  const x = (time) => PLOT.left + ((time - firstTime) / (lastTime - firstTime)) * (PLOT.right - PLOT.left);
  const y = (value) => PLOT.bottom - ((value - low) / (high - low)) * (PLOT.bottom - PLOT.top);

  return {
    unit,
    points: points.map((p) => ({ ...p, x: x(p.time), y: y(p.value) })),
    yTicks: ticks.map((value) => ({ value, y: y(value), label: formatNumber(value) })),
    xLabels: timeLabels(points, x),
    firstTime,
    lastTime,
  };
}

export function visibleRange(min, max) {
  const minimumSpan = Math.abs(max) * 0.2;
  if (max - min >= minimumSpan) {
    return [min, max];
  }
  const middle = (min + max) / 2;
  return [Math.max(0, middle - minimumSpan / 2), middle + minimumSpan / 2];
}

export function niceTicks(min, max) {
  if (min === max) {
    const pad = Math.abs(min) * 0.1 || 1;
    min -= pad;
    max += pad;
  }
  const rough = (max - min) / 3;
  const magnitude = 10 ** Math.floor(Math.log10(rough));
  let step = magnitude;
  for (const factor of [1, 2, 2.5, 5, 10]) {
    step = factor * magnitude;
    if (step >= rough) {
      break;
    }
  }
  const start = Math.floor(min / step) * step;
  const end = Math.ceil(max / step) * step;
  const ticks = [];
  for (let value = start; value <= end + step / 1000; value += step) {
    ticks.push(Number(value.toFixed(10)));
  }
  return ticks;
}

function timeLabels(points, x) {
  const candidates = [points[0], points[points.length - 1]];
  if (points.length > 2) {
    const middle = points.slice(1, -1);
    const step = Math.max(1, Math.floor(middle.length / 2));
    for (let i = step - 1; i < middle.length && candidates.length < 4; i += step) {
      candidates.splice(candidates.length - 1, 0, middle[i]);
    }
  }

  const labels = [];
  for (const point of candidates) {
    const px = x(point.time);
    const tooClose = labels.some((label) => Math.abs(label.x - px) < 90);
    if (!tooClose) {
      labels.push({ x: px, text: shortMonth(point.time) });
    }
  }
  labels.sort((a, b) => a.x - b.x);
  return labels;
}

export function shortMonth(time) {
  const date = new Date(time);
  const month = date.toLocaleDateString("tr-TR", { month: "short" });
  return `${month.charAt(0).toLocaleUpperCase("tr-TR")}${month.slice(1)} ${date.getFullYear()}`;
}

function formatNumber(value) {
  return value.toLocaleString("tr-TR", { maximumFractionDigits: 2 });
}

export function summary(data) {
  const month = (time) => new Date(time).toLocaleDateString("tr-TR", { month: "long", year: "numeric" });
  return `${data.points.length} ölçüm · ${month(data.firstTime)} – ${month(data.lastTime)}`;
}
