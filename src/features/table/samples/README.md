# Table sound samples

Cards and dice from the **Casino Audio** pack (version 1.1) by Kenney Vleugels
([kenney.nl](https://kenney.nl/assets/casino-audio)), **CC0** license
(`LICENSE-Kenney.txt`): free use, personal and commercial; credit is not
mandatory but appreciated (it is in the project's README).

23 of the 50 files are used, converted from the original OGG to WAV (16-bit
PCM, stereo, 44.1 kHz) because `decodeAudioData` reads WAV the same way in
WebKitGTK, WebView2 and WKWebView, and it does not carry MP3's startup offset.
With ffmpeg, for each one:

- the silence at the beginning and end is removed
  (`silenceremove=start_periods=1:start_threshold=-65dB`, before and after
  `areverse`);
- the die hits (`die-throw-*`, `dice-throw-2`) are cut to 0.4 s with a 0.08 s
  fade out;
- the gain is adjusted so that the peak is at 0.89 (`volume=`).

What plays with each thing is in `../samples.ts` (`SAMPLES`). The coins and the
turn, chat and sparring sounds are still synthesized (`../sounds.ts`,
`../dice/sounds.ts`).
