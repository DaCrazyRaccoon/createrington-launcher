import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import {
  colourAt,
  isOpen,
  isWhole,
  regionAt,
  WHOLE_SKIN,
  type Face,
  type Focus,
  type Point,
  type Region,
  type Tool,
} from "./paint";
import { PART_COUNT, type Layer } from "./parts";

export const ERASER_HINT = msg`Only the outer layer can be erased`;
export const PART_NAMES: MessageDescriptor[] = [
  msg`Head`,
  msg`Body`,
  msg`Right arm`,
  msg`Left arm`,
  msg`Right leg`,
  msg`Left leg`,
];

const LAYERS: { value: Layer; label: MessageDescriptor }[] = [
  {
    value: "both",
    label: msg({
      message: "Both",
      comment: "Skin layers: the base and the outer one",
    }),
  },
  {
    value: "base",
    label: msg({
      message: "Base",
      comment: "Skin layer: the one under the outer layer",
    }),
  },
  {
    value: "outer",
    label: msg({
      message: "Outer",
      comment: "Skin layer: the one over the base layer",
    }),
  },
];
const FACE_NAMES: Record<Face, MessageDescriptor> = {
  top: msg({
    message: "top",
    comment: "Face of a body part in the skin editor",
  }),
  bottom: msg({
    message: "bottom",
    comment: "Face of a body part in the skin editor",
  }),
  right: msg({
    message: "right",
    comment: "Face of a body part in the skin editor",
  }),
  front: msg({
    message: "front",
    comment: "Face of a body part in the skin editor",
  }),
  left: msg({
    message: "left",
    comment: "Face of a body part in the skin editor",
  }),
  back: msg({
    message: "back",
    comment: "Face of a body part in the skin editor",
  }),
};
const COPY_PART: MessageDescriptor[] = [
  msg`Copy head`,
  msg`Copy body`,
  msg`Copy right arm`,
  msg`Copy left arm`,
  msg`Copy right leg`,
  msg`Copy left leg`,
];
const PART_HIDDEN: MessageDescriptor[] = [
  msg`Head is hidden. Show it to paint.`,
  msg`Body is hidden. Show it to paint.`,
  msg`Right arm is hidden. Show it to paint.`,
  msg`Left arm is hidden. Show it to paint.`,
  msg`Right leg is hidden. Show it to paint.`,
  msg`Left leg is hidden. Show it to paint.`,
];
const SHOW_ONLY_PART: MessageDescriptor[] = [
  msg`Show only the head`,
  msg`Show only the body`,
  msg`Show only the right arm`,
  msg`Show only the left arm`,
  msg`Show only the right leg`,
  msg`Show only the left leg`,
];
const SELECT_PART: MessageDescriptor[] = [
  msg`Select the head`,
  msg`Select the body`,
  msg`Select the right arm`,
  msg`Select the left arm`,
  msg`Select the right leg`,
  msg`Select the left leg`,
];
const DESELECT_PART: MessageDescriptor[] = [
  msg`Deselect the head`,
  msg`Deselect the body`,
  msg`Deselect the right arm`,
  msg`Deselect the left arm`,
  msg`Deselect the right leg`,
  msg`Deselect the left leg`,
];
const TURN_LIMB: Record<number, MessageDescriptor> = {
  2: msg`Turn the right arm`,
  3: msg`Turn the left arm`,
  4: msg`Turn the right leg`,
  5: msg`Turn the left leg`,
};

export function layerChoices(): { value: Layer; label: string }[] {
  return LAYERS.map(({ value, label }) => ({ value, label: i18n._(label) }));
}

export function regionLabel(region: Region): string {
  const part = i18n._(PART_NAMES[region.part]);
  const face = i18n._(FACE_NAMES[region.face]);
  return region.outer
    ? t({
        message: `${part}, ${face}, outer layer`,
        comment: "Skin editor: the body part and its face under the pointer",
      })
    : t({
        message: `${part}, ${face}`,
        comment: "Skin editor: the body part and its face under the pointer",
      });
}

export function takenLabel(parts: ReadonlySet<number>): string {
  const count = parts.size;
  if (count === 0) return t`Copy parts`;
  if (count === PART_COUNT) return t`Copy all`;
  if (count > 1) {
    return plural(count, { one: "Copy # part", other: "Copy # parts" });
  }
  const [only] = parts;
  return i18n._(COPY_PART[only]);
}

export function showOnlyLabel(part: number): string {
  return i18n._(SHOW_ONLY_PART[part]);
}

export function selectLabel(part: number, selected: boolean): string {
  return i18n._(selected ? DESELECT_PART[part] : SELECT_PART[part]);
}

export function turnLabel(limb: number): string {
  return i18n._(TURN_LIMB[limb]);
}

export function hoverLine(
  pixels: Uint8ClampedArray,
  regions: Region[],
  tool: Tool,
  point: Point,
  changing: number,
  focus: Focus = WHOLE_SKIN,
): string | null {
  const region = regionAt(regions, ...point);
  if (!region) return null;
  if (!focus.shown.has(region.part)) {
    return i18n._(PART_HIDDEN[region.part]);
  }
  if (!isOpen(region, focus)) {
    return region.outer
      ? t`The outer layer is hidden. Select it to paint.`
      : t`The base layer is hidden. Select it to paint.`;
  }
  if (tool === "eraser" && !region.outer) return i18n._(ERASER_HINT);
  const colour = colourAt(pixels, ...point);
  if (tool === "replace" && colour && changing > 0) {
    return isWhole(focus)
      ? plural(changing, {
          one: `Replace ${colour} on # pixel`,
          other: `Replace ${colour} on # pixels`,
        })
      : plural(changing, {
          one: `Replace ${colour} on # visible pixel`,
          other: `Replace ${colour} on # visible pixels`,
        });
  }
  return regionLabel(region);
}
