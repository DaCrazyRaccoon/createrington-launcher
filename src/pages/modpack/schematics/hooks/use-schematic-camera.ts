import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type RefObject,
  type WheelEvent,
} from "react";
import {
  approach,
  headingsOf,
  takeOff,
  type Camera,
  type Flight,
  type Orbit,
} from "@/lib/schematicScene";

export type CameraMode = "orbit" | "flight";

interface SchematicCameraOptions {
  canvas: RefObject<HTMLCanvasElement | null>;
  draw: (camera: Camera) => void;
}

interface Motion {
  targetDistance: number;
  yawVelocity: number;
  pitchVelocity: number;
  velocity: [number, number, number];
  speed: number;
  keys: Set<string>;
  dragging: boolean;
  lastDrag: number;
  unlockedAt: number;
  frame: number;
  lastFrame: number;
}

const TURN_PER_PIXEL = 0.01;
const LOOK_PER_PIXEL = 0.0022;
const ZOOM_PER_WHEEL = 0.0015;
const SPEED_PER_WHEEL = 0.001;
const MIN_DISTANCE = 2;
const MAX_ZOOM_OUT = 4;
const MAX_PITCH = 1.5;
const MAX_LOOK = Math.PI / 2 - 0.01;
const ZOOM_TIME = 0.08;
const GLIDE_TIME = 0.12;
const MAX_GLIDE = 6;
const FLY_TIME = 0.3;
const FLY_SPEED = 10.9;
const SPRINT = 2;
const MIN_SPEED = 0.1;
const MAX_SPEED = 8;
const MAX_FRAME = 0.05;
const STILL = 0.002;
const HELD_STILL_MS = 80;
const RELEASE_GRACE_MS = 300;
const MOVEMENT_KEYS = new Set([
  "KeyW",
  "KeyA",
  "KeyS",
  "KeyD",
  "Space",
  "ShiftLeft",
  "ShiftRight",
  "ControlLeft",
  "ControlRight",
]);

function clamp(value: number, limit: number): number {
  return Math.max(-limit, Math.min(limit, value));
}

function lockPointer(canvas: HTMLCanvasElement) {
  try {
    const result = canvas.requestPointerLock({ unadjustedMovement: true });
    if (result instanceof Promise) {
      result.catch(() => canvas.requestPointerLock());
    }
  } catch {
    canvas.requestPointerLock();
  }
}

function wantedVelocity(
  flight: Flight,
  keys: Set<string>,
  speed: number,
): [number, number, number] {
  const { forward, right } = headingsOf(flight);
  const ahead = (keys.has("KeyW") ? 1 : 0) - (keys.has("KeyS") ? 1 : 0);
  const side = (keys.has("KeyD") ? 1 : 0) - (keys.has("KeyA") ? 1 : 0);
  const rise =
    (keys.has("Space") ? 1 : 0) -
    (keys.has("ShiftLeft") || keys.has("ShiftRight") ? 1 : 0);
  const sprint = keys.has("ControlLeft") || keys.has("ControlRight");
  const pace = FLY_SPEED * speed * (sprint ? SPRINT : 1);
  const planar = Math.hypot(ahead, side) || 1;
  return [
    ((forward[0] * ahead + right[0] * side) / planar) * pace,
    rise * pace,
    ((forward[2] * ahead + right[2] * side) / planar) * pace,
  ];
}

export function useSchematicCamera({ canvas, draw }: SchematicCameraOptions) {
  const orbit = useRef<Orbit | null>(null);
  const fitted = useRef<Orbit | null>(null);
  const flight = useRef<Flight | null>(null);
  const center = useRef<[number, number, number]>([0, 0, 0]);
  const mode = useRef<CameraMode>("orbit");
  const motion = useRef<Motion>({
    targetDistance: 0,
    yawVelocity: 0,
    pitchVelocity: 0,
    velocity: [0, 0, 0],
    speed: 1,
    keys: new Set(),
    dragging: false,
    lastDrag: 0,
    unlockedAt: 0,
    frame: 0,
    lastFrame: 0,
  });
  const drawRef = useRef(draw);
  const [modeShown, setModeShown] = useState<CameraMode>("orbit");
  const [locked, setLocked] = useState(false);

  const loop = useRef<(now: number) => void>(() => {});

  useEffect(() => {
    drawRef.current = draw;
  });

  const tick = useCallback((now: number) => {
    const m = motion.current;
    m.frame = 0;
    const seconds = Math.min(MAX_FRAME, (now - m.lastFrame) / 1000);
    m.lastFrame = now;
    let moving = false;
    if (mode.current === "orbit") {
      const o = orbit.current;
      if (!o) return;
      o.distance = approach(o.distance, m.targetDistance, seconds, ZOOM_TIME);
      if (Math.abs(o.distance - m.targetDistance) > STILL) moving = true;
      else o.distance = m.targetDistance;
      if (!m.dragging) {
        if (
          Math.abs(m.yawVelocity) > STILL ||
          Math.abs(m.pitchVelocity) > STILL
        ) {
          o.yaw += m.yawVelocity * seconds;
          o.pitch = clamp(o.pitch + m.pitchVelocity * seconds, MAX_PITCH);
          const decay = Math.exp(-seconds / GLIDE_TIME);
          m.yawVelocity *= decay;
          m.pitchVelocity *= decay;
          moving = true;
        } else {
          m.yawVelocity = 0;
          m.pitchVelocity = 0;
        }
      }
      drawRef.current(o);
    } else {
      const f = flight.current;
      if (!f) return;
      const wanted = wantedVelocity(f, m.keys, m.speed);
      for (let axis = 0; axis < 3; axis++) {
        m.velocity[axis] = approach(
          m.velocity[axis],
          wanted[axis],
          seconds,
          FLY_TIME,
        );
        f.position[axis] += m.velocity[axis] * seconds;
      }
      if (m.keys.size > 0 || Math.hypot(...m.velocity) > STILL) moving = true;
      else m.velocity = [0, 0, 0];
      drawRef.current(f);
    }
    if (moving) m.frame = requestAnimationFrame((next) => loop.current(next));
  }, []);

  useEffect(() => {
    loop.current = tick;
  }, [tick]);

  const wake = useCallback(() => {
    const m = motion.current;
    if (m.frame) return;
    m.lastFrame = performance.now();
    m.frame = requestAnimationFrame(tick);
  }, [tick]);

  useEffect(() => {
    const m = motion.current;
    const element = canvas.current;
    function onLockChange() {
      const held = element !== null && document.pointerLockElement === element;
      setLocked(held);
      if (!held) {
        m.keys.clear();
        m.unlockedAt = performance.now();
      }
    }
    function onMouseMove(event: MouseEvent) {
      const f = flight.current;
      if (!f || document.pointerLockElement !== element) return;
      f.yaw += event.movementX * LOOK_PER_PIXEL;
      f.pitch = clamp(f.pitch + event.movementY * LOOK_PER_PIXEL, MAX_LOOK);
      wake();
    }
    function onKey(event: KeyboardEvent) {
      const held = document.pointerLockElement === element;
      if (event.code === "Escape" && event.type === "keydown") {
        if (held) {
          document.exitPointerLock();
          event.stopImmediatePropagation();
        } else if (performance.now() - m.unlockedAt < RELEASE_GRACE_MS) {
          event.stopImmediatePropagation();
        }
        return;
      }
      if (!held || !MOVEMENT_KEYS.has(event.code)) return;
      event.preventDefault();
      if (event.type === "keydown") m.keys.add(event.code);
      else m.keys.delete(event.code);
      wake();
    }
    function onBlur() {
      m.keys.clear();
    }
    document.addEventListener("pointerlockchange", onLockChange);
    document.addEventListener("mousemove", onMouseMove);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    window.addEventListener("blur", onBlur);
    return () => {
      document.removeEventListener("pointerlockchange", onLockChange);
      document.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
      window.removeEventListener("blur", onBlur);
      cancelAnimationFrame(m.frame);
      m.frame = 0;
      if (element !== null && document.pointerLockElement === element) {
        document.exitPointerLock();
      }
    };
  }, [canvas, wake]);

  const fit = useCallback(
    (start: Orbit, at: [number, number, number]) => {
      const m = motion.current;
      fitted.current = start;
      orbit.current = { ...start };
      center.current = at;
      flight.current = null;
      mode.current = "orbit";
      m.targetDistance = start.distance;
      m.yawVelocity = 0;
      m.pitchVelocity = 0;
      m.velocity = [0, 0, 0];
      setModeShown("orbit");
      wake();
    },
    [wake],
  );

  const setMode = useCallback(
    (next: CameraMode) => {
      const o = orbit.current;
      if (next === mode.current || !o) return;
      const m = motion.current;
      if (next === "flight") {
        o.distance = m.targetDistance;
        flight.current = takeOff(o, center.current);
        m.velocity = [0, 0, 0];
        m.keys.clear();
      } else if (document.pointerLockElement) {
        document.exitPointerLock();
      }
      m.yawVelocity = 0;
      m.pitchVelocity = 0;
      mode.current = next;
      setModeShown(next);
      wake();
    },
    [wake],
  );

  const reset = useCallback(() => {
    const start = fitted.current;
    if (!start) return;
    const m = motion.current;
    orbit.current = { ...start };
    m.targetDistance = start.distance;
    m.yawVelocity = 0;
    m.pitchVelocity = 0;
    m.velocity = [0, 0, 0];
    if (mode.current === "flight") {
      flight.current = takeOff(start, center.current);
    }
    wake();
  }, [wake]);

  function onPointerDown(event: PointerEvent<HTMLCanvasElement>) {
    const m = motion.current;
    if (mode.current === "flight") {
      if (document.pointerLockElement !== event.currentTarget) {
        lockPointer(event.currentTarget);
      }
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    m.dragging = true;
    m.lastDrag = performance.now();
    m.yawVelocity = 0;
    m.pitchVelocity = 0;
  }

  function onPointerMove(event: PointerEvent<HTMLCanvasElement>) {
    const m = motion.current;
    const o = orbit.current;
    if (mode.current !== "orbit" || !m.dragging || !o) return;
    const now = performance.now();
    const seconds = (now - m.lastDrag) / 1000;
    const dYaw = event.movementX * TURN_PER_PIXEL;
    const dPitch = event.movementY * TURN_PER_PIXEL;
    o.yaw += dYaw;
    o.pitch = clamp(o.pitch + dPitch, MAX_PITCH);
    if (seconds > 0) {
      m.yawVelocity = 0.6 * m.yawVelocity + (0.4 * dYaw) / seconds;
      m.pitchVelocity = 0.6 * m.pitchVelocity + (0.4 * dPitch) / seconds;
    }
    m.lastDrag = now;
    wake();
  }

  function onPointerUp() {
    const m = motion.current;
    if (!m.dragging) return;
    m.dragging = false;
    if (performance.now() - m.lastDrag > HELD_STILL_MS) {
      m.yawVelocity = 0;
      m.pitchVelocity = 0;
    }
    m.yawVelocity = clamp(m.yawVelocity, MAX_GLIDE);
    m.pitchVelocity = clamp(m.pitchVelocity, MAX_GLIDE);
    wake();
  }

  function onWheel(event: WheelEvent<HTMLCanvasElement>) {
    const m = motion.current;
    const start = fitted.current;
    if (!start) return;
    if (mode.current === "flight") {
      m.speed = Math.max(
        MIN_SPEED,
        Math.min(
          MAX_SPEED,
          m.speed * Math.exp(-event.deltaY * SPEED_PER_WHEEL),
        ),
      );
      return;
    }
    m.targetDistance = Math.max(
      MIN_DISTANCE,
      Math.min(
        start.distance * MAX_ZOOM_OUT,
        m.targetDistance * Math.exp(event.deltaY * ZOOM_PER_WHEEL),
      ),
    );
    wake();
  }

  return {
    mode: modeShown,
    locked,
    fit,
    setMode,
    reset,
    redraw: wake,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onWheel,
  };
}
