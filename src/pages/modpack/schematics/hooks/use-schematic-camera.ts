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
  takeOff,
  type Camera,
  type Flight,
  type Orbit,
} from "@/lib/schematic/camera";
import {
  eyeOf,
  glideOfDrag,
  glideOnRelease,
  landed,
  lookedAround,
  MOVEMENT_KEYS,
  NO_GLIDE,
  pacedBy,
  stepFlight,
  stepOrbit,
  stepWalk,
  turnedOrbit,
  zoomedBy,
  type Aim,
  type Glide,
  type Walker,
} from "@/lib/schematic/movement";
import type { Vec3 } from "@/lib/schematic/vectors";
import type { Solids } from "@/lib/schematic/walking";

export type CameraMode = "orbit" | "flight" | "walk";

interface SchematicCameraOptions {
  canvas: RefObject<HTMLCanvasElement | null>;
  draw: (camera: Camera, floor?: boolean) => void;
  solids: Solids;
}

interface Motion {
  targetDistance: number;
  glide: Glide;
  velocity: Vec3;
  pace: number;
  keys: Set<string>;
  dragging: boolean;
  lastDrag: number;
  unlockedAt: number;
  frame: number;
  lastFrame: number;
  drift: number;
}

interface Eye extends Aim {
  eye: Vec3;
}

const MAX_FRAME = 0.05;
const RELEASE_GRACE_MS = 300;

function lockPointer(canvas: HTMLCanvasElement) {
  const plainly = () => {
    if (!canvas.isConnected) return;
    try {
      const result = canvas.requestPointerLock();
      if (result instanceof Promise) result.catch(() => {});
    } catch {
      return;
    }
  };
  try {
    const result = canvas.requestPointerLock({ unadjustedMovement: true });
    if (result instanceof Promise) result.catch(plainly);
  } catch {
    plainly();
  }
}

export function useSchematicCamera({
  canvas,
  draw,
  solids,
}: SchematicCameraOptions) {
  const orbit = useRef<Orbit | null>(null);
  const fitted = useRef<Orbit | null>(null);
  const flight = useRef<Flight | null>(null);
  const walker = useRef<Walker | null>(null);
  const center = useRef<Vec3>([0, 0, 0]);
  const height = useRef(0);
  const mode = useRef<CameraMode>("orbit");
  const motion = useRef<Motion>({
    targetDistance: 0,
    glide: NO_GLIDE,
    velocity: [0, 0, 0],
    pace: 1,
    keys: new Set(),
    dragging: false,
    lastDrag: 0,
    unlockedAt: 0,
    frame: 0,
    lastFrame: 0,
    drift: 0,
  });
  const drawRef = useRef(draw);
  const solidsRef = useRef(solids);
  const loop = useRef<(now: number) => void>(() => {});
  const [modeShown, setModeShown] = useState<CameraMode>("orbit");
  const [locked, setLocked] = useState(false);

  useEffect(() => {
    drawRef.current = draw;
    solidsRef.current = solids;
  });

  const tick = useCallback((now: number) => {
    const m = motion.current;
    m.frame = 0;
    const seconds = Math.min(MAX_FRAME, (now - m.lastFrame) / 1000);
    m.lastFrame = now;
    let moving = false;
    if (mode.current === "orbit") {
      if (!orbit.current) return;
      const step = stepOrbit(
        orbit.current,
        {
          distance: m.targetDistance,
          glide: m.glide,
          drift: m.drift,
          dragging: m.dragging,
        },
        seconds,
      );
      orbit.current = step.orbit;
      m.glide = step.glide;
      moving = step.moving;
      drawRef.current(step.orbit);
    } else if (mode.current === "flight") {
      if (!flight.current) return;
      const step = stepFlight(
        flight.current,
        m.velocity,
        m.keys,
        m.pace,
        seconds,
      );
      flight.current = step.flight;
      m.velocity = step.velocity;
      moving = step.moving;
      drawRef.current(step.flight);
    } else {
      if (!walker.current) return;
      const step = stepWalk(walker.current, m.keys, solidsRef.current, seconds);
      walker.current = step.walker;
      moving = step.moving;
      drawRef.current(
        {
          kind: "flight",
          yaw: step.walker.yaw,
          pitch: step.walker.pitch,
          position: eyeOf(step.walker),
        },
        true,
      );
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
      if (document.pointerLockElement !== element) return;
      const { movementX, movementY } = event;
      if (mode.current === "walk") {
        if (!walker.current) return;
        walker.current = lookedAround(walker.current, movementX, movementY);
      } else {
        if (!flight.current) return;
        flight.current = lookedAround(flight.current, movementX, movementY);
      }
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
    (start: Orbit, at: Vec3, size: Vec3) => {
      const m = motion.current;
      fitted.current = start;
      orbit.current = { ...start };
      center.current = at;
      height.current = size[1];
      flight.current = null;
      walker.current = null;
      mode.current = "orbit";
      m.targetDistance = start.distance;
      m.glide = NO_GLIDE;
      m.velocity = [0, 0, 0];
      setModeShown("orbit");
      wake();
    },
    [wake],
  );

  const currentEye = useCallback((): Eye | null => {
    const o = orbit.current;
    if (!o) return null;
    if (mode.current === "flight" && flight.current) {
      const f = flight.current;
      return { eye: [...f.position], yaw: f.yaw, pitch: f.pitch };
    }
    if (mode.current === "walk" && walker.current) {
      const w = walker.current;
      return { eye: eyeOf(w), yaw: w.yaw, pitch: w.pitch };
    }
    const settled = { ...o, distance: motion.current.targetDistance };
    orbit.current = settled;
    const f = takeOff(settled, center.current);
    return { eye: f.position, yaw: f.yaw, pitch: f.pitch };
  }, []);

  const land = useCallback((eye: Vec3, aim: Aim) => {
    walker.current = landed(eye, aim, solidsRef.current, height.current);
  }, []);

  const setMode = useCallback(
    (next: CameraMode) => {
      const from = currentEye();
      if (next === mode.current || !from) return;
      const m = motion.current;
      m.velocity = [0, 0, 0];
      m.keys.clear();
      if (next === "flight") {
        flight.current = {
          kind: "flight",
          yaw: from.yaw,
          pitch: from.pitch,
          position: from.eye,
        };
      } else if (next === "walk") {
        land(from.eye, from);
      } else if (document.pointerLockElement) {
        document.exitPointerLock();
      }
      m.glide = NO_GLIDE;
      mode.current = next;
      setModeShown(next);
      wake();
    },
    [currentEye, land, wake],
  );

  const reset = useCallback(() => {
    const start = fitted.current;
    if (!start) return;
    const m = motion.current;
    orbit.current = { ...start };
    m.targetDistance = start.distance;
    m.glide = NO_GLIDE;
    m.velocity = [0, 0, 0];
    if (mode.current === "flight") {
      flight.current = takeOff(start, center.current);
    } else if (mode.current === "walk") {
      const f = takeOff(start, center.current);
      land(f.position, f);
    }
    wake();
  }, [land, wake]);

  const setDrift = useCallback(
    (radiansPerSecond: number) => {
      motion.current.drift = radiansPerSecond;
      if (radiansPerSecond !== 0) wake();
    },
    [wake],
  );

  function onPointerDown(event: PointerEvent<HTMLCanvasElement>) {
    const m = motion.current;
    if (mode.current !== "orbit") {
      if (document.pointerLockElement !== event.currentTarget) {
        lockPointer(event.currentTarget);
      }
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    m.dragging = true;
    m.lastDrag = performance.now();
    m.glide = NO_GLIDE;
  }

  function onPointerMove(event: PointerEvent<HTMLCanvasElement>) {
    const m = motion.current;
    const o = orbit.current;
    if (mode.current !== "orbit" || !m.dragging || !o) return;
    const now = performance.now();
    const seconds = (now - m.lastDrag) / 1000;
    orbit.current = turnedOrbit(o, event.movementX, event.movementY);
    m.glide = glideOfDrag(m.glide, event.movementX, event.movementY, seconds);
    m.lastDrag = now;
    wake();
  }

  function onPointerUp() {
    const m = motion.current;
    if (!m.dragging) return;
    m.dragging = false;
    m.glide = glideOnRelease(m.glide, performance.now() - m.lastDrag);
    wake();
  }

  function onWheel(event: WheelEvent<HTMLCanvasElement>) {
    const m = motion.current;
    const start = fitted.current;
    if (!start) return;
    if (mode.current === "walk") return;
    if (mode.current === "flight") {
      m.pace = pacedBy(m.pace, event.deltaY);
      return;
    }
    m.targetDistance = zoomedBy(m.targetDistance, event.deltaY, start.distance);
    wake();
  }

  return {
    mode: modeShown,
    locked,
    fit,
    setMode,
    reset,
    setDrift,
    redraw: wake,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onWheel,
  };
}
