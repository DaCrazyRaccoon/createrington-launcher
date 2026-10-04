import icon from "../../src-tauri/icons/icon.png";
import wordmark from "../assets/createrington-wordmark.png";
import picture from "../assets/modpack-createrington.webp";

export interface Modpack {
  name: string;
  icon: string;
  picture: string;
  wordmark: string;
}

export const MODPACK: Modpack = {
  name: "Createrington",
  icon,
  picture,
  wordmark,
};
