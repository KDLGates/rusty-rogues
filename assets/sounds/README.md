# Sounds

Audio files the game loads at startup. They're named by sound, such as `hit.ogg`, or
`hit_1.ogg`, `hit_2.ogg` for several takes, as Ogg Vorbis or WAV. Any sound without a
file is silent.

- **What to make:** [resources/audio.md](../../resources/audio.md) lists every sound with
  its length, file requirements, and a generation prompt.
- **Credits:** record each file in [CREDITS.md](CREDITS.md) when you add it.
- **Testing:** after adding files, use **Esc → Developer → Reload sounds** in the game. The
  Developer page shows how many sounds were found, and the console lists any file that was
  skipped and why.
