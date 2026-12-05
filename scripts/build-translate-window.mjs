import process from "node:process";
import { build } from "vite";

if (process.env.LAUNCHER_CHANNEL === "production") {
  console.log("A production build has no translate window");
} else {
  await build({ mode: "translate-window" });
}
