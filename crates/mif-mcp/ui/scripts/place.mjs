// Puts the built page where the Rust crate embeds it from.
import { copyFileSync, mkdirSync } from "node:fs";

mkdirSync("dist", { recursive: true });
copyFileSync("build/index.html", "dist/app.html");
