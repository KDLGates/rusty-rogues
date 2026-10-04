# Resources

Reference material for writing and generating new content (dialogue, monsters, items,
levels, quests). It isn't loaded by the game; it keeps new work consistent with what
already exists.

| File | Contents |
| --- | --- |
| [lore.md](lore.md) | The world bible: setting, places, history, people, creatures, phenomena, open mysteries, and tone and style rules |
| [audio.md](audio.md) | Every sound in the game: file names, format requirements, and AI generation prompts |

Everything here is creative content under CC BY-NC-ND 4.0, not the MIT license that covers
the code (see the repository's LICENSE).

When content ships that adds to or changes the canon, update these files in the same change.
In-game text lives in code:

- `src/lore.rs`: the How to Play text, the control legend, and level signs
- `src/townsfolk.rs`: townsfolk, their dialogue topics, and the shop's stock
