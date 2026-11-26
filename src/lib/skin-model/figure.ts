import { PART_COUNT, type Vector } from "./parts";
import {
  AT_REST,
  FRONT,
  isFramed,
  nearerTo,
  STANDING_CENTRE,
  taken,
  turnFromFront,
  zoomedAbout,
  type Camera,
  type Framing,
  type Spot,
} from "./pose";

export interface Figure {
  cameraNow: () => Camera;
  aimsNow: () => Vector[];
  apartNow: () => number;
  isPosed: () => boolean;
  isTurned: (part: number) => boolean;
  isInFrame: () => boolean;
  turnTo: (yaw: number, pitch: number) => void;
  moveBy: (across: number, up: number) => void;
  zoomAbout: (factor: number, about: Spot) => void;
  aim: (part: number, aim: Vector) => void;
  putBack: () => void;
  reframe: () => void;
  advance: (
    framing: Framing,
    apart: boolean,
    passedMs: number,
    atOnce: boolean,
  ) => boolean;
}

const SETTLES_IN_MS = 70;
const CLOSE_ENOUGH = 0.002;
const FACING_FRONT = 0.004;
const TURNED_FROM = 0.02;
const FIT_WEIGHT = 200;
const STEEPEST = 1.5;

export function createFigure(): Figure {
  let camera: Camera = {
    ...FRONT,
    zoom: 1,
    pan: [0, 0],
    centre: STANDING_CENTRE,
    fit: 0,
  };
  let placed = false;
  let turningBack = false;
  let aims: Vector[] = Array.from({ length: PART_COUNT }, () => AT_REST);
  let wants: Vector[] = [...aims];
  let apart = 0;

  return {
    cameraNow: () => camera,
    aimsNow: () => aims,
    apartNow: () => apart,
    isPosed() {
      if (wants.some((want) => want !== AT_REST)) return true;
      if (turningBack) return false;
      const [around, up] = turnFromFront(camera.yaw, camera.pitch);
      return Math.abs(around) > TURNED_FROM || Math.abs(up) > TURNED_FROM;
    },
    isTurned: (part) => wants[part] !== AT_REST,
    isInFrame: () => isFramed(camera),
    turnTo(yaw, pitch) {
      turningBack = false;
      camera = {
        ...camera,
        yaw,
        pitch: Math.max(-STEEPEST, Math.min(STEEPEST, pitch)),
      };
    },
    moveBy(across, up) {
      camera = {
        ...camera,
        pan: [camera.pan[0] + across, camera.pan[1] + up],
      };
    },
    zoomAbout(factor, about) {
      camera = zoomedAbout(camera, factor, about);
    },
    aim(part, aim) {
      aims = aims.map((now, index) => (index === part ? aim : now));
      wants = wants.map((now, index) => (index === part ? aim : now));
    },
    putBack() {
      wants = wants.map(() => AT_REST);
      turningBack = true;
    },
    reframe() {
      camera = { ...camera, zoom: 1, pan: [0, 0] };
    },
    advance(framing, apartWanted, passedMs, atOnce) {
      const part = atOnce ? 1 : 1 - Math.exp(-passedMs / SETTLES_IN_MS);
      let moved = false;

      if (!placed) {
        camera = { ...camera, ...framing };
        placed = true;
        moved = true;
      } else {
        const off = taken(framing.centre, camera.centre);
        const gap =
          Math.hypot(...off) + Math.abs(framing.fit - camera.fit) * FIT_WEIGHT;
        if (gap > CLOSE_ENOUGH) {
          camera = {
            ...camera,
            centre: [
              camera.centre[0] + off[0] * part,
              camera.centre[1] + off[1] * part,
              camera.centre[2] + off[2] * part,
            ],
            fit: camera.fit + (framing.fit - camera.fit) * part,
          };
          moved = true;
        } else if (gap > 0) {
          camera = { ...camera, ...framing };
          moved = true;
        }
      }

      const wanted = apartWanted ? 1 : 0;
      if (apart !== wanted) {
        const next = apart + (wanted - apart) * part;
        apart = Math.abs(wanted - next) < CLOSE_ENOUGH ? wanted : next;
        moved = true;
      }

      aims = aims.map((aim, index) => {
        const want = wants[index];
        if (aim === want) return aim;
        moved = true;
        return nearerTo(aim, want, part);
      });

      if (turningBack) {
        const [around, up] = turnFromFront(camera.yaw, camera.pitch);
        const there =
          Math.abs(around) < FACING_FRONT && Math.abs(up) < FACING_FRONT;
        camera = there
          ? { ...camera, ...FRONT }
          : {
              ...camera,
              yaw: camera.yaw - around * part,
              pitch: camera.pitch - up * part,
            };
        turningBack = !there;
        moved = true;
      }

      return moved;
    },
  };
}
