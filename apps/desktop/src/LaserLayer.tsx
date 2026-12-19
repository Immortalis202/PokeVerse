import { useEffect, useRef, type RefObject } from "react";
import { Layer, Shape } from "react-konva";
import type Konva from "konva";
import { laserSegments, type LaserSample } from "./laserTrail";
import type { TableState } from "./tabletopState";

export default function LaserLayer({
  lasers,
  sceneId,
  scale,
  local,
  localActive,
}: {
  lasers: TableState["lasers"];
  sceneId: string;
  scale: number;
  local: RefObject<LaserSample[]>;
  localActive: boolean;
}) {
  const layer = useRef<Konva.Layer>(null);
  const current = useRef({ lasers, sceneId, scale, local, localActive });
  current.current = { lasers, sceneId, scale, local, localActive };
  const active =
    localActive ||
    Object.values(lasers).some((laser) => laser.sceneId === sceneId);
  useEffect(() => {
    layer.current?.batchDraw();
    if (!active) return;
    let frame = 0;
    const draw = () => {
      layer.current?.batchDraw();
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [active]);
  return (
    <Layer ref={layer} listening={false}>
      <Shape
        sceneFunc={(context) => {
          const {
            lasers: visible,
            sceneId: scene,
            scale: zoom,
            local: localPoints,
            localActive: held,
          } = current.current;
          const paths = Object.values(visible)
            .filter((laser) => laser.sceneId === scene)
            .map((laser) => laser.points);
          if (held && localPoints.current.length)
            paths.push(localPoints.current);
          const ctx = context._context;
          const now = Date.now();
          for (const samples of paths) {
            const last = samples[samples.length - 1];
            if (!last) continue;
            ctx.save();
            const segments = laserSegments(samples, now);
            if (segments.length) {
              const left: { x: number; y: number }[] = [];
              const right: { x: number; y: number }[] = [];
              for (const segment of segments) {
                const dx = segment.to.x - segment.from.x;
                const dy = segment.to.y - segment.from.y;
                const length = Math.hypot(dx, dy);
                const radius = segment.width / (2 * zoom);
                const nx = (-dy / length) * radius,
                  ny = (dx / length) * radius;
                left.push({ x: segment.to.x + nx, y: segment.to.y + ny });
                right.push({ x: segment.to.x - nx, y: segment.to.y - ny });
              }
              const first = segments[0].from;
              const distance = Math.hypot(last.x - first.x, last.y - first.y);
              const travelled = segments.reduce(
                (sum, segment) =>
                  sum +
                  Math.hypot(
                    segment.to.x - segment.from.x,
                    segment.to.y - segment.from.y,
                  ),
                0,
              );
              if (distance < travelled * 0.3) {
                ctx.fillStyle = `rgba(214,165,229,${segments[segments.length - 1].opacity * 0.95})`;
              } else {
                const gradient = ctx.createLinearGradient(
                  first.x,
                  first.y,
                  last.x,
                  last.y,
                );
                gradient.addColorStop(0, "rgba(214,165,229,0)");
                gradient.addColorStop(1, "rgba(214,165,229,0.95)");
                ctx.fillStyle = gradient;
              }
              ctx.beginPath();
              ctx.moveTo(first.x, first.y);
              for (const point of left) ctx.lineTo(point.x, point.y);
              for (const point of right.reverse()) ctx.lineTo(point.x, point.y);
              ctx.closePath();
              ctx.fill();
            }
            ctx.globalAlpha = 1;
            ctx.fillStyle = "#e4b7f1";
            ctx.beginPath();
            ctx.arc(last.x, last.y, 5.5 / zoom, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
          }
        }}
      />
    </Layer>
  );
}
