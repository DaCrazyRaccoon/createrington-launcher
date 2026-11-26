import { describe, expect, it } from "vitest";
import { createFigure, type Figure } from "./figure";
import { AT_REST, FRONT, type Framing } from "./pose";

const WHOLE: Framing = { centre: [0, 16, 0], fit: 0.047 };
const HEAD: Framing = { centre: [0, 28, 0], fit: 0.15 };

function settled(figure: Figure, framing: Framing, apart: boolean): number {
  let steps = 0;
  while (figure.advance(framing, apart, 16, false) && steps < 500) steps += 1;
  return steps;
}

describe("a figure", () => {
  it("is framed at once the first time and then stays still", () => {
    const figure = createFigure();

    expect(figure.advance(WHOLE, false, 16, false)).toBe(true);
    expect(figure.cameraNow().fit).toBe(0.047);
    expect(figure.advance(WHOLE, false, 16, false)).toBe(false);
  });

  it("glides to a part that is shown alone and arrives exactly", () => {
    const figure = createFigure();
    figure.advance(WHOLE, false, 16, false);

    figure.advance(HEAD, false, 16, false);
    expect(figure.cameraNow().centre[1]).toBeGreaterThan(16);
    expect(figure.cameraNow().centre[1]).toBeLessThan(28);
    expect(settled(figure, HEAD, false)).toBeLessThan(120);

    expect(figure.cameraNow().centre).toEqual([0, 28, 0]);
    expect(figure.cameraNow().fit).toBe(0.15);
  });

  it("jumps instead of gliding when motion is reduced", () => {
    const figure = createFigure();
    figure.advance(WHOLE, false, 16, false);

    figure.advance(HEAD, true, 16, true);

    expect(figure.cameraNow().centre).toEqual([0, 28, 0]);
    expect(figure.apartNow()).toBe(1);
  });

  it("comes apart and goes back together", () => {
    const figure = createFigure();
    settled(figure, WHOLE, true);
    expect(figure.apartNow()).toBe(1);

    figure.advance(WHOLE, false, 16, false);
    expect(figure.apartNow()).toBeLessThan(1);
    settled(figure, WHOLE, false);
    expect(figure.apartNow()).toBe(0);
  });

  it("is posed while a limb or the view is turned", () => {
    const figure = createFigure();
    expect(figure.isPosed()).toBe(false);

    figure.aim(3, [1, 0, 0]);
    expect(figure.isPosed()).toBe(true);
    expect(figure.isTurned(3)).toBe(true);
    expect(figure.isTurned(2)).toBe(false);

    figure.aim(3, AT_REST);
    expect(figure.isPosed()).toBe(false);
    figure.turnTo(FRONT.yaw + 1, FRONT.pitch);
    expect(figure.isPosed()).toBe(true);
  });

  it("never looks from straight above or below", () => {
    const figure = createFigure();

    figure.turnTo(0, 9);
    expect(figure.cameraNow().pitch).toBe(1.5);
    figure.turnTo(0, -9);
    expect(figure.cameraNow().pitch).toBe(-1.5);
  });

  it("puts the limbs and the view back, and is not posed meanwhile", () => {
    const figure = createFigure();
    figure.advance(WHOLE, false, 16, false);
    figure.aim(3, [1, 0, 0]);
    figure.turnTo(FRONT.yaw + 2, 0.9);

    figure.putBack();
    expect(figure.isPosed()).toBe(false);
    figure.advance(WHOLE, false, 16, false);
    expect(figure.cameraNow().yaw).toBeLessThan(FRONT.yaw + 2);
    expect(settled(figure, WHOLE, false)).toBeLessThan(200);

    expect(figure.aimsNow()[3]).toBe(AT_REST);
    expect(figure.cameraNow().yaw).toBe(FRONT.yaw);
    expect(figure.cameraNow().pitch).toBe(FRONT.pitch);
    expect(figure.isPosed()).toBe(false);
  });

  it("stops turning back as soon as the player turns it", () => {
    const figure = createFigure();
    figure.advance(WHOLE, false, 16, false);
    figure.turnTo(FRONT.yaw + 2, FRONT.pitch);
    figure.putBack();

    figure.turnTo(FRONT.yaw + 1, FRONT.pitch);
    settled(figure, WHOLE, false);

    expect(figure.cameraNow().yaw).toBe(FRONT.yaw + 1);
  });

  it("is in frame until it is zoomed or moved, and again when reframed", () => {
    const figure = createFigure();
    expect(figure.isInFrame()).toBe(true);

    figure.zoomAbout(2, [0.3, 0.2]);
    expect(figure.cameraNow().zoom).toBe(2);
    expect(figure.isInFrame()).toBe(false);
    figure.reframe();
    expect(figure.isInFrame()).toBe(true);

    figure.moveBy(0.2, -0.1);
    expect(figure.cameraNow().pan).toEqual([0.2, -0.1]);
    expect(figure.isInFrame()).toBe(false);
  });
});
