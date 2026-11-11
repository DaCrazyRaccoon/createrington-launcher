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
} from "@/lib/schematic/camera";
import {
  EYE_HEIGHT,
  GRAVITY,
  JUMP_SPEED,
  MAX_FALL_SPEED,
  moveBody,
  SNEAK_SPEED,
  SPRINT_SPEED,
  standingSpot,
  WALK_SPEED,
  type Body,
  type Solids,
} from "@/lib/schematic/walking";

export type CameraMode = "orbit" | "flight" | "walk";

interface SchematicCameraOptions {
  canvas: RefObject<HTMLCanvasElement | null>;
  draw: (camera: Camera, floor?: boolean) => void;
  solids: Solids;
}

interface Walker {
  yaw: number;
  pitch: number;
  body: Body;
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
  drift: number;
}

type Vec3 = [number, number, number];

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
const GROUND_TIME = 0.08;
const AIR_TIME = 0.35;
const MAX_FRAME = 0.05;
const STILL = 0.002;
const HEADROOM = 2;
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

function planarInput(
  yaw: number,
  keys: Set<string>,
  pace: number,
): [number, number] {
  const { forward, right } = headingsOf({ yaw });
  const ahead = (keys.has("KeyW") ? 1 : 0) - (keys.has("KeyS") ? 1 : 0);
  const side = (keys.has("KeyD") ? 1 : 0) - (keys.has("KeyA") ? 1 : 0);
  const planar = Math.hypot(ahead, side) || 1;
  return [
    ((forward[0] * ahead + right[0] * side) / planar) * pace,
    ((forward[2] * ahead + right[2] * side) / planar) * pace,
  ];
}

function isSprinting(keys: Set<string>): boolean {
  return keys.has("ControlLeft") || keys.has("ControlRight");
}

function isShifting(keys: Set<string>): boolean {
  return keys.has("ShiftLeft") || keys.has("ShiftRight");
}

function wantedVelocity(
  flight: Flight,
  keys: Set<string>,
  speed: number,
): Vec3 {
  const pace = FLY_SPEED * speed * (isSprinting(keys) ? SPRINT : 1);
  const [x, z] = planarInput(flight.yaw, keys, pace);
  const rise = (keys.has("Space") ? 1 : 0) - (isShifting(keys) ? 1 : 0);
  return [x, rise * pace, z];
}

function eyeOf(walker: Walker): Vec3 {
  const [x, y, z] = walker.body.feet;
  return [x, y + EYE_HEIGHT, z];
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
  const ceiling = useRef(0);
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
      const o = orbit.current;
      if (!o) return;
      o.distance = approach(o.distance, m.targetDistance, seconds, ZOOM_TIME);
      if (Math.abs(o.distance - m.targetDistance) > STILL) moving = true;
      else o.distance = m.targetDistance;
      if (m.drift !== 0 && !m.dragging) {
        o.yaw += m.drift * seconds;
        moving = true;
      }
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
    } else if (mode.current === "flight") {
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
    } else {
      const w = walker.current;
      if (!w) return;
      const body = w.body;
      const pace = isSprinting(m.keys)
        ? SPRINT_SPEED
        : isShifting(m.keys)
          ? SNEAK_SPEED
          : WALK_SPEED;
      const [wantedX, wantedZ] = planarInput(w.yaw, m.keys, pace);
      const ease = body.onGround ? GROUND_TIME : AIR_TIME;
      const velocity = body.velocity;
      velocity[0] = approach(velocity[0], wantedX, seconds, ease);
      velocity[2] = approach(velocity[2], wantedZ, seconds, ease);
      if (body.onGround && m.keys.has("Space")) velocity[1] = JUMP_SPEED;
      velocity[1] = Math.max(-MAX_FALL_SPEED, velocity[1] - GRAVITY * seconds);
      w.body = moveBody(
        body,
        [velocity[0] * seconds, velocity[1] * seconds, velocity[2] * seconds],
        solidsRef.current,
      );
      if (
        m.keys.size > 0 ||
        !w.body.onGround ||
        Math.hypot(w.body.velocity[0], w.body.velocity[2]) > STILL
      ) {
        moving = true;
      }
      drawRef.current(
        { kind: "flight", yaw: w.yaw, pitch: w.pitch, position: eyeOf(w) },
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
      const looking = flight.current ?? walker.current;
      if (document.pointerLockElement !== element) return;
      const target = mode.current === "walk" ? walker.current : flight.current;
      if (!target || !looking) return;
      target.yaw += event.movementX * LOOK_PER_PIXEL;
      target.pitch = clamp(
        target.pitch + event.movementY * LOOK_PER_PIXEL,
        MAX_LOOK,
      );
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
      ceiling.current = size[1] + HEADROOM;
      flight.current = null;
      walker.current = null;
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

  const currentEye = useCallback((): {
    eye: Vec3;
    yaw: number;
    pitch: number;
  } | null => {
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
    o.distance = motion.current.targetDistance;
    const f = takeOff(o, center.current);
    return { eye: f.position, yaw: f.yaw, pitch: f.pitch };
  }, []);

  const land = useCallback((eye: Vec3, yaw: number, pitch: number) => {
    const feet: Vec3 = [eye[0], eye[1] - EYE_HEIGHT, eye[2]];
    walker.current = {
      yaw,
      pitch,
      body: {
        feet: standingSpot(feet, solidsRef.current, ceiling.current),
        velocity: [0, 0, 0],
        onGround: false,
      },
    };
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
        land(from.eye, from.yaw, from.pitch);
      } else if (document.pointerLockElement) {
        document.exitPointerLock();
      }
      m.yawVelocity = 0;
      m.pitchVelocity = 0;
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
    m.yawVelocity = 0;
    m.pitchVelocity = 0;
    m.velocity = [0, 0, 0];
    if (mode.current === "flight") {
      flight.current = takeOff(start, center.current);
    } else if (mode.current === "walk") {
      const f = takeOff(start, center.current);
      land(f.position, f.yaw, f.pitch);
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
    if (mode.current === "walk") return;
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
    setDrift,
    redraw: wake,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onWheel,
  };
}
