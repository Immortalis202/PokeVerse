// The tabletop canvas: map, grid, fog, tokens and pings, with pan, zoom,
// token dragging and the GM's fog drawing (docs/VIRTUAL-TABLETOP.md).
// Plain on purpose; the page around it sends what happens here to the
// server.
import { useEffect, useRef, useState } from "react";
import type Konva from "konva";
import {
  Circle,
  Group,
  Image as KonvaImage,
  Layer,
  Line,
  Rect,
  Shape,
  Stage,
  Text,
} from "react-konva";
import LaserLayer from "./LaserLayer";
import type { LaserSample } from "./laserTrail";
import type { Campaign } from "./bindings/Campaign";
import type { FogShape } from "./bindings/FogShape";
import type { Scene } from "./bindings/Scene";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { SpeciesSummary } from "./catalog";
import { canViewBattleHp } from "./battleHpVisibility";
import { useImageElement, useTableImage } from "./tabletopImages";
import {
  canMove,
  DRAG_RATE,
  LASER_TRAIL,
  fogHides,
  PING_LIFETIME,
  polygonProblem,
  rectFromDrag,
  sceneArea,
  snapCorner,
  snapToGrid,
  tokenPicture,
  tokenPosition,
  type Corner,
  type FogTool,
  type Point,
  type TableState,
} from "./tabletopState";

const MAX_STROKES = 200;
const MAX_STROKE_VALUES = 4000;
const MIN_SCALE = 0.001;
const MAX_SCALE = 8;
const FOG_COLOUR = "#07060b";
const flat = (corners: readonly Corner[]) => corners.flat();

// Built-in sprites often contain large transparent margins. Cache their visible
// bounds by URL; unreadable or cross-origin images retain their original framing.
const spriteBounds = new Map<
  string,
  { x: number; y: number; width: number; height: number } | null
>();
function visibleSpriteBounds(image: HTMLImageElement) {
  const key = image.currentSrc || image.src;
  if (spriteBounds.has(key)) return spriteBounds.get(key) ?? null;
  let bounds: { x: number; y: number; width: number; height: number } | null =
    null;
  try {
    if (new URL(key, window.location.href).origin !== window.location.origin)
      return null;
    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    const context = canvas.getContext("2d");
    if (context && canvas.width && canvas.height) {
      context.drawImage(image, 0, 0);
      const pixels = context.getImageData(
        0,
        0,
        canvas.width,
        canvas.height,
      ).data;
      let left = canvas.width,
        top = canvas.height,
        right = -1,
        bottom = -1;
      for (let y = 0; y < canvas.height; y++)
        for (let x = 0; x < canvas.width; x++) {
          if (pixels[(y * canvas.width + x) * 4 + 3] > 8) {
            left = Math.min(left, x);
            right = Math.max(right, x);
            top = Math.min(top, y);
            bottom = Math.max(bottom, y);
          }
        }
      if (right >= left) {
        const pad = Math.ceil(
          Math.max(right - left + 1, bottom - top + 1) * 0.06,
        );
        const x = Math.max(0, left - pad),
          y = Math.max(0, top - pad);
        bounds = {
          x,
          y,
          width: Math.min(canvas.width, right + 1 + pad) - x,
          height: Math.min(canvas.height, bottom + 1 + pad) - y,
        };
      }
    }
  } catch {
    /* Keep original framing if pixels cannot be read. */
  }
  spriteBounds.set(key, bounds);
  return bounds;
}

export type BoardProps = {
  view: Tabletop;
  scene: Scene;
  mapImage: HTMLImageElement | null;
  state: TableState;
  campaign: Campaign;
  playerId: string;
  species: readonly SpeciesSummary[];
  snap: boolean;
  fitRequest?: number;
  boardMode?: "select" | "pan" | "ruler" | "pen";
  zoomRequest?: { id: number; direction: 1 | -1 };
  onZoomChange?: (percent: number) => void;
  undoAnnotationRequest?: number;
  clearAnnotationsRequest?: number;
  pointerMode?: boolean;
  /** Nothing can be dragged (while disconnected). */
  disabled: boolean;
  selected: string | null;
  select: (tokenId: string | null) => void;
  /** A token was dropped at its new place (already snapped). */
  move: (token: Token, point: Point) => void;
  /** A token is being dragged; called at most `DRAG_RATE` times a second. */
  drag: (token: Token, point: Point) => void;
  ping: (point: Point) => void;
  laser?: (point: Point, active: boolean) => void;
  /** What dragging and clicking do: always `move` for players. */
  tool: FogTool;
  drawFog: (shape: FogShape) => void;
  /** A fog shape the server would refuse, with the reason. */
  problem: (message: string) => void;
};

export default function TabletopBoard(props: BoardProps) {
  const { scene, state } = props;
  const box = useRef<HTMLDivElement>(null);
  const laserPoint = useRef<Point | null>(null);
  const localLaser = useRef<LaserSample[]>([]);
  const [localLaserActive, setLocalLaserActive] = useState(false);
  const laserSend = useRef(props.laser);
  const activeLaserSend = useRef(props.laser);
  laserSend.current = props.laser;
  const laserLast = useRef(0);
  const laserDirty = useRef(false);
  const stopLaser = () => {
    if (!laserPoint.current) return;
    activeLaserSend.current?.(laserPoint.current, false);
    laserPoint.current = null;
    localLaser.current = [];
    setLocalLaserActive(false);
  };
  useEffect(() => {
    const stop = () => stopLaser();
    window.addEventListener("mouseup", stop);
    window.addEventListener("blur", stop);
    const heartbeat = setInterval(() => {
      if (
        laserPoint.current &&
        (laserDirty.current || Date.now() - laserLast.current >= 500)
      ) {
        laserLast.current = Date.now();
        laserDirty.current = false;
        activeLaserSend.current?.(laserPoint.current, true);
      }
    }, 1000 / DRAG_RATE);
    return () => {
      stop();
      window.removeEventListener("mouseup", stop);
      window.removeEventListener("blur", stop);
      clearInterval(heartbeat);
    };
  }, [scene.id]);
  useEffect(() => {
    if (!props.pointerMode || props.disabled) stopLaser();
  }, [props.pointerMode, props.disabled]);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [camera, setCamera] = useState({ x: 0, y: 0, scale: 1 });
  const manualCamera = useRef(false);
  const [annotations, setAnnotations] = useState<Record<string, number[][]>>(
    {},
  );
  const [stroke, setStroke] = useState<number[] | null>(null);
  const [measure, setMeasure] = useState<{ start: Point; end: Point } | null>(
    null,
  );
  const activeStroke = useRef<number[] | null>(null);
  const activeMeasure = useRef<Point | null>(null);
  const mode = props.boardMode ?? "select";
  const finishGesture = () => {
    const points = activeStroke.current;
    activeStroke.current = null;
    activeMeasure.current = null;
    setStroke(null);
    if (points && points.length >= 4)
      setAnnotations((a) => ({
        ...a,
        [scene.id]: [...(a[scene.id] ?? []), points].slice(-MAX_STROKES),
      }));
  };
  const finishGestureRef = useRef(finishGesture);
  finishGestureRef.current = finishGesture;
  useEffect(() => {
    const finish = () => finishGestureRef.current();
    window.addEventListener("mouseup", finish);
    window.addEventListener("blur", finish);
    return () => {
      window.removeEventListener("mouseup", finish);
      window.removeEventListener("blur", finish);
    };
  }, []);
  useEffect(() => {
    props.onZoomChange?.(Math.round(camera.scale * 100));
  }, [camera.scale, props.onZoomChange]);
  const lastZoom = useRef(props.zoomRequest?.id);
  useEffect(() => {
    if (!props.zoomRequest || props.zoomRequest.id === lastZoom.current) return;
    lastZoom.current = props.zoomRequest.id;
    manualCamera.current = true;
    setCamera((c) => {
      const scale = Math.min(
        MAX_SCALE,
        Math.max(
          MIN_SCALE,
          c.scale * (props.zoomRequest!.direction === 1 ? 1.1 : 1 / 1.1),
        ),
      );
      return {
        scale,
        x: size.width / 2 - ((size.width / 2 - c.x) * scale) / c.scale,
        y: size.height / 2 - ((size.height / 2 - c.y) * scale) / c.scale,
      };
    });
  }, [props.zoomRequest, size.width, size.height]);
  const lastUndo = useRef(props.undoAnnotationRequest);
  useEffect(() => {
    if (props.undoAnnotationRequest === lastUndo.current) return;
    lastUndo.current = props.undoAnnotationRequest;
    setAnnotations((a) => ({
      ...a,
      [scene.id]: (a[scene.id] ?? []).slice(0, -1),
    }));
  }, [props.undoAnnotationRequest, scene.id]);
  const lastClear = useRef(props.clearAnnotationsRequest);
  useEffect(() => {
    if (props.clearAnnotationsRequest === lastClear.current) return;
    lastClear.current = props.clearAnnotationsRequest;
    setAnnotations((a) => ({ ...a, [scene.id]: [] }));
  }, [props.clearAnnotationsRequest, scene.id]);
  useEffect(() => {
    activeStroke.current = null;
    activeMeasure.current = null;
    setStroke(null);
    setMeasure(null);
  }, [scene.id, mode]);
  const previousSize = useRef({ width: 0, height: 0 });
  const area = sceneArea(scene);
  const mapImage = props.mapImage;
  const gm = props.campaign.gm_id === props.playerId;
  const tool = props.tool;
  const drawing = tool.kind !== "move";
  const reveal = tool.kind !== "move" && tool.reveal;
  const grid = scene.settings.grid;
  // The shape being drawn: a rectangle's first corner, or the polygon's
  // corners so far (also in a ref: a double-click's last clicks land before
  // React renders).
  const [rectStart, setRectStart] = useState<Point | null>(null);
  const [cursor, setCursor] = useState<Point | null>(null);
  const [corners, setCornerState] = useState<Corner[]>([]);
  const cornersRef = useRef<Corner[]>([]);
  const setCorners = (next: Corner[]) => {
    cornersRef.current = next;
    setCornerState(next);
  };
  useEffect(() => {
    setRectStart(null);
    setCursor(null);
    setCorners([]);
  }, [tool.kind, reveal, scene.id]);
  const finishPolygon = () => {
    const points = cornersRef.current;
    setCorners([]);
    if (!points.length) return;
    const problem = polygonProblem(points);
    if (problem) props.problem(problem);
    else props.drawFog({ reveal, points });
  };
  // The latest closer, so a key press always draws on the current scene.
  const finishRef = useRef(finishPolygon);
  finishRef.current = finishPolygon;
  useEffect(() => {
    if (tool.kind !== "polygon") return;
    const key = (event: KeyboardEvent) => {
      // Typing in a field keeps its keys; a focused radio button or
      // checkbox (the tool just chosen) does not.
      const target = event.target as HTMLElement | null;
      const typing =
        target?.closest("textarea, select, [contenteditable]") ||
        (target instanceof HTMLInputElement &&
          !["radio", "checkbox", "button"].includes(target.type));
      if (typing) return;
      if (event.key === "Enter") finishRef.current();
      else if (event.key === "Escape") setCorners([]);
      else if (event.key === "Backspace")
        setCorners(cornersRef.current.slice(0, -1));
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [tool.kind]);
  const pointer = (event: Konva.KonvaEventObject<MouseEvent>) =>
    event.target.getStage()?.getRelativePointerPosition() ?? null;

  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry)
        setSize({
          width: Math.floor(entry.contentRect.width),
          height: Math.floor(entry.contentRect.height),
        });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    manualCamera.current = false;
    previousSize.current = { width: 0, height: 0 };
  }, [scene.id, area.width, area.height, props.fitRequest]);
  const ready = size.width > 0 && size.height > 0;
  useEffect(() => {
    if (!ready) return;
    const previous = previousSize.current;
    previousSize.current = size;
    if (manualCamera.current && previous.width && previous.height) {
      setCamera((c) => ({
        ...c,
        x: c.x + (size.width - previous.width) / 2,
        y: c.y + (size.height - previous.height) / 2,
      }));
      return;
    }
    const scale = Math.min(
      MAX_SCALE,
      Math.max(
        MIN_SCALE,
        Math.min(size.width / area.width, size.height / area.height) * 0.95,
      ),
    );
    setCamera({
      scale,
      x: (size.width - area.width * scale) / 2,
      y: (size.height - area.height * scale) / 2,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    scene.id,
    area.width,
    area.height,
    ready,
    size.width,
    size.height,
    props.fitRequest,
  ]);

  const zoom = (event: Konva.KonvaEventObject<WheelEvent>) => {
    manualCamera.current = true;
    event.evt.preventDefault();
    const stage = event.target.getStage();
    const pointer = stage?.getPointerPosition();
    if (!pointer) return;
    const factor = event.evt.deltaY < 0 ? 1.1 : 1 / 1.1;
    const scale = Math.min(
      MAX_SCALE,
      Math.max(MIN_SCALE, camera.scale * factor),
    );
    const anchor = {
      x: (pointer.x - camera.x) / camera.scale,
      y: (pointer.y - camera.y) / camera.scale,
    };
    setCamera({
      scale,
      x: pointer.x - anchor.x * scale,
      y: pointer.y - anchor.y * scale,
    });
  };
  const click = (event: Konva.KonvaEventObject<MouseEvent>) => {
    const stage = event.target.getStage();
    if (!stage) return;
    if (event.evt.altKey && !props.disabled) {
      const point = stage.getRelativePointerPosition();
      if (point) props.ping(point);
      return;
    }
    if (props.pointerMode || mode !== "select") return;
    if (tool.kind === "polygon") {
      const point = stage.getRelativePointerPosition();
      if (!point) return;
      const corner = snapCorner(point, grid, props.snap);
      const last = cornersRef.current[cornersRef.current.length - 1];
      if (!last || last[0] !== corner[0] || last[1] !== corner[1])
        setCorners([...cornersRef.current, corner]);
      return;
    }
    if (drawing) return;
    // A click on the map or the empty board clears the selection.
    if (!event.target.findAncestor(".token", true)) props.select(null);
  };
  const now = Date.now();
  const outline = reveal ? "#4caf50" : "#e53935";

  return (
    <div
      className="tabletop-board"
      ref={box}
      style={{
        cursor:
          drawing || props.pointerMode || mode === "pen" || mode === "ruler"
            ? "crosshair"
            : mode === "pan"
              ? "grab"
              : "default",
      }}
    >
      {ready && (
        <Stage
          width={size.width}
          height={size.height}
          x={camera.x}
          y={camera.y}
          scaleX={camera.scale}
          scaleY={camera.scale}
          draggable={
            !drawing &&
            !props.pointerMode &&
            (mode === "pan" || mode === "select")
          }
          onMouseDown={(event) => {
            if (
              !drawing &&
              !props.pointerMode &&
              !event.evt.altKey &&
              !event.evt.button &&
              (mode === "pen" || mode === "ruler")
            ) {
              const point = pointer(event);
              if (point && mode === "pen") {
                activeStroke.current = [point.x, point.y];
                setStroke(activeStroke.current);
              }
              if (point && mode === "ruler") {
                activeMeasure.current = point;
                setMeasure({ start: point, end: point });
              }
              return;
            }
            if (
              props.pointerMode &&
              !props.disabled &&
              !event.evt.altKey &&
              !event.evt.button
            ) {
              const point = pointer(event);
              if (point) {
                activeLaserSend.current = laserSend.current;
                laserPoint.current = point;
                localLaser.current = [{ ...point, at: Date.now() }];
                setLocalLaserActive(true);
                laserLast.current = Date.now();
                activeLaserSend.current?.(point, true);
              }
              return;
            }
            if (
              tool.kind !== "rect" ||
              props.pointerMode ||
              event.evt.altKey ||
              event.evt.button
            )
              return;
            const point = pointer(event);
            setRectStart(point);
            setCursor(point);
          }}
          onMouseMove={(event) => {
            const point = pointer(event);
            if (
              (activeStroke.current || activeMeasure.current) &&
              !(event.evt.buttons & 1)
            ) {
              finishGesture();
              return;
            }
            if (activeStroke.current && point) {
              if (activeStroke.current.length >= MAX_STROKE_VALUES) return;
              activeStroke.current = [
                ...activeStroke.current,
                point.x,
                point.y,
              ];
              setStroke(activeStroke.current);
              return;
            }
            if (activeMeasure.current && point) {
              setMeasure({ start: activeMeasure.current, end: point });
              return;
            }
            if (laserPoint.current) {
              if (!(event.evt.buttons & 1)) {
                stopLaser();
                return;
              }
              const point = pointer(event);
              if (point) {
                laserPoint.current = point;
                const now = Date.now();
                localLaser.current = [
                  ...localLaser.current
                    .filter((p) => now - p.at < LASER_TRAIL)
                    .slice(-99),
                  { ...point, at: now },
                ];
                laserDirty.current = true;
              }
              return;
            }
            if (drawing) setCursor(pointer(event));
          }}
          onMouseUp={(event) => {
            if (activeStroke.current || activeMeasure.current) {
              finishGesture();
              return;
            }
            if (tool.kind !== "rect" || !rectStart) return;
            const end = pointer(event) ?? cursor ?? rectStart;
            setRectStart(null);
            const points = rectFromDrag(rectStart, end, grid, props.snap);
            // With snapping a click takes the clicked square; without, a
            // click has no area and draws nothing.
            if (!polygonProblem(points)) props.drawFog({ reveal, points });
          }}
          onDblClick={() => {
            if (tool.kind === "polygon") finishPolygon();
          }}
          onDragEnd={(event) => {
            const stage = event.target;
            if (stage === stage.getStage()) {
              manualCamera.current = true;
              setCamera((c) => ({ ...c, x: stage.x(), y: stage.y() }));
            }
          }}
          onWheel={zoom}
          onClick={click}
        >
          <Layer listening={false}>
            {mapImage ? (
              <KonvaImage
                image={mapImage}
                width={area.width}
                height={area.height}
              />
            ) : (
              <Rect width={area.width} height={area.height} fill="#2a2633" />
            )}
            {scene.settings.grid.shown && (
              <Shape
                stroke="rgba(255,255,255,0.35)"
                strokeWidth={1}
                strokeScaleEnabled={false}
                sceneFunc={(context, shape) => {
                  const { cell, offset_x, offset_y } = scene.settings.grid;
                  context.beginPath();
                  for (
                    let x = ((offset_x % cell) + cell) % cell;
                    x <= area.width;
                    x += cell
                  ) {
                    context.moveTo(x, 0);
                    context.lineTo(x, area.height);
                  }
                  for (
                    let y = ((offset_y % cell) + cell) % cell;
                    y <= area.height;
                    y += cell
                  ) {
                    context.moveTo(0, y);
                    context.lineTo(area.width, y);
                  }
                  context.strokeShape(shape);
                }}
              />
            )}
          </Layer>
          {scene.fog.enabled && (
            // Its own layer: uncovering cuts holes in the fog, not the map.
            <Layer listening={false} opacity={gm ? 0.5 : 1}>
              <Shape
                sceneFunc={(context) => {
                  const canvas = context._context;
                  // Beyond the map stays covered too, as the server counts it.
                  const pad = Math.max(area.width, area.height);
                  canvas.save();
                  canvas.fillStyle = FOG_COLOUR;
                  canvas.fillRect(
                    -pad,
                    -pad,
                    area.width + pad * 2,
                    area.height + pad * 2,
                  );
                  for (const shape of scene.fog.shapes) {
                    canvas.globalCompositeOperation = shape.reveal
                      ? "destination-out"
                      : "source-over";
                    canvas.beginPath();
                    shape.points.forEach(([x, y], i) =>
                      i ? canvas.lineTo(x, y) : canvas.moveTo(x, y),
                    );
                    canvas.closePath();
                    canvas.fill();
                  }
                  canvas.restore();
                }}
              />
            </Layer>
          )}
          <Layer>
            {scene.tokens.map((token) => (
              <TokenNode
                key={token.id}
                {...props}
                token={token}
                position={tokenPosition(state, token)}
              />
            ))}
          </Layer>
          <Layer listening={false}>
            {[
              ...(annotations[scene.id] ?? []),
              ...(stroke ? [stroke] : []),
            ].map((points, i) => (
              <Line
                key={i}
                points={points}
                stroke="#ffd34d"
                strokeWidth={3}
                strokeScaleEnabled={false}
                lineCap="round"
                lineJoin="round"
              />
            ))}
            {measure && (
              <>
                <Line
                  points={[
                    measure.start.x,
                    measure.start.y,
                    measure.end.x,
                    measure.end.y,
                  ]}
                  stroke="#ffd34d"
                  strokeWidth={2}
                  strokeScaleEnabled={false}
                />
                <Text
                  x={measure.end.x}
                  y={measure.end.y}
                  text={`${(Math.hypot(measure.end.x - measure.start.x, measure.end.y - measure.start.y) / grid.cell).toFixed(1)} cells`}
                  fontSize={16 / camera.scale}
                  fill="#ffd34d"
                  stroke="#111111"
                  strokeWidth={4 / camera.scale}
                  fillAfterStrokeEnabled
                />
              </>
            )}
          </Layer>
          <LaserLayer
            lasers={state.lasers}
            sceneId={scene.id}
            scale={camera.scale}
            local={localLaser}
            localActive={localLaserActive}
          />
          <Layer listening={false}>
            {state.pings
              .filter((p) => p.sceneId === scene.id)
              .map((p) => {
                const age = Math.min(1, (now - p.at) / PING_LIFETIME);
                return (
                  <Circle
                    key={p.id}
                    x={p.x}
                    y={p.y}
                    radius={scene.settings.grid.cell * (0.4 + age)}
                    stroke="#ffd34d"
                    strokeWidth={4}
                    strokeScaleEnabled={false}
                    opacity={1 - age}
                  />
                );
              })}
          </Layer>
          {drawing && (
            <Layer listening={false}>
              {tool.kind === "rect" && rectStart && cursor && (
                <Line
                  points={flat(
                    rectFromDrag(rectStart, cursor, grid, props.snap),
                  )}
                  closed
                  stroke={outline}
                  strokeWidth={2}
                  strokeScaleEnabled={false}
                  dash={[8, 6]}
                />
              )}
              {tool.kind === "polygon" && corners.length > 0 && (
                <>
                  <Line
                    points={[
                      ...flat(corners),
                      ...(cursor ? snapCorner(cursor, grid, props.snap) : []),
                    ]}
                    stroke={outline}
                    strokeWidth={2}
                    strokeScaleEnabled={false}
                    dash={[8, 6]}
                  />
                  {corners.map(([x, y], i) => (
                    <Circle
                      key={i}
                      x={x}
                      y={y}
                      radius={4 / camera.scale}
                      fill={outline}
                    />
                  ))}
                </>
              )}
            </Layer>
          )}
        </Stage>
      )}
    </div>
  );
}

function TokenNode({
  view,
  scene,
  campaign,
  playerId,
  species,
  snap,
  pointerMode,
  boardMode,
  disabled,
  selected,
  select,
  move,
  drag,
  tool,
  token,
  position,
}: BoardProps & { token: Token; position: Point }) {
  const settings = token.settings;
  const radius = (settings.size * scene.settings.grid.cell) / 2;
  const picture = tokenPicture(token, campaign, species);
  const uploaded = useTableImage(
    picture.kind === "upload" ? picture.hash : null,
  );
  const image = useImageElement(
    picture.kind === "sprite" ? picture.src : uploaded,
  );
  const draggable =
    !disabled &&
    !pointerMode &&
    (boardMode ?? "select") === "select" &&
    tool.kind === "move" &&
    canMove(view, scene, token, playerId, campaign.gm_id);
  // On the GM's board, faded: hidden (dashed too), or lost in fog to players.
  const faded =
    settings.hidden ||
    (campaign.gm_id === playerId && fogHides(scene, token, campaign.gm_id));
  const lastDrag = useRef(0);
  const combatant = settings.sheet_id
    ? campaign.battle?.combatants.find((c) => c.sheet_id === settings.sheet_id)
    : undefined;
  const hp =
    combatant &&
    combatant.max_hp > 0 &&
    canViewBattleHp(campaign, playerId, combatant)
      ? Math.max(0, Math.min(1, combatant.hp / combatant.max_hp))
      : null;
  const crop =
    image && picture.kind === "sprite" ? visibleSpriteBounds(image) : null;
  const imageWidth = crop?.width ?? image?.width ?? 1;
  const imageHeight = crop?.height ?? image?.height ?? 1;
  const fit = Math.min((radius * 2) / imageWidth, (radius * 2) / imageHeight);
  const font = Math.max(10, scene.settings.grid.cell * 0.22);
  const isSelected = selected === token.id;
  return (
    <Group
      name="token"
      x={position.x}
      y={position.y}
      draggable={draggable}
      opacity={faded ? 0.5 : 1}
      onClick={(event) => {
        // Alt+click pings, and fog tools take clicks on tokens too.
        if (
          event.evt.altKey ||
          pointerMode ||
          (boardMode ?? "select") !== "select" ||
          tool.kind !== "move"
        )
          return;
        event.cancelBubble = true;
        select(token.id);
      }}
      onDragMove={(event) => {
        const now = Date.now();
        if (now - lastDrag.current < 1000 / DRAG_RATE) return;
        lastDrag.current = now;
        drag(token, event.target.position());
      }}
      onDragEnd={(event) => {
        const node = event.target;
        const point = snap
          ? snapToGrid(node.position(), scene.settings.grid, settings.size)
          : node.position();
        node.position(point);
        move(token, point);
      }}
    >
      <Circle radius={radius} fill="#3b3548" />
      {image ? (
        <Group
          clipFunc={(context) => context.arc(0, 0, radius, 0, Math.PI * 2)}
        >
          <KonvaImage
            image={image}
            crop={crop ?? undefined}
            width={imageWidth * fit}
            height={imageHeight * fit}
            x={(-imageWidth * fit) / 2}
            y={(-imageHeight * fit) / 2}
          />
        </Group>
      ) : (
        picture.kind === "initials" && (
          <Text
            text={picture.text}
            fontSize={radius * 0.8}
            fill="#ffffff"
            width={radius * 2}
            height={radius * 2}
            x={-radius}
            y={-radius}
            align="center"
            verticalAlign="middle"
          />
        )
      )}
      <Circle
        radius={radius}
        stroke={isSelected ? "#ffd34d" : "#ffffff"}
        strokeWidth={isSelected ? 3 : 1.5}
        strokeScaleEnabled={false}
        dash={settings.hidden ? [6, 4] : undefined}
      />
      {hp !== null && (
        <Group y={-radius - font * 0.6}>
          <Rect
            x={-radius}
            width={radius * 2}
            height={font * 0.4}
            fill="#222"
          />
          <Rect
            x={-radius}
            width={radius * 2 * hp}
            height={font * 0.4}
            fill={hp > 0.5 ? "#4caf50" : hp > 0.2 ? "#ffb300" : "#e53935"}
          />
        </Group>
      )}
      {settings.label && (
        <Text
          text={settings.label}
          fontSize={font}
          fill="#ffffff"
          stroke="#000000"
          strokeWidth={3}
          fillAfterStrokeEnabled
          width={radius * 6}
          x={-radius * 3}
          y={radius + 2}
          align="center"
          listening={false}
        />
      )}
    </Group>
  );
}
