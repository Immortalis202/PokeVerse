// The tabletop canvas: map, grid, tokens and pings, with pan, zoom and
// token dragging (docs/VIRTUAL-TABLETOP.md, step 5). Plain on purpose; the
// page around it sends what happens here to the server.
import { useEffect, useRef, useState } from "react";
import type Konva from "konva";
import {
  Circle,
  Group,
  Image as KonvaImage,
  Layer,
  Rect,
  Shape,
  Stage,
  Text,
} from "react-konva";
import type { Campaign } from "./bindings/Campaign";
import type { Scene } from "./bindings/Scene";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { SpeciesSummary } from "./catalog";
import { canViewBattleHp } from "./battleHpVisibility";
import { useImageElement, useTableImage } from "./tabletopImages";
import {
  canMove,
  DRAG_RATE,
  PING_LIFETIME,
  sceneArea,
  snapToGrid,
  tokenPicture,
  tokenPosition,
  type Point,
  type TableState,
} from "./tabletopState";

const MIN_SCALE = 0.05;
const MAX_SCALE = 8;

export type BoardProps = {
  view: Tabletop;
  scene: Scene;
  state: TableState;
  campaign: Campaign;
  playerId: string;
  species: readonly SpeciesSummary[];
  snap: boolean;
  /** Nothing can be dragged (while disconnected). */
  disabled: boolean;
  selected: string | null;
  select: (tokenId: string | null) => void;
  /** A token was dropped at its new place (already snapped). */
  move: (token: Token, point: Point) => void;
  /** A token is being dragged; called at most `DRAG_RATE` times a second. */
  drag: (token: Token, point: Point) => void;
  ping: (point: Point) => void;
};

export default function TabletopBoard(props: BoardProps) {
  const { scene, state } = props;
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [camera, setCamera] = useState({ x: 0, y: 0, scale: 1 });
  const map = scene.settings.map;
  const area = sceneArea(scene);
  const mapUrl = useTableImage(map?.hash ?? null);
  const mapImage = useImageElement(mapUrl);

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
  // A new scene or map starts fitted to the board.
  const ready = size.width > 0 && size.height > 0;
  useEffect(() => {
    if (!ready) return;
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
  }, [scene.id, area.width, area.height, ready]);

  const zoom = (event: Konva.KonvaEventObject<WheelEvent>) => {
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
    if (event.evt.altKey) {
      const point = stage.getRelativePointerPosition();
      if (point) props.ping(point);
      return;
    }
    // A click on the map or the empty board clears the selection.
    if (!event.target.findAncestor(".token", true)) props.select(null);
  };
  const now = Date.now();

  return (
    <div className="tabletop-board" ref={box}>
      {ready && (
        <Stage
          width={size.width}
          height={size.height}
          x={camera.x}
          y={camera.y}
          scaleX={camera.scale}
          scaleY={camera.scale}
          draggable
          onDragEnd={(event) => {
            const stage = event.target;
            if (stage === stage.getStage())
              setCamera((c) => ({ ...c, x: stage.x(), y: stage.y() }));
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
  disabled,
  selected,
  select,
  move,
  drag,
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
    !disabled && canMove(view, scene, token, playerId, campaign.gm_id);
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
  const fit = image
    ? Math.min((radius * 2) / image.width, (radius * 2) / image.height)
    : 1;
  const font = Math.max(10, scene.settings.grid.cell * 0.22);
  const isSelected = selected === token.id;
  return (
    <Group
      name="token"
      x={position.x}
      y={position.y}
      draggable={draggable}
      opacity={settings.hidden ? 0.5 : 1}
      onClick={(event) => {
        if (event.evt.altKey) return;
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
            width={image.width * fit}
            height={image.height * fit}
            x={(-image.width * fit) / 2}
            y={(-image.height * fit) / 2}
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
          strokeWidth={0.5}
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
