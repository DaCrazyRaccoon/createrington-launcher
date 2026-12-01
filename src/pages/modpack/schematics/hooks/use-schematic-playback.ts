import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type RefObject,
} from "react";
import { listenerSet } from "@/lib/listeners";
import { playbackLabel, type AnimationKind } from "@/lib/schematic/animation";
import type { Scene } from "@/lib/schematic/scene";

export const SPEEDS = [0.5, 1, 2, 4];

const DRIFT = 0.16;
const LONGEST_FRAME = 0.1;
const NUDGE = 0.05;

interface PlaybackOptions {
  scene: RefObject<Scene | null>;
  ready: boolean;
  orbiting: boolean;
  redraw: () => void;
  setDrift: (radiansPerSecond: number) => void;
}

interface Live {
  kind: AnimationKind;
  progress: number;
  speed: number;
  loop: boolean;
}

export function useSchematicPlayback({
  scene,
  ready,
  orbiting,
  redraw,
  setDrift,
}: PlaybackOptions) {
  const [kind, setKind] = useState<AnimationKind>("layers");
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [loop, setLoop] = useState(false);
  const [cinematic, setCinematic] = useState(true);
  // The position stays out of state: drawing the whole viewer again took 40 to 50 ms a frame.
  const live = useRef<Live>({ kind, progress: 1, speed, loop });
  const [listeners] = useState(() => listenerSet());

  const onProgress = useCallback(
    (listener: () => void) => listeners.add(listener),
    [listeners],
  );

  const progressNow = useCallback(() => live.current.progress, []);

  const show = useCallback(
    (shown: AnimationKind, at: number) => {
      live.current.progress = at;
      listeners.tell();
      const made = scene.current;
      if (!made) return;
      void made.animate(shown, at).then(redraw);
      redraw();
    },
    [scene, redraw, listeners],
  );

  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    let last = performance.now();
    const step = (now: number) => {
      const {
        kind: shown,
        progress: at,
        speed: pace,
        loop: again,
      } = live.current;
      const seconds = Math.min(LONGEST_FRAME, (now - last) / 1000);
      last = now;
      const length = scene.current?.duration(shown) ?? 0;
      let next = length > 0 ? at + (seconds * pace) / length : at;
      let done = false;
      if (next >= 1) {
        if (again) next -= 1;
        else {
          next = 1;
          done = true;
        }
      }
      show(shown, next);
      if (done) {
        setPlaying(false);
        void scene.current?.settle().then(redraw);
      } else {
        frame = requestAnimationFrame(step);
      }
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [playing, show, scene, redraw]);

  useEffect(() => {
    setDrift(playing && cinematic && orbiting ? DRIFT : 0);
    return () => setDrift(0);
  }, [playing, cinematic, orbiting, setDrift]);

  const resume = useCallback(() => {
    const { kind: shown, progress: at } = live.current;
    if (at < 1) show(shown, at);
  }, [show]);

  const toggle = useCallback(() => {
    if (playing) {
      setPlaying(false);
      return;
    }
    if (live.current.progress >= 1) show(live.current.kind, 0);
    setPlaying(true);
  }, [playing, show]);

  const choose = useCallback(
    (next: AnimationKind) => {
      live.current.kind = next;
      setKind(next);
      show(next, 0);
      setPlaying(true);
    },
    [show],
  );

  const scrub = useCallback(
    (at: number) => {
      const clamped = Math.min(1, Math.max(0, at));
      setPlaying(false);
      show(live.current.kind, clamped);
      if (clamped >= 1) void scene.current?.settle().then(redraw);
    },
    [show, scene, redraw],
  );

  const labelAt = useCallback(
    (at: number) => {
      const made = scene.current;
      if (!ready || !made) return "";
      return playbackLabel(kind, at, made.standingOf(kind, at));
    },
    [scene, ready, kind],
  );

  const stepLayer = useCallback(
    (by: number) => {
      const { kind: shown, progress: at } = live.current;
      const stepped = scene.current?.layerStep(shown, at, by) ?? null;
      scrub(stepped ?? at + by * NUDGE);
    },
    [scene, scrub],
  );

  const nextSpeed = useCallback(() => {
    const next =
      SPEEDS[(SPEEDS.indexOf(live.current.speed) + 1) % SPEEDS.length];
    live.current.speed = next;
    setSpeed(next);
  }, []);

  const toggleLoop = useCallback(() => {
    live.current.loop = !live.current.loop;
    setLoop(live.current.loop);
  }, []);

  return {
    kind,
    playing,
    speed,
    loop,
    cinematic,
    onProgress,
    progressNow,
    labelAt,
    resume,
    toggle,
    choose,
    scrub,
    stepLayer,
    nextSpeed,
    toggleLoop,
    toggleCinematic: () => setCinematic((on) => !on),
  };
}

export type Playback = ReturnType<typeof useSchematicPlayback>;
