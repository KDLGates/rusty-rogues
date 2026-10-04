# Sounds

Audio files the game loads at startup. They're named by sound, such as `hit.wav`, or
`hit_1.wav`, `hit_2.wav` for several takes. WAV (any sample rate), MP3 and Ogg Vorbis all
work as downloaded; the game resamples, trims, levels and loops them itself. Any sound
without a file is silent.

- **What to make:** [resources/audio.md](../../resources/audio.md) lists every sound, with
  its ElevenLabs duration setting and generation prompt.
- **Credits:** record each file in [CREDITS.md](CREDITS.md) when you add it.
- **Testing:** after adding files, use **Esc → Developer → Reload sounds** in the game. The
  Developer page shows how many sounds were found, and the console lists any file that was
  skipped and why.
