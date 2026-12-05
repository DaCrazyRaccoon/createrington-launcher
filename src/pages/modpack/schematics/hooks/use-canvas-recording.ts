import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type RefObject,
} from "react";
import { t } from "@lingui/core/macro";
import { captureName, revealVideo, saveVideo } from "@/lib/screenshots";
import { showFailure, showSaved } from "@/components/toasts/show";

const FRAMES_PER_SECOND = 60;
const TYPES = ["video/webm;codecs=vp9", "video/webm;codecs=vp8", "video/webm"];

export function useCanvasRecording(
  canvas: RefObject<HTMLCanvasElement | null>,
  name: string,
  redraw: () => void,
  recordingRef: RefObject<boolean>,
) {
  const [recording, setRecording] = useState(false);
  const recorder = useRef<MediaRecorder | null>(null);

  const stop = useCallback(() => {
    recorder.current?.stop();
    recorder.current = null;
  }, []);

  const start = useCallback(() => {
    const element = canvas.current;
    if (!element || recorder.current) return;
    const type = TYPES.find((wanted) => MediaRecorder.isTypeSupported(wanted));
    const made = new MediaRecorder(
      element.captureStream(FRAMES_PER_SECOND),
      type ? { mimeType: type } : undefined,
    );
    const parts: Blob[] = [];
    const started = new Date();
    made.ondataavailable = (event) => {
      if (event.data.size > 0) parts.push(event.data);
    };
    made.onstop = () => {
      recordingRef.current = false;
      setRecording(false);
      redraw();
      const video = new Blob(parts, { type: made.mimeType || "video/webm" });
      saveVideo(captureName(name, started), video).then(
        (file) =>
          showSaved(t`Saved to Videos`, file, {
            label: t({
              message: "Show",
              comment: "Button in a toast: shows the saved video in its folder",
            }),
            onClick: () => void revealVideo(file).catch(showFailure),
          }),
        showFailure,
      );
    };
    recorder.current = made;
    recordingRef.current = true;
    setRecording(true);
    redraw();
    made.start();
  }, [canvas, name, redraw, recordingRef]);

  const toggle = useCallback(() => {
    if (recorder.current) stop();
    else start();
  }, [start, stop]);

  useEffect(() => stop, [stop]);

  useEffect(() => {
    if (!recording) return;
    let frame = 0;
    // A canvas stream gets no frames from a canvas that is not drawn again.
    const keep = () => {
      redraw();
      frame = requestAnimationFrame(keep);
    };
    frame = requestAnimationFrame(keep);
    return () => cancelAnimationFrame(frame);
  }, [recording, redraw]);

  return { recording, toggle };
}
