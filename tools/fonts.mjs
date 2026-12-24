// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Copies the book fonts (SIL Open Font Licence) out of their packages into the app's resources.
import { copyFileSync, mkdirSync, readdirSync, rmSync } from "node:fs";

const to = "src-tauri/resources/fonts";
rmSync(to, { recursive: true, force: true });
mkdirSync(to, { recursive: true });
const want = {
  alegreya: ["400Regular", "400Regular_Italic", "700Bold", "700Bold_Italic"],
  "alegreya-sans": ["400Regular", "400Regular_Italic", "700Bold"],
  "eb-garamond": ["400Regular", "400Regular_Italic", "700Bold", "700Bold_Italic"],
  "crimson-pro": ["300Light", "400Regular", "400Regular_Italic", "700Bold", "700Bold_Italic"],
  "libre-baskerville": ["400Regular", "400Regular_Italic", "700Bold", "700Bold_Italic"],
  "cormorant-garamond": ["500Medium", "500Medium_Italic"],
};
for (const [pkg, styles] of Object.entries(want))
  for (const s of styles) {
    const dir = `node_modules/@expo-google-fonts/${pkg}/${s}`;
    for (const f of readdirSync(dir)) if (f.endsWith(".ttf")) copyFileSync(`${dir}/${f}`, `${to}/${f}`);
  }
for (const pkg of Object.keys(want)) copyFileSync(`node_modules/@expo-google-fonts/${pkg}/LICENSE_FONT`, `${to}/${pkg}-OFL.txt`);
