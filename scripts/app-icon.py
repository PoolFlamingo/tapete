"""Finishes the app icon after `tauri icon`.

The logo is the website's (`src-tauri/icons/logo.svg`: the hand playing a card,
`game-icons:card-play`, CC BY 3.0, on the green cloth). Redo it by hand when it changes:

    (cd src-tauri && cargo run -p tapete-core --example icon)
    pnpm tauri icon src-tauri/icons/logo-1024.png
    python3 scripts/app-icon.py

`tauri icon` puts into the foreground of Android's adaptive icon the whole icon
(with its rounded square) on a white background. Here the foreground becomes only
the drawing (`logo-foreground.svg`, inside the 66 dp safe zone) and the background, the
green of the cloth. It also removes `icons/ios/`, which the app does not use.
"""
import re
import shutil
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "src-tauri/gen/android/app/src/main/res"
GREEN = "#14532D"
# Side of the adaptive foreground (108 dp) at each density.
SIDES = {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324, "xxxhdpi": 432}

foreground = Image.open(ROOT / "src-tauri/icons/logo-foreground-1024.png").convert("RGBA")
for density, side in SIDES.items():
    foreground.resize((side, side), Image.LANCZOS).save(
        RES / f"mipmap-{density}/ic_launcher_foreground.png"
    )

background_file = RES / "values/ic_launcher_background.xml"
text = background_file.read_text(encoding="utf-8")
background_file.write_text(
    re.sub(
        r'(<color name="ic_launcher_background">)#[0-9A-Fa-f]+(</color>)',
        rf"\g<1>{GREEN}\2",
        text,
    ),
    encoding="utf-8",
)

shutil.rmtree(ROOT / "src-tauri/icons/ios", ignore_errors=True)
print("Android adaptive icon: foreground and background set.")
