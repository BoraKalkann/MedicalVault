import { useState } from "react";
import { HEIGHT, PLOT, WIDTH } from "./chart";
import { formatDate } from "./format";

export function ValueChart({ title, data, onOpen }) {
  const [active, setActive] = useState(null);
  const points = data.points;
  const last = points[points.length - 1];
  const unit = data.unit ? " " + data.unit : "";

  const description =
    `${title} değerleri, ${formatDate(points[0].tarih)} ile ${formatDate(last.tarih)} arası: ` +
    points.map((p) => p.deger).join(", ") +
    unit;

  return (
    <figure className="value-chart">
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label={description}>
        {data.yTicks.map((tick) => (
          <g key={tick.value}>
            <line x1={PLOT.left} x2={WIDTH - 20} y1={tick.y} y2={tick.y} className="grid" />
            <text x={PLOT.left - 10} y={tick.y + 4.5} className="axis" textAnchor="end">
              {tick.label}
            </text>
          </g>
        ))}
        {data.unit && (
          <text x={PLOT.left - 10} y={PLOT.top - 14} className="axis" textAnchor="end">
            {data.unit}
          </text>
        )}

        {data.xLabels.map((label, index) => (
          <text
            key={index}
            x={label.x}
            y={HEIGHT - 12}
            className="axis"
            textAnchor={index === 0 ? "start" : index === data.xLabels.length - 1 ? "end" : "middle"}
          >
            {label.text}
          </text>
        ))}

        <polyline points={points.map((p) => `${p.x},${p.y}`).join(" ")} className="line" />

        {points.map((point, index) => (
          <circle key={index} cx={point.x} cy={point.y} r={index === points.length - 1 || index === active ? 6 : 5} className="dot" />
        ))}

        {active === null && (
          <text x={last.x} y={last.y - 14} className="last-value" textAnchor={last.x > WIDTH - 120 ? "end" : "middle"}>
            {last.deger}
            {unit}
          </text>
        )}

        {points.map((point, index) => (
          <circle
            key={index}
            cx={point.x}
            cy={point.y}
            r={16}
            className="hit"
            tabIndex={0}
            role="button"
            aria-label={`${formatDate(point.tarih)}: ${point.deger}${unit}. Raporu aç`}
            onMouseEnter={() => setActive(index)}
            onMouseLeave={() => setActive(null)}
            onFocus={() => setActive(index)}
            onBlur={() => setActive(null)}
            onClick={() => onOpen(point.belge_id)}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                onOpen(point.belge_id);
              }
            }}
          />
        ))}

        {active !== null && <Tooltip point={points[active]} unit={unit} />}
      </svg>
    </figure>
  );
}

function Tooltip({ point, unit }) {
  const width = 164;
  const height = 50;
  const x = Math.min(Math.max(point.x - width / 2, 4), WIDTH - width - 4);
  const above = point.y - height - 14 >= 0;
  const y = above ? point.y - height - 14 : point.y + 14;
  return (
    <g className="tooltip" pointerEvents="none">
      <rect x={x} y={y} width={width} height={height} rx={10} />
      <text x={x + width / 2} y={y + 20} textAnchor="middle" className="tooltip-date">
        {formatDate(point.tarih)}
      </text>
      <text x={x + width / 2} y={y + 40} textAnchor="middle" className="tooltip-value">
        {point.deger}
        {unit}
      </text>
    </g>
  );
}
